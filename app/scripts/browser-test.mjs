// Browser test of the production build. Run `npm run build` first.
// It serves dist/ with a plain static file server (like any host), opens it in Chromium and does
// what a person does: start a new project from the menu and with the keyboard, then reads the status bar.
// The 2D canvas checks read pixels from screenshots and compare them with the canvas tokens (CSS variables).
// Playwright is not a dependency: the test uses the copy on the machine (require('playwright')).
// SCREENSHOTS=<folder> saves a screenshot of each view.
import assert from 'node:assert/strict';
import { mkdir, readFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { createRequire } from 'node:module';
import { extname, join, normalize, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { inflateSync } from 'node:zlib';
import { viewportChecks } from './browser-test-3d.mjs';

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
  '.glb': 'model/gltf-binary',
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

// Software WebGPU (SwiftShader) headless on localhost. ANGLE on Vulkan lets the compositor share the
// WebGPU canvas texture: without the last two switches Chromium loses the device at the first frame
// ("Could not find SharedImageBackingFactory ... WebgpuSwapChainTexture").
const WEBGPU_ARGS = ['--enable-unsafe-webgpu', '--use-webgpu-adapter=swiftshader', '--use-angle=vulkan', '--enable-features=Vulkan'];
const browser = await chromium.launch({ args: WEBGPU_ARGS });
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


// ---------------------------------------------------------------------------------------------
// 2D canvas helpers

/** Decodes an 8-bit RGB or RGBA PNG (what Playwright screenshots are). */
function decodePng(buffer) {
  let offset = 8;
  let width = 0;
  let height = 0;
  let channels = 0;
  const data = [];
  while (offset < buffer.length) {
    const length = buffer.readUInt32BE(offset);
    const type = buffer.toString('ascii', offset + 4, offset + 8);
    const body = buffer.subarray(offset + 8, offset + 8 + length);
    if (type === 'IHDR') {
      width = body.readUInt32BE(0);
      height = body.readUInt32BE(4);
      assert.equal(body[8], 8, 'PNG bit depth');
      assert.equal(body[12], 0, 'PNG interlace');
      channels = { 2: 3, 6: 4 }[body[9]];
      assert.ok(channels, `PNG color type ${body[9]}`);
    } else if (type === 'IDAT') data.push(body);
    offset += 12 + length;
  }
  const raw = inflateSync(Buffer.concat(data));
  const stride = width * channels;
  const pixels = Buffer.alloc(height * stride);
  for (let y = 0; y < height; y++) {
    const filter = raw[y * (stride + 1)];
    const line = raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1));
    for (let x = 0; x < stride; x++) {
      const a = x >= channels ? pixels[y * stride + x - channels] : 0;
      const b = y > 0 ? pixels[(y - 1) * stride + x] : 0;
      const c = x >= channels && y > 0 ? pixels[(y - 1) * stride + x - channels] : 0;
      const p = a + b - c;
      const paeth = Math.abs(p - a) <= Math.abs(p - b) && Math.abs(p - a) <= Math.abs(p - c) ? a : Math.abs(p - b) <= Math.abs(p - c) ? b : c;
      const predictor = [0, a, b, (a + b) >> 1, paeth][filter];
      pixels[y * stride + x] = (line[x] + predictor) & 0xff;
    }
  }
  return { width, height, at: (x, y) => [...pixels.subarray(y * stride + x * channels, y * stride + x * channels + 3)] };
}

/** The 2D canvas, its view (data attributes) and its place on the page, in CSS px. */
async function canvasInfo(page) {
  return page.evaluate(() => {
    const canvas = document.querySelector('canvas');
    const rect = canvas.getBoundingClientRect();
    const d = canvas.dataset;
    return {
      left: rect.left,
      top: rect.top,
      width: rect.width,
      height: rect.height,
      pixelWidth: canvas.width,
      pixelHeight: canvas.height,
      ratio: window.devicePixelRatio,
      zoom: Number(d.zoom),
      scale: Number(d.scale),
      originX: Number(d.originX),
      originY: Number(d.originY),
    };
  });
}

/** The CSS position on the page of a pattern point in mm. */
function pageXY(info, [x, y]) {
  return [info.left + info.originX + x * info.scale, info.top + info.originY + y * info.scale];
}

/** Waits until the canvas has drawn the last change (two animation frames). */
async function afterFrames(page) {
  await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))));
}

/** A screenshot of the page as pixels; `at(x, y)` takes page CSS px. */
async function grab(page, ratio) {
  await afterFrames(page);
  const png = decodePng(await page.screenshot());
  return { ...png, css: (x, y) => png.at(Math.floor(x * ratio), Math.floor(y * ratio)) };
}

/** The canvas colors of the current theme, from the CSS variables (sRGB hex), as [r, g, b]. */
async function canvasColors(page) {
  const hex = await page.evaluate(() => {
    const style = getComputedStyle(document.documentElement);
    return Object.fromEntries(['canvas-bg', 'canvas-grid', 'canvas-grid-major', 'canvas-outline'].map((n) => [n, style.getPropertyValue(`--${n}`).trim()]));
  });
  return Object.fromEntries(
    Object.entries(hex).map(([name, value]) => {
      assert.match(value, /^#[0-9a-f]{6}$/i, `--${name} is not a hex color: ${value}`);
      return [name, [1, 3, 5].map((i) => parseInt(value.slice(i, i + 2), 16))];
    }),
  );
}

/** 0 for canvas-bg, 1 for canvas-outline: how much of the outline color a pixel has. */
function inkOf(pixel, colors) {
  const luminance = ([r, g, b]) => 0.2126 * r + 0.7152 * g + 0.0722 * b;
  const bg = luminance(colors['canvas-bg']);
  return (luminance(pixel) - bg) / (luminance(colors['canvas-outline']) - bg);
}

/** Waits until the view has not changed for 200 ms (a wheel can arrive as several events), then reads it. */
async function settledView(page) {
  let last = '';
  for (let i = 0; i < 50; i++) {
    await page.waitForTimeout(100);
    const now = await page.evaluate(() => JSON.stringify(document.querySelector('canvas').dataset));
    if (now === last) break;
    last = now;
  }
  return canvasInfo(page);
}

const near = (a, b, tolerance = 2) => a.every((v, i) => Math.abs(v - b[i]) <= tolerance);

/** Asserts that a device pixel within `reach` device px of the page CSS point has `color`. */
function assertColorNear(image, ratio, [x, y], color, label, reach = 2) {
  const cx = Math.floor(x * ratio);
  const cy = Math.floor(y * ratio);
  const seen = [];
  for (let dy = -reach; dy <= reach; dy++) {
    for (let dx = -reach; dx <= reach; dx++) {
      const pixel = image.at(cx + dx, cy + dy);
      if (near(pixel, color)) return;
      seen.push(pixel.join(','));
    }
  }
  assert.fail(`${label}: no pixel near (${x.toFixed(1)}, ${y.toFixed(1)}) is ${color.join(',')}; seen ${[...new Set(seen)].join(' ')}`);
}

/** Opens the app with WebGPU and waits until the canvas shows the pattern (a zoom in the status bar). */
async function openCanvas(contextOptions = { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 }) {
  const opened = await openApp(contextOptions);
  await opened.page.waitForFunction(() => document.querySelector('canvas')?.dataset.zoom, null, { timeout: 10_000 });
  await afterFrames(opened.page);
  return opened;
}

/** Clicks Dark or Light and waits until the page has the theme. */
async function setTheme(page, theme) {
  await page.getByRole('radio', { name: theme }).click();
  await page.waitForFunction((t) => document.documentElement.dataset.theme === t, theme.toLowerCase());
}

async function zoomLabel(page) {
  return (await page.getByTestId('zoom').innerText()).replace(/\s+/g, ' ').trim();
}

/** The pattern point (mm) under a page CSS position. */
function mmAt(info, [x, y]) {
  return [(x - info.left - info.originX) / info.scale, (y - info.top - info.originY) / info.scale];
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
    // The menu takes the focus a moment after it shows (more so while the canvas starts).
    await page.waitForFunction(() => document.activeElement?.closest('[role="menu"]') != null);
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


  // ---- 2D canvas (ticket 02) ----

  // Known places of the sample piece (crates/engine/src/sample.rs): center front at x = 0 mm from
  // y = 80 to 450, waist at y = 450. Grid: minor 10 mm, major 100 mm at the fitted zoom.
  const MAJOR_LINE = [100, 305]; // on the 100 mm vertical line, inside the piece, 5 mm from horizontal lines
  const MINOR_LINE = [110, 305];
  const INSIDE = [105, 305]; // inside the piece, 5 mm from all grid lines: no fill, so the background
  const OUTSIDE = [-25, 255]; // left of the piece, 5 mm from all grid lines
  const OUTLINE = [0, 265]; // the center front line, between two horizontal grid lines

  for (const theme of ['Dark', 'Light']) {
    await check(`2D canvas draws the grid and the sample piece in the ${theme.toLowerCase()} tokens`, async () => {
      const { context, page, problems } = await openCanvas();
      if (theme === 'Light') await setTheme(page, 'Light');
      const info = await canvasInfo(page);
      assert.ok(info.scale * 10 >= 12, `minor lines fully shown at the fitted zoom (${info.scale} px/mm)`);
      for (const point of [MAJOR_LINE, MINOR_LINE, INSIDE, OUTSIDE, OUTLINE]) {
        const [x, y] = pageXY(info, point);
        assert.ok(x > info.left + 4 && x < info.left + info.width - 4 && y > info.top + 4 && y < info.top + info.height - 4, `${point} is on the canvas`);
      }
      const colors = await canvasColors(page);
      const image = await grab(page, info.ratio);
      assert.ok(near(image.css(...pageXY(info, INSIDE)), colors['canvas-bg'], 1), `inside the piece: ${image.css(...pageXY(info, INSIDE))} is canvas-bg ${colors['canvas-bg']}`);
      assert.ok(near(image.css(...pageXY(info, OUTSIDE)), colors['canvas-bg'], 1), 'outside the piece: canvas-bg');
      assertColorNear(image, info.ratio, pageXY(info, MAJOR_LINE), colors['canvas-grid-major'], '100 mm grid line');
      assertColorNear(image, info.ratio, pageXY(info, MINOR_LINE), colors['canvas-grid'], '10 mm grid line');
      assertColorNear(image, info.ratio, pageXY(info, OUTLINE), colors['canvas-outline'], 'piece outline');
      await shot(page, `canvas-${theme.toLowerCase()}`);
      assert.deepEqual(problems, []);
      await context.close();
    });
  }

  await check('2D canvas: a theme change redraws the canvas at once', async () => {
    const { context, page } = await openCanvas();
    const info = await canvasInfo(page);
    const dark = await canvasColors(page);
    await setTheme(page, 'Light');
    const light = await canvasColors(page);
    assert.notDeepEqual(dark['canvas-bg'], light['canvas-bg']);
    const image = await grab(page, info.ratio);
    assert.ok(near(image.css(...pageXY(info, OUTSIDE)), light['canvas-bg'], 1));
    assertColorNear(image, info.ratio, pageXY(info, OUTLINE), light['canvas-outline'], 'outline after the theme change');
    await setTheme(page, 'Dark');
    assert.ok(near((await grab(page, info.ratio)).css(...pageXY(info, OUTSIDE)), dark['canvas-bg'], 1));
    await context.close();
  });

  await check('2D canvas: the mouse wheel and trackpad pinch zoom around the pointer; the status bar shows the zoom', async () => {
    const { context, page, problems } = await openCanvas();
    const fitted = await zoomLabel(page);
    assert.match(fitted, /^Zoom \d+ %$/);
    const before = await canvasInfo(page);
    // Whole CSS pixels: the wheel event has integer coordinates.
    const pointer = pageXY(before, [60, 200]).map(Math.round);
    await page.mouse.move(...pointer);
    await page.mouse.wheel(0, -200); // wheel up: zoom in
    const after = await settledView(page);
    assert.ok(after.zoom > before.zoom * 1.15, `zoom ${before.zoom} -> ${after.zoom}`);
    assert.equal(await zoomLabel(page), `Zoom ${Math.round(after.zoom * 100)} %`);
    assert.notEqual(await zoomLabel(page), fitted);
    const under = mmAt(before, pointer);
    const fixed = mmAt(after, pointer);
    assert.ok(Math.abs(fixed[0] - under[0]) < 0.01 && Math.abs(fixed[1] - under[1]) < 0.01, `the point under the pointer stays: ${under} -> ${fixed}`);

    // Trackpad pinch: Chrome sends wheel events with ctrlKey. The browser does not zoom the page.
    await page.keyboard.down('Control');
    await page.mouse.wheel(0, 50);
    await page.keyboard.up('Control');
    const pinched = await settledView(page);
    assert.ok(pinched.zoom < after.zoom * 0.9 && pinched.zoom > after.zoom * 0.4, `pinch zoom ${after.zoom} -> ${pinched.zoom}`);
    assert.equal(await page.evaluate(() => window.visualViewport?.scale ?? 1), 1);
    const stillFixed = mmAt(pinched, pointer);
    assert.ok(Math.abs(stillFixed[0] - under[0]) < 0.01 && Math.abs(stillFixed[1] - under[1]) < 0.01, `pinch: ${under} -> ${stillFixed}`);
    await shot(page, 'canvas-zoomed');

    // Zoom to fit (button, then Shift+1) gives the first view again.
    await page.getByRole('button', { name: 'Zoom to fit' }).click();
    assert.equal(await zoomLabel(page), fitted);
    await page.getByRole('menuitem').first().waitFor({ state: 'detached' }).catch(() => {});
    await page.keyboard.press('Shift+0');
    assert.equal(await zoomLabel(page), 'Zoom 100 %');
    await page.keyboard.press('Shift+1');
    assert.equal(await zoomLabel(page), fitted);
    await page.keyboard.press('+');
    assert.equal(await zoomLabel(page), `Zoom ${Math.round(before.zoom * Math.SQRT2 * 100)} %`);
    // View > Zoom to fit
    await page.getByRole('button', { name: 'View' }).click();
    await page.getByRole('menuitem', { name: /Zoom to fit/ }).click();
    assert.equal(await zoomLabel(page), fitted);
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('2D canvas: Space + drag and the middle button pan', async () => {
    const { context, page, problems } = await openCanvas();
    const start = await canvasInfo(page);
    const [x, y] = pageXY(start, [100, 300]);
    // Space + drag (the canvas has the focus after a click).
    await page.mouse.click(x, y);
    assert.equal(await page.evaluate(() => document.activeElement?.tagName), 'CANVAS');
    await page.keyboard.down(' ');
    assert.equal(await page.evaluate(() => document.querySelector('canvas').dataset.panning), 'ready');
    await page.mouse.down();
    await page.mouse.move(x + 30, y + 20, { steps: 3 });
    await page.mouse.up();
    await page.keyboard.up(' ');
    const panned = await canvasInfo(page);
    assert.ok(Math.abs(panned.originX - start.originX - 30) < 0.01 && Math.abs(panned.originY - start.originY - 20) < 0.01, 'Space + drag');
    assert.equal(panned.zoom, start.zoom);
    // A drag without Space does not pan.
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.mouse.move(x - 50, y - 50, { steps: 2 });
    await page.mouse.up();
    assert.equal((await canvasInfo(page)).originX, panned.originX);
    // Middle button.
    await page.mouse.move(x, y);
    await page.mouse.down({ button: 'middle' });
    await page.mouse.move(x - 40, y + 10, { steps: 3 });
    await page.mouse.up({ button: 'middle' });
    const middle = await canvasInfo(page);
    assert.ok(Math.abs(middle.originX - panned.originX + 40) < 0.01 && Math.abs(middle.originY - panned.originY - 10) < 0.01, 'middle button');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('2D canvas: two fingers pinch and pan, one finger pans (touch)', async () => {
    const { context, page, problems } = await openCanvas({ viewport: { width: 1180, height: 820 }, deviceScaleFactor: 2, hasTouch: true });
    const cdp = await context.newCDPSession(page);
    const touch = (type, points) =>
      cdp.send('Input.dispatchTouchEvent', { type, touchPoints: points.map(([x, y], id) => ({ x, y, id })) });
    const start = await canvasInfo(page);
    const [cx, cy] = [start.left + start.width / 2, start.top + start.height / 2];
    // Pinch out: the fingers go from 100 px to 200 px apart around the center.
    await touch('touchStart', [[cx - 50, cy], [cx + 50, cy]]);
    for (const d of [60, 70, 80, 90, 100]) await touch('touchMove', [[cx - d, cy], [cx + d, cy]]);
    await touch('touchEnd', []);
    const pinched = await canvasInfo(page);
    assert.ok(Math.abs(pinched.zoom / start.zoom - 2) < 0.01, `pinch: ${start.zoom} -> ${pinched.zoom}`);
    // Two fingers move together: pan.
    await touch('touchStart', [[cx - 50, cy], [cx + 50, cy]]);
    for (const d of [10, 20, 30]) await touch('touchMove', [[cx - 50 + d, cy + d], [cx + 50 + d, cy + d]]);
    await touch('touchEnd', []);
    const panned = await canvasInfo(page);
    assert.ok(Math.abs(panned.originX - pinched.originX - 30) < 0.5 && Math.abs(panned.originY - pinched.originY - 30) < 0.5, 'two-finger pan');
    assert.ok(Math.abs(panned.zoom - pinched.zoom) < 1e-9);
    // One finger pans (no drawing tool yet).
    await touch('touchStart', [[cx, cy]]);
    await touch('touchMove', [[cx + 15, cy - 5]]);
    await touch('touchEnd', []);
    const one = await canvasInfo(page);
    assert.ok(Math.abs(one.originX - panned.originX - 15) < 0.5 && Math.abs(one.originY - panned.originY + 5) < 0.5, 'one-finger pan');
    assert.equal(await page.evaluate(() => window.visualViewport?.scale ?? 1), 1, 'the page did not zoom');
    assert.match(await statusBar(page), new RegExp(`Zoom ${Math.round(one.zoom * 100)} %`));
    assert.deepEqual(problems, []);
    await context.close();
  });

  for (const ratio of [1, 1.5, 2, 3]) {
    await check(`2D canvas follows the pane size at devicePixelRatio ${ratio}: one canvas pixel per device pixel`, async () => {
      const { context, page, problems } = await openCanvas({ viewport: { width: 1180, height: 820 }, deviceScaleFactor: ratio });
      for (const viewport of [{ width: 1180, height: 820 }, { width: 820, height: 1180 }, { width: 1033, height: 701 }, { width: 320, height: 700 }]) {
        await page.setViewportSize(viewport);
        await page.waitForFunction(
          () => {
            const c = document.querySelector('canvas');
            const r = c.getBoundingClientRect();
            return Math.abs(c.width - r.width * devicePixelRatio) <= 1 && Math.abs(c.height - r.height * devicePixelRatio) <= 1;
          },
          null,
          { timeout: 5_000 },
        ).catch(() => {});
        const info = await canvasInfo(page);
        const size = `${JSON.stringify(viewport)}: canvas ${info.pixelWidth}x${info.pixelHeight}, box ${info.width}x${info.height} CSS px`;
        assert.ok(info.width > 50 && info.height > 50, size);
        assert.ok(Math.abs(info.pixelWidth - info.width * ratio) <= 1, size);
        assert.ok(Math.abs(info.pixelHeight - info.height * ratio) <= 1, size);
        // Sharp: the 1.5 CSS px outline covers at most ceil(1.5 × ratio) + 1 device pixels, and
        // one of them is (nearly) the full outline color. A stretched canvas spreads it more.
        const colors = await canvasColors(page);
        await page.getByRole('button', { name: 'Zoom to fit' }).click();
        const fitted = await canvasInfo(page);
        const [x, y] = pageXY(fitted, [0, 265]);
        const image = await grab(page, ratio);
        const row = Math.floor(y * ratio);
        const center = Math.floor(x * ratio);
        const ink = [];
        for (let px = center - 8; px <= center + 8; px++) ink.push(inkOf(image.at(px, row), colors));
        const covered = ink.filter((f) => f > 0.25).length;
        const profile = ink.map((f) => f.toFixed(2)).join(' ');
        assert.ok(Math.max(...ink) > 0.75, `${size}: outline too faint: ${profile}`);
        assert.ok(covered <= Math.ceil(1.5 * ratio) + 1, `${size}: outline spread over ${covered} px: ${profile}`);
      }
      await shot(page, `canvas-ratio-${ratio}`);
      assert.deepEqual(problems, []);
      await context.close();
    });
  }

  // ---- 3D view (ticket 12) ----
  await viewportChecks({ check, openApp, afterFrames, decodePng, shot });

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

  // Without WebGPU: Chromium without the WebGPU switches has navigator.gpu but no adapter here, and a
  // page without navigator.gpu is an old browser. The 2D pane shows a message; the rest works.
  {
    const plain = await chromium.launch();
    try {
      for (const [name, init, message] of [
        ['no adapter', null, 'WebGPU cannot start on this device.'],
        ['no navigator.gpu', () => delete Navigator.prototype.gpu, 'This browser does not have WebGPU. Use Safari 26 or later, Chrome or Edge.'],
      ]) {
        await check(`without WebGPU (${name}): the 2D and 3D panes show a message and the app works`, async () => {
          const context = await plain.newContext();
          const page = await context.newPage();
          const errors = [];
          page.on('pageerror', (error) => errors.push(error.message));
          if (init) await page.addInitScript(init);
          await page.goto(url);
          await waitForStatus(page, 'No project');
          const pane2d = page.getByRole('region', { name: '2D pattern' });
          const pane3d = page.getByRole('region', { name: '3D view' });
          await pane2d.getByText('The 2D pattern cannot show.').waitFor({ timeout: 10_000 });
          await pane2d.getByText(message).waitFor();
          await pane3d.getByText('The 3D view cannot show.').waitFor();
          await pane3d.getByText(message).waitFor();
          assert.equal(await page.locator('canvas').count(), 0);
          await page.getByRole('button', { name: 'File' }).click();
          await page.getByRole('menuitem', { name: /New project/ }).click();
          await waitForStatus(page, '0 pieces');
          assert.doesNotMatch(await statusBar(page), /Zoom/);
          assert.equal(await page.getByRole('button', { name: 'Zoom to fit' }).count(), 0);
          await page.getByRole('button', { name: 'View' }).click();
          assert.equal(await page.getByRole('menuitem', { name: /Zoom to fit/ }).getAttribute('aria-disabled'), 'true');
          await page.keyboard.press('Escape');
          await shot(page, `no-webgpu-${name.replaceAll(' ', '-').replace('.', '')}`);
          assert.deepEqual(errors, []);
          await context.close();
        });
      }
    } finally {
      await plain.close();
    }
  }
} finally {
  await browser.close();
  server.close();
}

const failed = results.filter((ok) => !ok).length;
console.log(`\nbrowser test: ${results.length - failed} passed, ${failed} failed`);
process.exitCode = failed ? 1 : 0;
