// Browser test of the production build. Run `npm run build` first.
// It serves dist/ with a plain static file server (like any host), opens it in Chromium and does
// what a person does: start a new project from the menu and with the keyboard, then reads the status bar.
// Playwright is not a dependency: the test uses the copy on the machine (require('playwright')).
// SCREENSHOTS=<folder> saves a screenshot of each view.
import assert from 'node:assert/strict';
import { mkdir, readFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { createRequire } from 'node:module';
import { extname, join, normalize, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const require = createRequire(import.meta.url);
const { chromium } = require('playwright');
const axeSource = await readFile(require.resolve('axe-core/axe.min.js'), 'utf8');

const dist = fileURLToPath(new URL('../dist/', import.meta.url));
const screenshots = process.env.SCREENSHOTS;

const TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.wasm': 'application/wasm',
  '.woff2': 'font/woff2',
  '.woff': 'font/woff',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.json': 'application/json',
};

/** A plain static file server on localhost. `wasmType` lets a check send .wasm with a wrong type. */
async function serve({ wasmType = TYPES['.wasm'] } = {}) {
  const server = createServer(async (req, res) => {
    const path = decodeURIComponent(new URL(req.url ?? '/', 'http://localhost').pathname);
    const file = normalize(join(dist, path.endsWith('/') ? `${path}index.html` : path));
    if (!file.startsWith(dist.endsWith(sep) ? dist : dist + sep)) return res.writeHead(403).end();
    try {
      const body = await readFile(file);
      const ext = extname(file);
      res.writeHead(200, { 'Content-Type': ext === '.wasm' ? wasmType : (TYPES[ext] ?? 'application/octet-stream') });
      res.end(body);
    } catch {
      res.writeHead(404).end('Not found');
    }
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  return { server, url: `http://localhost:${server.address().port}/` };
}

// WebGPU flags for the later canvas tickets: software WebGPU (SwiftShader) works headless on localhost.
const browser = await chromium.launch({ args: ['--enable-unsafe-webgpu', '--use-webgpu-adapter=swiftshader'] });
const { server, url } = await serve();
const results = [];

async function check(name, run) {
  try {
    await run();
    results.push(true);
    console.log(`ok    ${name}`);
  } catch (error) {
    results.push(false);
    console.log(`FAIL  ${name}\n      ${String(error?.stack ?? error).replaceAll('\n', '\n      ')}`);
  }
}

/** Opens the app in a new context and waits until the engine is ready. */
async function openApp(contextOptions = {}, at = url) {
  const context = await browser.newContext(contextOptions);
  const page = await context.newPage();
  const problems = [];
  const wasmResponses = [];
  page.on('pageerror', (error) => problems.push(`page error: ${error.message}`));
  page.on('console', (message) => {
    if (message.type() === 'error' || message.type() === 'warning') problems.push(`console ${message.type()}: ${message.text()}`);
  });
  page.on('response', (response) => {
    if (new URL(response.url()).pathname.endsWith('.wasm')) wasmResponses.push(response);
  });
  await page.goto(at);
  await waitForStatus(page, 'No project');
  return { context, page, problems, wasmResponses };
}

/** Waits until one item of the status bar (the footer) shows `text`. */
async function waitForStatus(page, text) {
  await page.waitForFunction(
    (expected) =>
      [...document.querySelectorAll('footer .tl-statusbar > *')].some((item) => item.textContent?.trim() === expected),
    text,
    { timeout: 10_000 },
  );
}

async function statusBar(page) {
  return (await page.getByRole('contentinfo').innerText()).replace(/\s+/g, ' ').trim();
}

async function axe(page, label) {
  await page.addScriptTag({ content: axeSource });
  const { violations, passes } = await page.evaluate(() =>
    window.axe.run(document, { runOnly: { type: 'tag', values: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'] } }),
  );
  assert.ok(passes.some((rule) => rule.id === 'color-contrast'), `axe did not check the contrast (${label})`);
  const summary = violations.map((v) => `${v.id}: ${v.help} (${v.nodes.map((n) => n.target.join(' ')).join(', ')})`);
  assert.deepEqual(summary, [], `axe found problems (${label})`);
}

async function shot(page, name) {
  if (!screenshots) return;
  await mkdir(screenshots, { recursive: true });
  await page.screenshot({ path: join(screenshots, `${name}.png`) });
}

/** Fails if any part of the page is wider than the window (WCAG reflow), or the status bar is off screen. */
async function assertFitsWindow(page) {
  const layout = await page.evaluate(() => ({
    width: window.innerWidth,
    height: window.innerHeight,
    scrollWidth: document.documentElement.scrollWidth,
    footerBottom: document.querySelector('footer')?.getBoundingClientRect().bottom ?? Infinity,
  }));
  assert.ok(layout.scrollWidth <= layout.width, `page is wider than the window: ${JSON.stringify(layout)}`);
  assert.ok(layout.footerBottom <= layout.height + 0.5, `status bar is not on screen: ${JSON.stringify(layout)}`);
}

try {
  await check('the app and the engine load from a static server; .wasm is application/wasm', async () => {
    const { context, page, problems, wasmResponses } = await openApp();
    assert.equal(wasmResponses.length, 1, 'one .wasm request');
    assert.equal(wasmResponses[0].status(), 200);
    assert.equal(wasmResponses[0].headers()['content-type'], 'application/wasm');
    assert.equal(await page.title(), 'Toile');
    assert.match(await statusBar(page), /No project/);
    await shot(page, 'desktop-start');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('File > New project: the status bar shows "0 pieces"', async () => {
    const { context, page, problems } = await openApp();
    await page.getByRole('button', { name: 'File' }).click();
    await shot(page, 'desktop-file-menu');
    await page.getByRole('menuitem', { name: /New project/ }).click();
    await waitForStatus(page, '0 pieces');
    assert.match(await statusBar(page), /Project open 0 pieces Tool Select/);
    await page.getByText('The project has no pieces.').waitFor();
    await shot(page, 'desktop-new-project');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Ctrl+N (Cmd+N on Apple): the status bar shows "0 pieces"', async () => {
    const { context, page, problems } = await openApp();
    await page.keyboard.press('ControlOrMeta+n');
    await waitForStatus(page, '0 pieces');
    assert.equal(context.pages().length, 1, 'the browser did not open a window');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Ctrl+N does nothing while the File menu is open', async () => {
    const { context, page } = await openApp();
    await page.getByRole('button', { name: 'File' }).click();
    await page.getByRole('menu').waitFor();
    await page.keyboard.press('ControlOrMeta+n');
    await page.keyboard.press('Escape');
    assert.match(await statusBar(page), /No project/);
    await context.close();
  });

  await check('axe: no WCAG 2.2 A or AA problems (dark, light, open menu)', async () => {
    const { context, page } = await openApp();
    await axe(page, 'dark, no project');
    await page.keyboard.press('ControlOrMeta+n');
    await waitForStatus(page, '0 pieces');
    await axe(page, 'dark, new project');
    await page.getByRole('radio', { name: 'Light' }).click();
    assert.equal(await page.evaluate(() => document.documentElement.dataset.theme), 'light');
    await axe(page, 'light, new project');
    await shot(page, 'desktop-light');
    await page.getByRole('button', { name: 'File' }).click();
    await page.getByRole('menu').waitFor();
    await axe(page, 'light, File menu open');
    await context.close();
  });

  for (const [name, viewport] of [
    ['iPad landscape', { width: 1180, height: 820 }],
    ['iPad portrait', { width: 820, height: 1180 }],
    ['narrow window (Split View)', { width: 320, height: 700 }],
  ]) {
    await check(`${name} ${viewport.width}x${viewport.height}: touch density, fits the window, tap New project`, async () => {
      const { context, page, problems } = await openApp({ viewport, hasTouch: true, deviceScaleFactor: 2 });
      assert.equal(await page.evaluate(() => document.documentElement.dataset.density), 'touch');
      await assertFitsWindow(page);
      await page.getByRole('button', { name: 'File' }).tap();
      await page.getByRole('menuitem', { name: /New project/ }).tap();
      await waitForStatus(page, '0 pieces');
      await assertFitsWindow(page);
      await shot(page, name.split(' ')[0].toLowerCase() + '-' + viewport.width);
      assert.deepEqual(problems, []);
      await context.close();
    });
  }

  await check('a server that sends .wasm with another type also works (slower fallback)', async () => {
    const other = await serve({ wasmType: 'application/octet-stream' });
    try {
      const { context, page, problems } = await openApp({}, other.url);
      await page.keyboard.press('ControlOrMeta+n');
      await waitForStatus(page, '0 pieces');
      assert.ok(problems.length <= 1 && problems.every((p) => p.includes('application/wasm')), problems.join('\n'));
      await context.close();
    } finally {
      other.server.close();
    }
  });
} finally {
  await browser.close();
  server.close();
}

const failed = results.filter((ok) => !ok).length;
console.log(`\nbrowser test: ${results.length - failed} passed, ${failed} failed`);
process.exitCode = failed ? 1 : 0;
