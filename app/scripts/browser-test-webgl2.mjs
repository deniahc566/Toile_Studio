// Browser checks of ticket 40 (Toile without WebGPU), run by browser-test.mjs with its helpers. They
// use a Chromium without the WebGPU switches: it has navigator.gpu but no adapter here ("no
// adapter"); an init script removes navigator.gpu for an old browser ("no navigator.gpu", as Safari
// 17.5 on iPadOS 17). In both the app draws with WebGL2 (ANGLE on SwiftShader in headless Chromium):
// the 2D pattern (the reference piece, the grid, in both themes) and the 3D view (the avatar and a
// placed piece) are checked by their pixels, and against the same scene drawn with WebGPU (mean
// difference below 0.5 of 255; 0.07 when written). Simulate and the fit map are there (ticket 41:
// the cloth on the CPU, browser-test-cpu.mjs). Two more pages (a computer, an iPad) have neither
// WebGPU nor WebGL2: the panes show a message and the rest of the app works.
import assert from 'node:assert/strict';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const CANVAS_2D = 'canvas[aria-label="2D pattern canvas"]';
const CANVAS_3D = 'canvas[aria-label="3D view canvas"]';

// Known places of the reference piece (REFERENCE in browser-test.mjs) at the fitted zoom, as in the
// WebGPU checks of the 2D canvas.
const MAJOR_LINE = [100, 305];
const MINOR_LINE = [110, 305];
const INSIDE = [125, 305];
const OUTSIDE = [-25, 255];
const OUTLINE = [0, 265];

/** Removes navigator.gpu (a browser without WebGPU). */
function noWebGpu() {
  delete Navigator.prototype.gpu;
}

/** Removes navigator.gpu, and a canvas gives no WebGL2 context. */
function noWebGpuNoWebGl2() {
  delete Navigator.prototype.gpu;
  const getContext = HTMLCanvasElement.prototype.getContext;
  HTMLCanvasElement.prototype.getContext = function (type, ...rest) {
    return type === 'webgl2' ? null : getContext.call(this, type, ...rest);
  };
}

export async function webgl2Checks(h) {
  const { check, launchPlain, openWebGpu, url, waitForStatus, statusBar, afterFrames, decodePng, shot, axe, canvasColors, assertColorNear, near, drawPiece, REFERENCE } = h;
  const plain = await launchPlain();

  /** A page in the browser without WebGPU, with its errors. Console warnings are allowed (Chromium warns about WebGL). */
  async function open(init, contextOptions = { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 }) {
    const context = await plain.newContext(contextOptions);
    const page = await context.newPage();
    const problems = [];
    page.on('pageerror', (error) => problems.push(`page error: ${error.message}`));
    page.on('console', (message) => {
      if (message.type() === 'error') problems.push(`console error: ${message.text()}`);
    });
    if (init) await page.addInitScript(init);
    await page.goto(url);
    await waitForStatus(page, 'No project');
    return { context, page, problems };
  }

  /** The 2D canvas's position and view (its data attributes), as canvasInfo in browser-test.mjs. */
  async function info2d(page) {
    return page.evaluate((sel) => {
      const canvas = document.querySelector(sel);
      const rect = canvas.getBoundingClientRect();
      const d = canvas.dataset;
      return { left: rect.left, top: rect.top, width: rect.width, height: rect.height, ratio: devicePixelRatio, scale: Number(d.scale), originX: Number(d.originX), originY: Number(d.originY) };
    }, CANVAS_2D);
  }
  async function setTheme(page, theme) {
    await page.getByRole('radio', { name: theme }).click();
    await page.waitForFunction((t) => document.documentElement.dataset.theme === t, theme.toLowerCase());
  }

  const pageXY = (info, [x, y]) => [info.left + info.originX + x * info.scale, info.top + info.originY + y * info.scale];

  async function picture(page) {
    await afterFrames(page);
    const ratio = await page.evaluate(() => devicePixelRatio);
    const png = await page.screenshot();
    const image = decodePng(png);
    return { png, image, ratio, css: (x, y) => image.at(Math.floor(x * ratio), Math.floor(y * ratio)) };
  }

  /** The 2D pixel checks of the WebGPU canvas, on the WebGL2 canvas. */
  async function checkPattern(page, label) {
    const info = await info2d(page);
    const colors = await canvasColors(page);
    const shot2d = await picture(page);
    const at = (point) => shot2d.css(...pageXY(info, point));
    assert.ok(near(at(INSIDE), colors['canvas-bg'], 1), `${label}: inside the piece ${at(INSIDE)} is canvas-bg ${colors['canvas-bg']}`);
    assert.ok(near(at(OUTSIDE), colors['canvas-bg'], 1), `${label}: outside the piece ${at(OUTSIDE)} is canvas-bg`);
    assertColorNear(shot2d.image, info.ratio, pageXY(info, MAJOR_LINE), colors['canvas-grid-major'], `${label}: 100 mm grid line`);
    assertColorNear(shot2d.image, info.ratio, pageXY(info, MINOR_LINE), colors['canvas-grid'], `${label}: 10 mm grid line`);
    assertColorNear(shot2d.image, info.ratio, pageXY(info, OUTLINE), colors['canvas-outline'], `${label}: piece outline`);
  }

  /** The pixels of the 3D canvas: the selected cloth (warm: the gilt tint), the avatar (gray, not the background). */
  async function checkViewport(page, label) {
    const box = await page.locator(CANVAS_3D).boundingBox();
    const shot3d = await picture(page);
    const background = shot3d.css(box.x + 4, box.y + box.height - 4);
    const isCloth = ([r, , b]) => r - b >= 10 && r > 90;
    const isGray = ([r, g, b]) => Math.max(r, g, b) - Math.min(r, g, b) <= 8;
    let cloth = 0;
    let avatar = 0;
    let samples = 0;
    for (let y = box.y + 2; y < box.y + box.height - 2; y += 2) {
      for (let x = box.x + 2; x < box.x + box.width - 2; x += 2) {
        const pixel = shot3d.css(x, y);
        samples++;
        if (isCloth(pixel)) cloth++;
        else if (isGray(pixel) && !near(pixel, background, 6)) avatar++;
      }
    }
    assert.ok(cloth > samples * 0.01, `${label}: the placed piece shows (${cloth} of ${samples} samples)`);
    assert.ok(avatar > samples * 0.02, `${label}: the avatar shows (${avatar} of ${samples} samples; background ${background})`);
    return { cloth, avatar, samples };
  }

  /** A new project with the reference piece, selected and placed on the front of the torso. */
  async function buildScene(page) {
    await page.keyboard.press('ControlOrMeta+n');
    await waitForStatus(page, '0 pieces');
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.zoom, CANVAS_2D, { timeout: 10_000 });
    // At 18 % the reference piece fits around the origin.
    for (let i = 0; i < 5; i++) await page.keyboard.press('-');
    await drawPiece(page, REFERENCE);
    await waitForStatus(page, '1 piece');
    await page.keyboard.press('v');
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.avatar === 'ready', CANVAS_3D, { timeout: 20_000 });
    await page.locator('[data-point="torso-front"]').waitFor({ timeout: 10_000 });
    // The markers do not take pointer events: a tap on the canvas at a marker is a tap at the point.
    const front = await page.locator('[data-point="torso-front"]').boundingBox();
    await page.mouse.click(front.x + front.width / 2, front.y + front.height / 2);
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.placed === '1', CANVAS_3D, { timeout: 30_000 });
    // The toast about storage covers the bottom of both canvases.
    const close = page.getByRole('button', { name: 'Close message' });
    if (await close.count()) await close.first().click();
  }

  /** A screenshot and the boxes of the two canvases. */
  async function scenePicture(page) {
    await page.mouse.move(0, 0);
    const shotNow = await picture(page);
    return { ...shotNow, pattern: await page.locator(CANVAS_2D).boundingBox(), view: await page.locator(CANVAS_3D).boundingBox() };
  }

  /** The scene in the browser with WebGPU (software, SwiftShader). */
  async function webGpuReference() {
    const context = await openWebGpu({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 });
    const page = await context.newPage();
    await page.goto(url);
    await waitForStatus(page, 'No project');
    await page.waitForFunction(() => window.__toile?.graphics === 'webgpu', null, { timeout: 15_000 });
    await buildScene(page);
    const result = await scenePicture(page);
    await context.close();
    return result;
  }

  /**
   * Mean absolute difference (0–255) of two scene pictures in each canvas, every 2 CSS px. Both
   * canvases' bottom 120 px (toasts) are left out.
   */
  function compare(a, b) {
    /** The mean over the box, and over each band of 100 CSS px from its top (to find a difference). */
    const mean = (box, top, bottom) => {
      let sum = 0;
      let count = 0;
      const bands = [];
      for (let y = box.y + top; y < box.y + box.height - bottom; y += 2) {
        const band = Math.floor((y - box.y) / 100);
        bands[band] ??= { sum: 0, count: 0 };
        for (let x = box.x + 2; x < box.x + box.width - 2; x += 2) {
          const p = a.css(x, y);
          const q = b.css(x, y);
          const d = (Math.abs(p[0] - q[0]) + Math.abs(p[1] - q[1]) + Math.abs(p[2] - q[2])) / 3;
          sum += d;
          count++;
          bands[band].sum += d;
          bands[band].count++;
        }
      }
      return { mean: sum / count, bands: bands.map((band) => (band ? (band.sum / band.count).toFixed(2) : '-')).join(' ') };
    };
    assert.deepEqual([b.pattern, b.view], [a.pattern, a.view], 'the canvases are at the same places');
    const pattern = mean(a.pattern, 2, 120);
    const view = mean(a.view, 2, 120);
    return { pattern: pattern.mean, view: view.mean, bands: `2D by 100 px from the top: ${pattern.bands}; 3D: ${view.bands}` };
  }

  /** Saves the two pictures of a failed comparison in app/test-failures/ (CI uploads it). */
  function keepPictures(name, a, b) {
    const folder = fileURLToPath(new URL('../test-failures/', import.meta.url));
    mkdirSync(folder, { recursive: true });
    const file = name.replace(/[^a-z0-9]+/gi, '-');
    writeFileSync(join(folder, `${file}-webgpu.png`), a.png);
    writeFileSync(join(folder, `${file}-webgl2.png`), b.png);
  }

  let reference = null;
  try {
    for (const [name, init] of [
      ['no adapter', null],
      ['no navigator.gpu', noWebGpu],
    ]) {
      await check(`without WebGPU (${name}): WebGL2 draws the 2D pattern and the 3D view (avatar, placed piece) in both themes`, async () => {
        const { context, page, problems } = await open(init);
        await page.waitForFunction(() => window.__toile?.graphics === 'webgl2', null, { timeout: 15_000 });
        assert.match(await page.evaluate(() => window.__toile.adapter), /Gl/);
        assert.match(await statusBar(page), /Graphics WebGL2/);
        await buildScene(page);
        // Before the spacer and the save status (Saving or Saved), at the end.
        assert.match(await statusBar(page), /^Project open 1 piece .*Graphics WebGL2 Sav/);
        const pane3d = page.getByRole('region', { name: '3D view' });
        await checkViewport(page, 'light');
        // The same scene as WebGPU draws it.
        reference ??= await webGpuReference();
        const scene = await scenePicture(page);
        const same = compare(reference, scene);
        if (!(same.pattern < 0.5 && same.view < 0.5)) keepPictures(name, reference, scene);
        assert.ok(same.pattern < 0.5, `the 2D pattern as WebGPU draws it: mean difference ${same.pattern.toFixed(2)} of 255 (${same.bands})`);
        assert.ok(same.view < 0.5, `the 3D view as WebGPU draws it: mean difference ${same.view.toFixed(2)} of 255 (${same.bands})`);
        console.log(`      the same as WebGPU: 2D ${same.pattern.toFixed(2)}, 3D ${same.view.toFixed(2)} of 255`);
        await setTheme(page, 'Dark');
        await checkViewport(page, 'dark');
        await setTheme(page, 'Light');

        // Ticket 41: Simulate (the CPU solver) and the fit map are there, as with WebGPU, with no note.
        const simulate = pane3d.getByRole('button', { name: 'Simulate' });
        assert.equal(await simulate.isDisabled(), false);
        assert.equal(await simulate.getAttribute('aria-describedby'), null);
        assert.equal(await pane3d.getByRole('note').count(), 0);
        assert.equal(await pane3d.getByRole('button', { name: 'Fit map' }).count(), 1);
        await page.getByRole('button', { name: 'View' }).click();
        assert.equal(await page.getByRole('menuitemcheckbox', { name: 'Fit map' }).count(), 1);
        await page.keyboard.press('Escape');
        await page.getByRole('button', { name: 'Simulation', exact: true }).click();
        assert.equal(await page.getByRole('menuitem', { name: /^Simulate/ }).getAttribute('aria-disabled'), 'false');
        await page.keyboard.press('Escape');
        await page.getByRole('menu').waitFor({ state: 'detached' });

        // 2D: nothing selected, the piece as large as possible.
        await page.keyboard.press('Escape');
        await page.keyboard.press('Shift+1');
        await afterFrames(page);
        await checkPattern(page, 'light');
        await axe(page, `WebGL2 (${name})`);
        const file = name.replaceAll(' ', '-').replace('.', '');
        await shot(page, `webgl2-${file}-light`);

        await setTheme(page, 'Dark');
        await checkPattern(page, 'dark');
        await shot(page, `webgl2-${file}-dark`);
        assert.deepEqual(problems, []);

        // A lost WebGL2 context stops its pane (the pane logs the error); the other pane draws on.
        await page.evaluate((sel) => document.querySelector(sel).getContext('webgl2').getExtension('WEBGL_lose_context').loseContext(), CANVAS_3D);
        await pane3d.getByText('The 3D view stopped.').waitFor({ timeout: 10_000 });
        await pane3d.getByText('The graphics device stopped. Reload the page.').waitFor();
        assert.equal(await page.locator(CANVAS_3D).count(), 0);
        await checkPattern(page, 'dark, after the 3D context is lost');
        await context.close();
      });
    }

    for (const [name, contextOptions, message] of [
      ['a computer', {}, 'This browser does not have WebGPU or WebGL2. Use the latest version of Safari, Chrome, Edge or Firefox.'],
      [
        'an iPad',
        { userAgent: 'Mozilla/5.0 (iPad; CPU OS 14_8 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/14.1 Mobile/15E148 Safari/604.1' },
        'This iPad does not have WebGPU or WebGL2. Update iPadOS to version 17.5 or later.',
      ],
    ]) {
      await check(`without WebGPU and WebGL2 (${name}): the 2D and 3D panes show a message and the app works`, async () => {
        const { context, page, problems } = await open(noWebGpuNoWebGl2, contextOptions);
        const pane2d = page.getByRole('region', { name: '2D pattern' });
        const pane3d = page.getByRole('region', { name: '3D view' });
        await pane2d.getByText('The 2D pattern cannot show.').waitFor({ timeout: 10_000 });
        await pane2d.getByText(message).waitFor();
        await pane3d.getByText('The 3D view cannot show.').waitFor();
        await pane3d.getByText(message).waitFor();
        assert.equal(await page.locator('canvas').count(), 0);
        assert.equal(await page.evaluate(() => window.__toile.graphics), null);
        await page.getByRole('button', { name: 'File' }).click();
        await page.getByRole('menuitem', { name: /New project/ }).click();
        await waitForStatus(page, '0 pieces');
        assert.doesNotMatch(await statusBar(page), /Zoom|Graphics/);
        assert.equal(await page.getByRole('button', { name: 'Zoom to fit' }).count(), 0);
        await page.getByRole('button', { name: 'View' }).click();
        assert.equal(await page.getByRole('menuitem', { name: /Zoom to fit/ }).getAttribute('aria-disabled'), 'true');
        await page.keyboard.press('Escape');
        await axe(page, `no WebGPU and no WebGL2 (${name})`);
        await shot(page, `no-graphics-${name.replace('a ', '').replace('an ', '').replaceAll(' ', '-')}`);
        assert.deepEqual(problems, []);
        await context.close();
      });
    }
  } finally {
    await plain.close();
  }
}
