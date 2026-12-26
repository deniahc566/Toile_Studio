// Browser checks of ticket 21 (install as an app): the manifest and the icons, the service worker
// and offline start, "Reload to update", and persistent storage. browser-test.mjs calls `pwaChecks`
// with its helpers. These checks use their own static server: it logs the requests (so a check can
// see that nothing went to the network) and can send another sw.js or index.html (a new build).
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { extname, join, normalize, sep } from 'node:path';
import { settled, setTheme } from './browser-test-window.mjs';

/** A static server for dist/ with a request log and replaced files. */
async function serveSite(dist, types) {
  const requests = [];
  const replaced = new Map();
  const server = createServer(async (req, res) => {
    let path = decodeURIComponent(new URL(req.url ?? '/', 'http://localhost').pathname);
    requests.push(path);
    if (path.endsWith('/')) path += 'index.html';
    const file = normalize(join(dist, path));
    if (!file.startsWith(dist.endsWith(sep) ? dist : dist + sep)) return res.writeHead(403).end();
    try {
      const body = replaced.get(path) ?? (await readFile(file));
      res.writeHead(200, { 'Content-Type': types[extname(file)] ?? 'application/octet-stream' });
      res.end(body);
    } catch {
      res.writeHead(404).end('Not found');
    }
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  return { server, requests, replaced, url: `http://localhost:${server.address().port}/` };
}

/** Width and height of a PNG (IHDR). */
function pngSize(bytes) {
  assert.equal(bytes.subarray(1, 4).toString('ascii'), 'PNG');
  return `${bytes.readUInt32BE(16)}x${bytes.readUInt32BE(20)}`;
}

/** Init script: count the persistent storage calls and give `persisted` and `granted`. */
function persistentStorage([persisted, granted]) {
  window.__storageCalls = { persisted: 0, persist: 0 };
  StorageManager.prototype.persisted = async () => {
    window.__storageCalls.persisted++;
    return persisted;
  };
  StorageManager.prototype.persist = async () => {
    window.__storageCalls.persist++;
    return granted;
  };
}

export async function pwaChecks({ check, browser, dist, types, openApp, waitForStatus, drawPiece, axe, shot }) {
  const site = await serveSite(dist, types);
  const swSource = await readFile(join(dist, 'sw.js'), 'utf8');
  const build = JSON.parse(/^self\.__TOILE_BUILD__ = (.*);$/m.exec(swSource)[1]);
  const square = (x) => [[x, 0], [x + 60, 0], [x + 60, 60], [x, 60]];
  const WARNING = 'The browser can delete projects on this device. Add Toile to the Home Screen and export your projects.';

  /** Opens the app from the PWA server and waits until the service worker controls the page. */
  async function openControlled() {
    const opened = await openApp({ viewport: { width: 1280, height: 800 } }, site.url);
    await opened.page.waitForFunction(() => navigator.serviceWorker.controller !== null, null, { timeout: 15_000 });
    return opened;
  }

  /** New project, zoomed out, and pieces drawn with the mouse. Waits until autosave has them. */
  async function newProjectWith(page, pieces) {
    await page.waitForFunction(() => document.querySelector('canvas')?.dataset.zoom, null, { timeout: 10_000 });
    await page.keyboard.press('ControlOrMeta+n');
    await waitForStatus(page, '0 pieces');
    await page.keyboard.press('-');
    await page.keyboard.press('-');
    for (let i = 0; i < pieces; i++) await drawPiece(page, square(i * 80 - 100));
    await waitForStatus(page, `${pieces} ${pieces === 1 ? 'piece' : 'pieces'}`);
    await waitForSaved(page);
  }

  async function waitForSaved(page) {
    await page.waitForFunction(() => document.querySelector('[data-testid="save-state"]')?.dataset.state === 'saved', null, { timeout: 10_000 });
  }

  /** The cache names, and the URLs in each. */
  const cacheContents = (page) =>
    page.evaluate(async () => {
      const result = {};
      for (const name of await caches.keys()) result[name] = (await (await caches.open(name)).keys()).map((r) => r.url);
      return result;
    });

  /** The build version of the worker that controls the page. */
  const controllerVersion = (page) =>
    page.evaluate(
      () =>
        new Promise((resolve) => {
          const channel = new MessageChannel();
          channel.port1.onmessage = (event) => resolve(event.data.version);
          navigator.serviceWorker.controller.postMessage({ type: 'version' }, [channel.port2]);
        }),
    );

  /** Waits until the dialog has finished its opening animation (axe reads the colors). */
  const pageVersion = (page) => page.locator('meta[name="toile-version"]').getAttribute('content');
  const messages = (page) => page.getByRole('region', { name: 'Messages' });

  try {
    await check('install as an app: the manifest, the icons, the theme color and the iPad Home Screen tags', async () => {
      const { context, page, problems } = await openApp({}, site.url);
      const manifestUrl = new URL(await page.locator('link[rel="manifest"]').getAttribute('href'), site.url).href;
      const response = await context.request.get(manifestUrl);
      assert.equal(response.status(), 200);
      assert.equal(response.headers()['content-type'], 'application/manifest+json');
      const manifest = await response.json();
      const chrome = await page.evaluate(() => {
        const style = getComputedStyle(document.documentElement);
        return { panel: style.getPropertyValue('--surface-panel').trim(), paper: style.getPropertyValue('--brand-ecru').trim() };
      });
      const { id, name, short_name, start_url, scope, display, orientation, theme_color, background_color } = manifest;
      assert.deepEqual(
        { id, name, short_name, start_url, scope, display, orientation, theme_color, background_color },
        {
          id: './',
          name: 'Toile',
          short_name: 'Toile',
          start_url: './',
          scope: './',
          display: 'standalone',
          orientation: 'any',
          theme_color: chrome.panel,
          background_color: chrome.paper,
        },
      );
      // Chromium reads the manifest without errors, and the app can be installed.
      const cdp = await context.newCDPSession(page);
      const parsed = await cdp.send('Page.getAppManifest');
      assert.deepEqual(parsed.errors, []);
      assert.deepEqual((await cdp.send('Page.getInstallabilityErrors')).installabilityErrors, []);
      // Every icon is there, with its type and size.
      const kinds = [];
      for (const icon of manifest.icons) {
        const file = await context.request.get(new URL(icon.src, manifestUrl).href);
        assert.equal(file.status(), 200, icon.src);
        assert.equal(file.headers()['content-type'], icon.type, icon.src);
        const body = await file.body();
        if (icon.type === 'image/png') assert.equal(pngSize(body), icon.sizes, icon.src);
        else assert.match(body.toString('utf8'), /^<svg /, icon.src);
        kinds.push(`${icon.purpose} ${icon.sizes}`);
      }
      assert.deepEqual(kinds.sort(), ['any 192x192', 'any 512x512', 'any any', 'maskable 192x192', 'maskable 512x512']);
      const appleIcon = await context.request.get(new URL(await page.locator('link[rel="apple-touch-icon"]').getAttribute('href'), site.url).href);
      assert.equal(pngSize(await appleIcon.body()), '180x180');
      const meta = (name) => page.locator(`meta[name="${name}"]`).getAttribute('content');
      assert.equal(await meta('apple-mobile-web-app-capable'), 'yes');
      assert.equal(await meta('mobile-web-app-capable'), 'yes');
      assert.equal(await meta('apple-mobile-web-app-status-bar-style'), 'default');
      assert.equal(await meta('apple-mobile-web-app-title'), 'Toile');
      assert.match(await meta('viewport'), /viewport-fit=cover/);
      // theme-color follows the theme of the app: Ecru first, then Nocturne. The splash ground is the manifest's background_color.
      assert.equal(await meta('theme-color'), chrome.panel);
      assert.equal(await page.evaluate(() => document.documentElement.dataset.theme), 'light');
      await setTheme(page, 'Dark');
      await page.waitForFunction(
        () => document.querySelector('meta[name="theme-color"]').content === getComputedStyle(document.documentElement).getPropertyValue('--surface-panel').trim(),
      );
      assert.notEqual(await meta('theme-color'), chrome.panel);
      assert.deepEqual(problems, []);
      await context.close();
    });

    await check('service worker: it keeps the app shell; with the network off, a reload opens the app and the last project', async () => {
      const { context, page, problems } = await openControlled();
      const version = await pageVersion(page);
      assert.match(version, /^[0-9a-f]{16}$/);
      assert.equal(await controllerVersion(page), version);
      const caches = await cacheContents(page);
      const name = `toile ${site.url} ${version}`;
      assert.deepEqual(Object.keys(caches), [name]);
      assert.deepEqual(caches[name].sort(), build.assets.map((asset) => new URL(asset, site.url).href).sort());
      for (const pattern of [/index\.html$/, /\.wasm$/, /mannequin-.*\.bin$/, /\.woff2$/, /fraunces-latin-opsz-normal-.*\.woff2$/, /index-.*\.js$/, /index-.*\.css$/, /storage-worker-.*\.js$/, /manifest\.webmanifest$/]) {
        assert.ok(caches[name].some((url) => pattern.test(url)), `the cache has ${pattern}`);
      }
      assert.ok(!caches[name].some((url) => url.endsWith('.woff') || url.endsWith('/sw.js')), 'no .woff, no sw.js');

      await newProjectWith(page, 1);
      const fromWorker = [];
      page.on('response', (response) => {
        if (response.url().endsWith('.wasm')) fromWorker.push(response.fromServiceWorker());
      });
      site.requests.length = 0;
      await context.setOffline(true);
      await page.reload();
      await waitForStatus(page, '1 piece');
      await page.waitForFunction(() => document.querySelector('canvas')?.dataset.zoom, null, { timeout: 10_000 });
      assert.deepEqual(fromWorker, [true], 'the .wasm comes from the service worker');
      // A start from the Home Screen is a new page load: also without the network. It shows the
      // home screen (v2, ticket 03) with the project in Recent projects; the advanced editor opens it.
      const again = await context.newPage();
      await again.goto(site.url);
      await again.getByRole('heading', { name: 'Recent projects' }).waitFor();
      await again.locator('[data-testid="recent-project"]').first().waitFor();
      await again.goto(`${site.url}#/advanced`);
      await waitForStatus(again, '1 piece');
      await shot(again, 'offline-start');
      // Export pattern (v2 ticket 09) offline: the PDF code and its font load now, from the worker's cache.
      await again.getByRole('button', { name: 'File' }).click();
      await again.getByRole('menuitem', { name: 'Export pattern (PDF)' }).click();
      const patternDialog = again.getByRole('dialog', { name: 'Export pattern' });
      const [pdf] = await Promise.all([again.waitForEvent('download', { timeout: 30_000 }), patternDialog.getByRole('button', { name: 'Make PDF' }).click()]);
      assert.equal(pdf.suggestedFilename().endsWith('.pdf'), true);
      assert.equal(new TextDecoder().decode((await readFile(await pdf.path())).subarray(0, 5)), '%PDF-', 'the pattern PDF is made offline');
      // How it is drafted (v2 ticket 35): its panel and notes load now, also from the cache.
      await patternDialog.waitFor({ state: 'detached' });
      await again.goto(site.url);
      await again.locator('[data-template="tshirt"]').click();
      await again.getByTestId('studio').waitFor();
      await again.getByRole('button', { name: 'Advanced', exact: true }).click();
      await again.getByRole('menuitem', { name: 'How it is drafted' }).click();
      await again.getByTestId('drafting').locator('[data-step]').first().waitFor();
      // The browser's own update check of the worker script (a soft update some time after a
      // navigation) does not come from the page, so the emulated offline mode does not stop it;
      // on a slow machine it reaches the server before this line. It is not a request of the app.
      assert.deepEqual(site.requests.filter((path) => path !== '/sw.js'), [], 'nothing of the app went to the server');
      await context.setOffline(false);
      assert.deepEqual(problems, []);
      await context.close();
    });

    await check('a new version: "A new version is available." with "Reload to update"; the update saves the last change and reloads once', async () => {
      const { context, page, problems } = await openControlled();
      const version = await pageVersion(page);
      await newProjectWith(page, 1);
      // A new build on the server: the same files, another version.
      site.replaced.set('/sw.js', swSource.replace(`"version":"${version}"`, '"version":"next-build"'));
      site.requests.length = 0;
      try {
        await page.evaluate(async () => (await navigator.serviceWorker.getRegistration()).update());
        const message = messages(page).getByText('A new version is available.');
        await message.waitFor({ timeout: 15_000 });
        assert.equal(await page.evaluate(async () => (await navigator.serviceWorker.getRegistration()).waiting !== null), true);
        assert.equal(await controllerVersion(page), version, 'the old worker controls the page until the person agrees');
        // Files with a hash in the name come from the old cache: not downloaded again.
        assert.deepEqual(site.requests.filter((path) => path.startsWith('/assets/')), []);
        await shot(page, 'update-available');
        await settled(page);
        await axe(page, 'update message');

        // A change, then at once (before autosave's delay) "Reload to update".
        await drawPiece(page, square(60));
        await waitForStatus(page, '2 pieces');
        let loads = 0;
        page.on('load', () => loads++);
        const reloaded = page.waitForEvent('load', { timeout: 15_000 });
        await messages(page).getByRole('button', { name: 'Reload to update' }).click();
        await reloaded;
        await waitForStatus(page, '2 pieces');
        await page.waitForTimeout(500);
        assert.equal(loads, 1, 'one reload');
        assert.equal(await controllerVersion(page), 'next-build');
        assert.deepEqual(Object.keys(await cacheContents(page)), [`toile ${site.url} next-build`], 'the old cache is deleted');
        assert.equal(await messages(page).count(), 0, 'no message after the update');
        assert.deepEqual(problems, []);
      } finally {
        site.replaced.clear();
      }
      await context.close();
    });

    await check('a page load that gets the new build from the network: the new worker takes over with no message and no reload', async () => {
      const { context, page, problems } = await openControlled();
      const version = await pageVersion(page);
      const html = await readFile(join(dist, 'index.html'), 'utf8');
      site.replaced.set('/sw.js', swSource.replace(`"version":"${version}"`, '"version":"next-build"'));
      site.replaced.set('/index.html', html.replace(`content="${version}"`, 'content="next-build"'));
      try {
        await page.reload();
        await waitForStatus(page, 'No project');
        assert.equal(await pageVersion(page), 'next-build', 'the page comes from the network first');
        await page.evaluate(() => (window.__stayed = true));
        await page.waitForFunction(
          () =>
            new Promise((resolve) => {
              const controller = navigator.serviceWorker.controller;
              if (!controller) return resolve(false);
              const channel = new MessageChannel();
              channel.port1.onmessage = (event) => resolve(event.data.version === 'next-build');
              controller.postMessage({ type: 'version' }, [channel.port2]);
            }),
          null,
          { timeout: 15_000, polling: 200 },
        );
        await page.waitForTimeout(300);
        assert.equal(await page.evaluate(() => window.__stayed), true, 'no reload');
        assert.equal(await messages(page).count(), 0, 'no message');
        assert.deepEqual(problems, []);
      } finally {
        site.replaced.clear();
      }
      await context.close();
    });

    await check('persistent storage refused: asked once after the first change; no message over the canvases: the Settings button has a mark once; Settings and the Open project dialog show the warning with Export project (ticket 62)', async () => {
      const { context, page, problems } = await openApp({ viewport: { width: 1280, height: 800 } }, site.url);
      await context.addInitScript(persistentStorage, [false, false]);
      await page.reload();
      await waitForStatus(page, 'No project');
      await page.waitForTimeout(300);
      assert.deepEqual(await page.evaluate(() => window.__storageCalls), { persisted: 0, persist: 0 }, 'not asked at the start');
      const settings = page.getByRole('button', { name: 'Settings' });
      await newProjectWith(page, 1);
      await page.waitForFunction(() => document.querySelector('[data-attention]') !== null);
      assert.deepEqual(await page.evaluate(() => window.__storageCalls), { persisted: 1, persist: 1 });
      assert.equal(await messages(page).count(), 0, 'no message over the canvases');
      // The mark has words for a screen reader: the warning is the button's description.
      assert.equal(await settings.getAttribute('aria-describedby') !== null, true);
      await drawPiece(page, square(60));
      await waitForStatus(page, '2 pieces');
      await waitForSaved(page);
      assert.deepEqual(await page.evaluate(() => window.__storageCalls), { persisted: 1, persist: 1 }, 'once per session');
      await shot(page, 'storage-warning');
      // Settings shows the warning in a banner with Export project; the mark goes.
      await settings.click();
      const panel = page.getByRole('dialog', { name: 'Settings' });
      await panel.getByText(WARNING).waitFor();
      await settled(page);
      await axe(page, 'Settings with the storage warning');
      await shot(page, 'storage-warning-settings');
      const download = page.waitForEvent('download');
      await panel.getByRole('button', { name: 'Export project' }).click();
      assert.equal((await download).suggestedFilename(), 'Untitled.toile');
      await page.keyboard.press('Escape');
      assert.equal(await page.locator('[data-attention]').count(), 0, 'the mark goes once Settings opened');

      // The Open project dialog shows the state, with Export project.
      await page.getByRole('button', { name: 'File' }).click();
      await page.getByRole('menuitem', { name: /Open project/ }).click();
      const dialog = page.getByRole('dialog', { name: 'Open project' });
      await dialog.getByText(WARNING).waitFor();
      await settled(page);
      await axe(page, 'Open project dialog with the storage warning');
      await shot(page, 'storage-warning-dialog');
      const again = page.waitForEvent('download');
      await dialog.getByRole('button', { name: 'Export project' }).click();
      assert.equal((await again).suggestedFilename(), 'Untitled.toile');
      await page.keyboard.press('Escape');

      // The next start: asked again after a change, but no mark (the warning is in Settings and the dialog).
      await page.reload();
      await waitForStatus(page, '2 pieces');
      // Between the two pieces (the reload zooms to fit them).
      await drawPiece(page, square(-20));
      await waitForStatus(page, '3 pieces');
      await waitForSaved(page);
      assert.deepEqual(await page.evaluate(() => window.__storageCalls), { persisted: 1, persist: 1 });
      await page.waitForTimeout(300);
      assert.equal(await page.locator('[data-attention]').count(), 0, 'the mark shows once on this device');
      assert.equal(await messages(page).count(), 0);
      assert.deepEqual(problems, []);
      await context.close();
    });

    await check('persistent storage given: no message; the Open project dialog says that projects are kept', async () => {
      const { context, page, problems } = await openApp({ viewport: { width: 1280, height: 800 } }, site.url);
      await context.addInitScript(persistentStorage, [false, true]);
      await page.reload();
      await waitForStatus(page, 'No project');
      await newProjectWith(page, 1);
      await page.waitForFunction(() => window.__storageCalls.persist === 1);
      await page.waitForTimeout(300);
      assert.equal(await messages(page).count(), 0);
      assert.equal(await page.locator('[data-attention]').count(), 0, 'no mark');
      await page.getByRole('button', { name: 'File' }).click();
      await page.getByRole('menuitem', { name: /Open project/ }).click();
      const dialog = page.getByRole('dialog', { name: 'Open project' });
      await dialog.getByText('Projects are kept on this device.').waitFor();
      await settled(page);
      assert.equal(await dialog.getByRole('button', { name: 'Export project' }).count(), 0);
      await axe(page, 'Open project dialog, projects kept');
      assert.deepEqual(problems, []);
      await context.close();
    });
  } finally {
    site.server.close();
  }
}
