// Browser test of the production build. Run `npm run build` first.
// It serves dist/ with a plain static file server (like any host), opens it in Chromium and does
// what a person does: start a new project from the menu and with the keyboard, then reads the status bar;
// draw pieces with clicks and taps, select, rename, delete, undo and redo them; cancel and undo a draft without a keyboard (browser-test-draft.mjs); darts and pleats (browser-test-darts.mjs); Apple Pencil and touch
// rules with synthetic PointerEvents (pen mode, palms, long press); autosave, reload, the Open project
// dialog, export and open a .toile file, Export glTF (browser-test-export.mjs, with the Khronos validator); the pattern DXF (browser-test-dxf.mjs); measure a fabric (browser-test-measure.mjs); My fabrics across projects (browser-test-myfabrics.mjs); install as an app (browser-test-pwa.mjs); without WebGPU: WebGL2 (browser-test-webgl2.mjs) and the cloth on the CPU (browser-test-cpu.mjs).
// The 2D canvas checks read pixels from screenshots and compare them with the canvas tokens (CSS variables).
// Playwright is not a dependency: the test uses the copy on the machine (require('playwright')).
// SCREENSHOTS=<folder> saves a screenshot of each view. ONLY=<text> runs only the checks whose name has <text>.
// SHARD=<k>/<n> runs one of n parts that take about the same time (browser-test-parts.mjs; CI runs them on n machines at once).
// CHROMIUM=<file> runs another Chromium build (for example the one a CI runner gets).
import assert from 'node:assert/strict';
import { existsSync } from 'node:fs';
import { mkdir, readFile, readdir } from 'node:fs/promises';
import { createServer } from 'node:http';
import { createRequire } from 'node:module';
import { dirname, extname, join, normalize, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { inflateSync } from 'node:zlib';
import { viewportChecks } from './browser-test-3d.mjs';
import { editChecks } from './browser-test-edit.mjs';
import { marksChecks } from './browser-test-marks.mjs';
import { meshChecks } from './browser-test-mesh.mjs';
import { partOf } from './browser-test-parts.mjs';
import { pwaChecks } from './browser-test-pwa.mjs';
import { assertFitsWindow, hideInspector, openFile, setTheme, settled, showInspector, waitForStatus } from './browser-test-window.mjs';
import { sewChecks } from './browser-test-sew.mjs';

const require = createRequire(import.meta.url);
const { chromium } = require('playwright');
const axeSource = await readFile(require.resolve('axe-core/axe.min.js'), 'utf8');

const dist = fileURLToPath(new URL('../dist/', import.meta.url));
const screenshots = process.env.SCREENSHOTS;
const only = process.env.ONLY;
/** The part of the checks to run: number `part` (from 0) of `of`. */
const shard = (() => {
  if (!process.env.SHARD) return { part: 0, of: 1 };
  const match = /^([1-9]\d*)\/([1-9]\d*)$/.exec(process.env.SHARD);
  if (!match || Number(match[1]) > Number(match[2])) throw new Error(`SHARD is "${process.env.SHARD}": write <k>/<n>, for example 1/3`);
  return { part: Number(match[1]) - 1, of: Number(match[2]) };
})();
const partOfCheck = partOf(shard.of);
/** The checks of all parts so far. */
let checksSeen = 0;

const TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.wasm': 'application/wasm',
  '.woff2': 'font/woff2',
  '.woff': 'font/woff',
  '.ttf': 'font/ttf',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.json': 'application/json',
  '.webmanifest': 'application/manifest+json',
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
const executablePath = process.env.CHROMIUM || undefined;

/**
 * ANGLE (which draws the page) and WebGPU must use the same Vulkan device, SwiftShader. On a machine
 * with no Vulkan driver ANGLE cannot start and Chromium loses the WebGPU device at load ("A valid
 * external Instance reference no longer exists"); with Mesa's lavapipe ANGLE draws on lavapipe and
 * the WebGPU canvases come out black. So point the Vulkan loader at the SwiftShader that comes with
 * Chromium, unless the machine already chose a driver.
 */
function vulkanEnv() {
  if (process.env.VK_DRIVER_FILES || process.env.VK_ICD_FILENAMES) return undefined;
  const icd = join(dirname(executablePath ?? chromium.executablePath()), 'vk_swiftshader_icd.json');
  return existsSync(icd) ? { ...process.env, VK_DRIVER_FILES: icd } : undefined;
}

const browser = await chromium.launch({ args: WEBGPU_ARGS, executablePath, env: vulkanEnv() });
// The checks run in English (ticket 39): every context has the en-US locale unless a check gives
// another (browser-test-i18n.mjs starts in Vietnamese). And with reduced motion (ticket 62): no
// check waits for a menu to fade out; the motion checks (the splash, the press feedback) opt in.
pinLocale(browser);
const { server, url } = await serve();
const results = [];

/**
 * New contexts of `target` get the en-US locale and reduced motion unless the options give them.
 * The app starts in Vietnamese whatever the browser's language (v2, ticket 03), so an English
 * context also gets English as the saved choice of language (if the page has no choice). With
 * `firstStart: true` it does not: the app starts as on a new device.
 *
 * The 3D view shows the mannequin (v2 ticket 22): the checks compare pictures of it. With
 * `person: true` the app starts as for a person who did not choose, with the person.
 */
function pinLocale(target) {
  const newContext = target.newContext.bind(target);
  target.newContext = async ({ firstStart = false, person = false, ...options } = {}) => {
    const settings = { locale: 'en-US', reducedMotion: 'reduce', ...options };
    const context = await newContext(settings);
    if (!person) {
      await context.addInitScript(() => {
        try {
          if (!localStorage.getItem('toile.view-settings')) localStorage.setItem('toile.view-settings', JSON.stringify({ model: 'mannequin' }));
        } catch {
          // No localStorage: the app shows the person.
        }
      });
    }
    if (!firstStart && settings.locale.startsWith('en')) {
      await context.addInitScript(() => {
        try {
          if (!localStorage.getItem('toile.locale')) localStorage.setItem('toile.locale', 'en');
        } catch {
          // No localStorage (a check without it): the app starts in its default language.
        }
      });
    }
    return context;
  };
  return target;
}

/**
 * The address of the advanced editor (the MVP's editor, behind Advanced since ticket 03) at `at`,
 * if `at` has no screen: the MVP's checks open it, and the checks of the home screen open `at`.
 */
function advanced(at) {
  return new URL(at).hash ? at : `${at}#/advanced`;
}

async function check(name, run) {
  if (only && !name.includes(only)) return;
  checksSeen++;
  if (partOfCheck(name) !== shard.part) return;
  const start = performance.now();
  const took = () => `${((performance.now() - start) / 1000).toFixed(0)} s`;
  try {
    await run();
    results.push(true);
    console.log(`ok    ${name} (${took()})`);
  } catch (error) {
    results.push(false);
    console.log(`FAIL  ${name} (${took()})\n      ${String(error?.stack ?? error).replaceAll('\n', '\n      ')}`);
  }
}

/**
 * Opens the app's advanced editor (`at` with no screen gets #/advanced) in a new context of `target`
 * (default: the browser with WebGPU) and waits until the engine is ready (the status bar says `status`). `init` runs in the page before the app; with
 * `allowWarnings` console warnings are not problems (Chromium warns about WebGL).
 */
async function openApp(contextOptions = {}, at = advanced(url), status = 'No project', { target = browser, init = null, allowWarnings = false } = {}) {
  const context = await target.newContext(contextOptions);
  const page = await context.newPage();
  const problems = [];
  const wasmResponses = [];
  page.on('pageerror', (error) => problems.push(`page error: ${error.message}`));
  page.on('console', (message) => {
    if (message.type() === 'error' || (message.type() === 'warning' && !allowWarnings)) problems.push(`console ${message.type()}: ${message.text()}`);
  });
  if (init) await page.addInitScript(init);
  page.on('response', (response) => {
    if (new URL(response.url()).pathname.endsWith('.wasm')) wasmResponses.push(response);
  });
  await page.goto(advanced(at));
  await waitForStatus(page, status);
  return { context, page, problems, wasmResponses };
}

async function statusBar(page) {
  return (await page.getByRole('contentinfo').innerText()).replace(/\s+/g, ' ').trim();
}

async function axe(page, label) {
  // Let transitions end first: right after a theme change a button's background is still on its
  // way to the new color while its text already has it, and axe would measure that mix.
  await settled(page);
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

// ---- The 3D view and the cloth (browser-test-cpu.mjs) ----

const CANVAS_3D = 'canvas[aria-label="3D view canvas"]';

/** Metres as millimetres with two decimals ("12.34 mm"), for the logs. */
const mm = (m) => `${(m * 1000).toFixed(2)} mm`;

/** The simulation's test hook (window.__toileSimulation): its info, and how far its seams are open. */
const simulationInfo = (page) => page.evaluate(() => window.__toileSimulation.info());
const seamGaps = (page) => page.evaluate(() => window.__toileSimulation.seams());

/** The 3D canvas as pixels after the next frames: `at(x, y)` in canvas CSS px (with the device pixel ratio), and its box on the page. */
async function picture3d(page) {
  const box = await page.evaluate((sel) => {
    const r = document.querySelector(sel).getBoundingClientRect();
    return { left: r.left, top: r.top, width: r.width, height: r.height, ratio: window.devicePixelRatio };
  }, CANVAS_3D);
  const image = await grab(page, box.ratio);
  return { box, at: (x, y) => image.css(box.left + x, box.top + y) };
}

/** The colors of the cloth: the default fabric (ecru) is warm, denim is blue. */
const warm = ([r, , b]) => r - b >= 10 && r > 90;
const blue = ([r, , b]) => b - r >= 15;

/** A page point on the cloth: the pixel of the cloth's color (`test`) nearest the middle of all of them, in the canvas's top 3/4. */
async function onCloth(page, test) {
  const pic = await picture3d(page);
  const cloth = [];
  for (let y = 2; y < pic.box.height * 0.75; y += 2) {
    for (let x = 2; x < pic.box.width - 2; x += 2) if (test(pic.at(x, y))) cloth.push([x, y]);
  }
  assert.ok(cloth.length > 200, `the cloth shows (${cloth.length} px)`);
  const mx = cloth.reduce((sum, p) => sum + p[0], 0) / cloth.length;
  const my = cloth.reduce((sum, p) => sum + p[1], 0) / cloth.length;
  let best = cloth[0];
  for (const p of cloth) if (Math.hypot(p[0] - mx, p[1] - my) < Math.hypot(best[0] - mx, best[1] - my)) best = p;
  return [pic.box.left + best[0], pic.box.top + best[1]];
}

/** Chromium without the WebGPU switches (the app draws with WebGL2, the cloth runs on the CPU), launched at the first openPlain. */
let plainBrowser = null;

/**
 * A page of the app in the browser without WebGPU (openApp), open (no project), with its errors:
 * console warnings are allowed (Chromium warns about WebGL). `init` runs in the page before the app.
 */
async function openPlain(init, contextOptions = { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 }) {
  plainBrowser ??= pinLocale(await chromium.launch({ executablePath }));
  return openApp(contextOptions, url, 'No project', { target: plainBrowser, init, allowWarnings: true });
}

/** A screenshot of the page as pixels (after the next frames); `css(x, y)` takes page CSS px; `buffer` is the PNG file. */
async function grab(page, ratio) {
  await afterFrames(page);
  const buffer = await page.screenshot();
  const png = decodePng(buffer);
  return { ...png, buffer, css: (x, y) => png.at(Math.floor(x * ratio), Math.floor(y * ratio)) };
}

/** The canvas colors of the current theme, from the CSS variables (sRGB hex), as [r, g, b]. */
async function canvasColors(page) {
  const hex = await page.evaluate(() => {
    const style = getComputedStyle(document.documentElement);
    return Object.fromEntries(
      ['canvas-bg', 'canvas-grid', 'canvas-grid-major', 'canvas-outline', 'canvas-internal', 'selection-line'].map((n) => [
        n,
        style.getPropertyValue(`--${n}`).trim(),
      ]),
    );
  });
  return Object.fromEntries(
    Object.entries(hex).map(([name, value]) => {
      assert.match(value, /^#[0-9a-f]{6}$/i, `--${name} is not a hex color: ${value}`);
      return [name, [1, 3, 5].map((i) => parseInt(value.slice(i, i + 2), 16))];
    }),
  );
}

/** An 8-bit sRGB channel in linear light (0–1). */
function linear(value) {
  const c = value / 255;
  return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
}

/**
 * 0 for canvas-bg, 1 for canvas-outline: how much of the outline color a pixel has. In linear light,
 * where the canvas blends, so a line that covers half a pixel gives 0.5 in both themes.
 */
function inkOf(pixel, colors) {
  const luminance = ([r, g, b]) => 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b);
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

// The reference piece that the canvas checks draw (ticket 03 removed the sample piece): a front
// bodice with straight lines, center front at x = 0 mm from y = 80 to 450, waist at y = 450. All
// points are on the 10 mm grid, so grid snap gives them exactly.
const REFERENCE = [[0, 80], [70, 0], [190, 40], [210, 230], [200, 450], [0, 450]];

/** Opens the app with WebGPU and waits until the canvas shows (a zoom in the status bar). */
async function openCanvas(contextOptions = { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 }) {
  const opened = await openApp(contextOptions);
  await opened.page.waitForFunction(() => document.querySelector('canvas')?.dataset.zoom, null, { timeout: 10_000 });
  await afterFrames(opened.page);
  return opened;
}

/** Clicks the points (mm) with the Draw tool, then closes the outline on the first point (or with Enter). */
async function drawPiece(page, points, { close = 'first' } = {}) {
  // A menu that closes (File > New project) fades out over the canvas: a click then goes to it.
  await page.waitForFunction(() => !document.querySelector('[role="menu"]') && getComputedStyle(document.body).pointerEvents !== 'none');
  await page.keyboard.press('p');
  const info = await canvasInfo(page);
  for (const point of points) await page.mouse.click(...pageXY(info, point));
  if (close === 'first') await page.mouse.click(...pageXY(info, points[0]));
  else if (close === 'enter') await page.keyboard.press('Enter');
}

/** Starts a new project with the reference piece, then shows it as large as possible with nothing selected and the Select tool. */
async function openCanvasWithPiece(contextOptions) {
  const opened = await openCanvas(contextOptions);
  const { page } = opened;
  await page.keyboard.press('ControlOrMeta+n');
  await waitForStatus(page, '0 pieces');
  // At 18 % the piece fits around the origin at the center of the canvas.
  for (let i = 0; i < 5; i++) await page.keyboard.press('-');
  await drawPiece(page, REFERENCE);
  await waitForStatus(page, '1 piece');
  await page.keyboard.press('Escape'); // clear the selection: the outline is canvas-outline again
  await page.keyboard.press('v');
  await page.keyboard.press('Shift+1');
  await afterFrames(page);
  return opened;
}

/** The names in the pieces list, and the selected ones. */
async function pieceRows(page) {
  return page.evaluate(() => {
    const rows = [...document.querySelectorAll('[role="tree"][aria-label="Pieces"] [role="treeitem"]')];
    // The piece's name (a row also has its fabric's name after the chip, ticket 62).
    const name = (row) => row.querySelector('.tl-tree__name').textContent.trim();
    return {
      names: rows.map(name),
      selected: rows.filter((row) => row.getAttribute('aria-selected') === 'true').map(name),
    };
  });
}

/** The read-only values of the piece inspector. */
async function pieceValues(page) {
  return page.evaluate(() =>
    Object.fromEntries(['width', 'height', 'area', 'perimeter'].map((n) => [n, document.querySelector(`[data-testid="piece-${n}"]`)?.textContent])),
  );
}

async function zoomLabel(page) {
  return (await page.getByTestId('zoom').innerText()).replace(/\s+/g, ' ').trim();
}

/** The pattern point (mm) under a page CSS position. */
function mmAt(info, [x, y]) {
  return [(x - info.left - info.originX) / info.scale, (y - info.top - info.originY) / info.scale];
}

// ---- Helpers of ticket 43 (browser-test-draft.mjs) ----

/**
 * The texts of Undo and Redo in the Edit menu ("Undo point", "Redo"). `tap`: open the menu with a
 * tap (no mouse); `keepOpen`: leave it open to tap an item next; else Esc closes it.
 */
async function historyLabels(page, { tap = false, keepOpen = false } = {}) {
  const edit = page.getByRole('button', { name: 'Edit', exact: true });
  await (tap ? edit.tap() : edit.click());
  const items = page.getByRole('menuitem');
  await items.first().waitFor();
  const [undo, redo] = (await items.allInnerTexts()).map((text) => text.split('\n')[0].trim());
  if (!keepOpen) {
    await page.keyboard.press('Escape');
    await page.getByRole('menu').waitFor({ state: 'detached' });
  }
  return [undo, redo];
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
    await page.getByRole('region', { name: 'No pieces' }).waitFor();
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

  // ---- Brand surfaces (ticket 24): Ecru by default, Fraunces, the splash and the empty states ----

  /** Opens the app and holds the .wasm until `release()`, so the splash stays. */
  async function openHeld(contextOptions = { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 }) {
    const context = await browser.newContext(contextOptions);
    const page = await context.newPage();
    const problems = [];
    page.on('pageerror', (error) => problems.push(`page error: ${error.message}`));
    page.on('console', (message) => {
      if (message.type() === 'error' || message.type() === 'warning') problems.push(`console ${message.type()}: ${message.text()}`);
    });
    let release;
    const held = new Promise((resolve) => (release = resolve));
    await page.route('**/*.wasm', async (route) => {
      await held;
      await route.continue();
    });
    await page.goto(advanced(url));
    await page.getByRole('status', { name: 'Toile starts' }).waitFor();
    return { context, page, problems, release };
  }

  /** True when the Fraunces file is loaded (a FontFace of the family, and document.fonts.check). */
  const frauncesLoaded = (page, size) =>
    page.evaluate(
      (font) =>
        [...document.fonts].some((face) => face.family.replaceAll('"', '') === 'Fraunces' && face.status === 'loaded') &&
        document.fonts.check(font),
      `${size}px Fraunces`,
    );

  await check('starts in Ecru: the splash (the mark draws itself, the name in Fraunces), then the No project empty state; axe in both themes', async () => {
    const { context, page, problems, release } = await openHeld({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, reducedMotion: 'no-preference' });
    const root = () => page.evaluate(() => ({ theme: document.documentElement.dataset.theme, inert: document.querySelector('.app').inert }));
    assert.deepEqual(await root(), { theme: 'light', inert: true });
    // The mark draws itself, line by line (CSS animation on pathLength="1").
    const engraving = await page.evaluate(() => getComputedStyle(document.querySelector('.tl-splash [pathLength]')).animationName);
    assert.equal(engraving, 'tl-engrave');
    // The name is in Fraunces (self-hosted; block display, so no fallback serif shows first).
    await page.waitForFunction(() => document.fonts.status === 'loaded');
    assert.ok(await frauncesLoaded(page, 56), 'Fraunces is loaded');
    assert.match(await page.locator('.tl-splash__name').evaluate((el) => getComputedStyle(el).fontFamily), /^Fraunces/);
    await settled(page);
    await axe(page, 'light, splash');
    await shot(page, 'splash-light');
    await page.evaluate(() => (document.documentElement.dataset.theme = 'dark'));
    await axe(page, 'dark, splash');
    await shot(page, 'splash-dark');
    await page.evaluate(() => (document.documentElement.dataset.theme = 'light'));

    release();
    await waitForStatus(page, 'No project');
    assert.deepEqual(await root(), { theme: 'light', inert: false });
    // The 2D pane: the toile repeat, a plate with a motif and the title in Fraunces, the actions.
    const empty = page.getByRole('region', { name: 'No project' });
    await empty.waitFor();
    assert.ok(await empty.locator('.tl-empty__toile').isVisible(), 'the toile repeat');
    assert.ok(await empty.locator('.tl-empty__art svg').isVisible(), 'the motif');
    const title = empty.getByRole('heading', { level: 2, name: 'No project' });
    assert.match(await title.evaluate((el) => getComputedStyle(el).fontFamily), /^Fraunces/);
    assert.ok(await frauncesLoaded(page, 32), 'Fraunces is loaded for the title');
    assert.equal(await empty.getByRole('button', { name: 'Open project' }).isEnabled(), true);
    await shot(page, 'empty-project-light');
    // The 3D viewport keeps its neutral gray ground: no toile there.
    assert.equal(await page.getByRole('region', { name: '3D view' }).locator('.tl-toile').count(), 0);

    // New project: the No pieces empty state; Draw piece takes the Draw tool and the canvas has the focus.
    await empty.getByRole('button', { name: 'New project' }).click();
    await waitForStatus(page, '0 pieces');
    const noPieces = page.getByRole('region', { name: 'No pieces' });
    await noPieces.getByText('Draw a piece with the Draw piece tool (P).').waitFor();
    await shot(page, 'empty-pieces-light');
    await noPieces.getByRole('button', { name: 'Draw piece' }).click();
    await noPieces.waitFor({ state: 'detached' });
    assert.match(await statusBar(page), /Tool Draw piece/);
    assert.equal(await page.evaluate(() => document.activeElement?.getAttribute('aria-label')), '2D pattern canvas');
    // The Select tool gives the empty state again.
    await page.keyboard.press('v');
    await noPieces.waitFor();

    // A narrow pane (Split View): the plate without the repeat, and it fits the window.
    await page.setViewportSize({ width: 320, height: 700 });
    await page.waitForFunction(() => getComputedStyle(document.querySelector('.tl-empty__toile')).display === 'none');
    await assertFitsWindow(page);
    const plate = await noPieces.locator('.tl-empty__plate').boundingBox();
    assert.ok(plate.x >= 0 && plate.x + plate.width <= 320, `the plate fits: ${JSON.stringify(plate)}`);
    assert.ok(await noPieces.getByRole('button', { name: 'Draw piece' }).isVisible(), 'the action shows in a narrow pane');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('with reduced motion the mark shows at once (no engraving animation)', async () => {
    const { context, page, release } = await openHeld({ viewport: { width: 1280, height: 800 }, reducedMotion: 'reduce' });
    const style = await page.evaluate(() => {
      const path = getComputedStyle(document.querySelector('.tl-splash [pathLength]'));
      return { animation: path.animationName, offset: parseFloat(path.strokeDashoffset) };
    });
    assert.deepEqual(style, { animation: 'none', offset: 0 });
    release();
    await waitForStatus(page, 'No project');
    await context.close();
  });

  await check('axe: no WCAG 2.2 A or AA problems (Ecru and Nocturne: No project, No pieces, open menu)', async () => {
    const { context, page } = await openApp();
    assert.equal(await page.evaluate(() => document.documentElement.dataset.theme), 'light');
    await axe(page, 'light, no project');
    await setTheme(page, 'Dark');
    await axe(page, 'dark, no project');
    await page.keyboard.press('ControlOrMeta+n');
    await waitForStatus(page, '0 pieces');
    await axe(page, 'dark, new project');
    await shot(page, 'desktop-dark');
    await setTheme(page, 'Light');
    await axe(page, 'light, new project');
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

  // Known places of the reference piece (REFERENCE): center front at x = 0 mm from y = 80 to 450,
  // waist at y = 450. Grid: minor 10 mm, major 100 mm at the fitted zoom.
  const MAJOR_LINE = [100, 305]; // on the 100 mm vertical line, inside the piece, 5 mm from horizontal lines
  const MINOR_LINE = [110, 305];
  const INSIDE = [125, 305]; // inside the piece, 5 mm from all grid lines and off the grainline (x = 105): no fill, so the background
  const OUTSIDE = [-25, 255]; // left of the piece, 5 mm from all grid lines
  const OUTLINE = [0, 265]; // the center front line, between two horizontal grid lines

  for (const theme of ['Light', 'Dark']) {
    await check(`2D canvas draws the grid and a piece in the ${theme.toLowerCase()} tokens`, async () => {
      const { context, page, problems } = await openCanvasWithPiece();
      if (theme === 'Dark') await setTheme(page, 'Dark');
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
    const { context, page } = await openCanvasWithPiece();
    const info = await canvasInfo(page);
    const light = await canvasColors(page);
    await setTheme(page, 'Dark');
    const dark = await canvasColors(page);
    assert.notDeepEqual(light['canvas-bg'], dark['canvas-bg']);
    const image = await grab(page, info.ratio);
    assert.ok(near(image.css(...pageXY(info, OUTSIDE)), dark['canvas-bg'], 1));
    assertColorNear(image, info.ratio, pageXY(info, OUTLINE), dark['canvas-outline'], 'outline after the theme change');
    await setTheme(page, 'Light');
    assert.ok(near((await grab(page, info.ratio)).css(...pageXY(info, OUTSIDE)), light['canvas-bg'], 1));
    await context.close();
  });

  await check('2D canvas: the mouse wheel and trackpad pinch zoom around the pointer; the status bar shows the zoom', async () => {
    const { context, page, problems } = await openCanvasWithPiece();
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
    const { context, page, problems } = await openCanvasWithPiece();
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
    // A project with one small piece near the top left corner (with no piece the No pieces empty
    // state covers the canvas), so the middle of the canvas is empty. Then the Select tool.
    const { context, page, problems } = await openDrawing({ viewport: { width: 1180, height: 820 }, deviceScaleFactor: 2, hasTouch: true });
    const corner = await canvasInfo(page);
    // Points on the 10 mm grid (snap is on), 30 to 80 CSS px from the top left corner of the canvas.
    const mm = (dx, dy) => mmAt(corner, [corner.left + dx, corner.top + dy]).map((v) => Math.round(v / 10) * 10);
    await drawPiece(page, [mm(30, 30), mm(80, 30), mm(80, 80), mm(30, 80)], { close: 'enter' });
    await waitForStatus(page, '1 piece');
    await page.keyboard.press('Escape');
    await page.keyboard.press('v');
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
    // One finger pans (with the Select tool).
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

  // ---- Draw a piece (ticket 03) ----

  // A piece with a slanted edge: A(0, 0) B(100, 0) C(100, 60) D(30, 60). Its axis-aligned edges are on
  // grid lines; the pixel checks use a point on the edge D -> A between grid lines.
  const QUAD = [[0, 0], [100, 0], [100, 60], [30, 60]];
  const ON_SLANT = [22.5, 45];

  /** A new project at 50 %: the QUAD fits around the origin. */
  async function openDrawing(contextOptions) {
    const opened = await openCanvas(contextOptions);
    await opened.page.keyboard.press('ControlOrMeta+n');
    await waitForStatus(opened.page, '0 pieces');
    await opened.page.keyboard.press('-');
    await opened.page.keyboard.press('-');
    return opened;
  }

  await check('Draw piece (P): clicks add points, a click on the first point closes; the list, the inspector and the canvas show the piece', async () => {
    const { context, page, problems } = await openDrawing();
    // The tool and its shortcut in the tooltip.
    await page.getByRole('radio', { name: 'Draw piece' }).hover();
    await page.locator('.tl-tooltip', { hasText: 'Draw piece' }).waitFor();
    assert.equal((await page.locator('.tl-tooltip kbd').innerText()).trim(), 'P');
    await page.mouse.move(0, 0);
    await page.keyboard.press('p');
    assert.match(await statusBar(page), /Tool Draw piece/);
    assert.equal(await page.evaluate(() => document.querySelector('canvas').dataset.tool), 'draw');
    await page.getByTestId('draw-hint').getByText('Click or tap to add the first point of a piece.').waitFor();

    const info = await canvasInfo(page);
    assert.equal(await page.evaluate(() => Number(document.querySelector('canvas').dataset.gridStep)), 10, 'snap step 10 mm at 50 %');
    const colors = await canvasColors(page);
    // Clicks 2 mm away from the grid points: snap puts them on the grid.
    for (const [x, y] of QUAD) await page.mouse.click(...pageXY(info, [x + 2, y - 2]));
    await page.getByTestId('draw-hint').getByText(/Click or tap the first point, or select Close piece \(Enter\)/).waitFor();
    // The placed lines are drawn before the piece exists.
    let image = await grab(page, info.ratio);
    assertColorNear(image, info.ratio, pageXY(info, [65, 60]), colors['canvas-outline'], 'placed line C -> D');
    await shot(page, 'draw-outline');
    await page.mouse.click(...pageXY(info, [1, 1]));
    await waitForStatus(page, '1 piece');

    assert.deepEqual(await pieceRows(page), { names: ['Piece 1'], selected: ['Piece 1'] }, 'the new piece is selected');
    assert.equal(await page.getByRole('textbox', { name: 'Name' }).inputValue(), 'Piece 1');
    assert.deepEqual(await pieceValues(page), { width: '100.0 mm', height: '60.0 mm', area: '51.0 cm²', perimeter: '297.1 mm' });
    image = await grab(page, info.ratio);
    assertColorNear(image, info.ratio, pageXY(info, ON_SLANT), colors['selection-line'], 'selected outline');
    await shot(page, 'draw-piece-selected');
    await axe(page, 'a piece in the list and the inspector');

    // Esc clears the selection: the outline color.
    await page.keyboard.press('Escape');
    assert.deepEqual((await pieceRows(page)).selected, []);
    image = await grab(page, info.ratio);
    assertColorNear(image, info.ratio, pageXY(info, ON_SLANT), colors['canvas-outline'], 'outline');
    assert.ok(near(image.css(...pageXY(info, [55, 25])), colors['canvas-bg'], 1), 'no fill (between grid lines)');

    // Undo and redo with the keys: the piece goes and comes back.
    await page.keyboard.press('ControlOrMeta+z');
    await waitForStatus(page, '0 pieces');
    image = await grab(page, info.ratio);
    assert.ok(near(image.css(...pageXY(info, ON_SLANT)), colors['canvas-bg'], 1), 'no outline after undo');
    await page.keyboard.press('ControlOrMeta+Shift+z');
    await waitForStatus(page, '1 piece');
    image = await grab(page, info.ratio);
    assertColorNear(image, info.ratio, pageXY(info, ON_SLANT), colors['canvas-outline'], 'outline after redo');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Rename, undo and redo with the buttons and the Edit menu', async () => {
    const { context, page, problems } = await openDrawing();
    await drawPiece(page, QUAD);
    await waitForStatus(page, '1 piece');
    const name = page.getByRole('textbox', { name: 'Name' });
    await name.fill('Front bodice');
    await name.press('Enter');
    assert.deepEqual((await pieceRows(page)).names, ['Front bodice']);
    await page.getByRole('button', { name: 'Undo' }).click();
    assert.deepEqual((await pieceRows(page)).names, ['Piece 1']);
    assert.equal(await name.inputValue(), 'Piece 1');
    await page.getByRole('button', { name: 'Redo' }).click();
    assert.deepEqual((await pieceRows(page)).names, ['Front bodice']);
    await page.getByRole('button', { name: 'Edit' }).click();
    await page.getByRole('menuitem', { name: /Undo rename piece/ }).click();
    assert.deepEqual((await pieceRows(page)).names, ['Piece 1']);
    await page.getByRole('button', { name: 'Edit' }).click();
    await page.getByRole('menuitem', { name: /Undo add piece/ }).click();
    await waitForStatus(page, '0 pieces');
    assert.equal(await page.getByRole('button', { name: 'Undo' }).isDisabled(), true);
    await shot(page, 'draw-undone');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Draw piece: Esc cancels, Backspace removes the last point, Enter closes', async () => {
    const { context, page, problems } = await openDrawing();
    await page.keyboard.press('p');
    const info = await canvasInfo(page);
    const colors = await canvasColors(page);
    await page.mouse.click(...pageXY(info, QUAD[0]));
    await page.mouse.click(...pageXY(info, QUAD[1]));
    await page.getByTestId('draw-hint').getByText(/A piece needs 3 or more points/).waitFor();
    // Enter with 2 points: no piece.
    await page.keyboard.press('Enter');
    assertColorNear(await grab(page, info.ratio), info.ratio, pageXY(info, [55, 0]), colors['canvas-outline'], 'placed line');
    await page.keyboard.press('Escape');
    await page.getByTestId('draw-hint').getByText('Click or tap to add the first point of a piece.').waitFor();
    // The placed line is gone (the pointer is away from it, so no rubber band there).
    await page.mouse.move(...pageXY(info, [-30, -30]));
    assert.ok(!(await grab(page, info.ratio)).css(...pageXY(info, [55, 0])).every((v, i) => Math.abs(v - colors['canvas-outline'][i]) <= 2), 'Esc removes the outline');
    assert.match(await statusBar(page), /0 pieces/);

    for (const point of [...QUAD, [60, 90]]) await page.mouse.click(...pageXY(info, point));
    await page.keyboard.press('Backspace');
    await page.keyboard.press('Enter');
    await waitForStatus(page, '1 piece');
    assert.deepEqual(await pieceValues(page), { width: '100.0 mm', height: '60.0 mm', area: '51.0 cm²', perimeter: '297.1 mm' });
    assert.match(await statusBar(page), /Tool Draw piece/, 'the Draw tool stays active');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Snap to grid: on, points go to the grid; off, they stay where the click is', async () => {
    const { context, page, problems } = await openDrawing();
    const info = await canvasInfo(page);
    const triangle = [[0, 0], [47, 0], [0, 33]];
    await drawPiece(page, triangle);
    await waitForStatus(page, '1 piece');
    assert.deepEqual(await pieceValues(page), { width: '50.0 mm', height: '30.0 mm', area: '7.5 cm²', perimeter: '138.3 mm' });

    const snap = page.getByRole('button', { name: 'Snap to grid' });
    assert.equal(await snap.getAttribute('aria-pressed'), 'true');
    await snap.click();
    assert.equal(await snap.getAttribute('aria-pressed'), 'false');
    const after = await canvasInfo(page);
    assert.deepEqual([after.zoom, after.originX, after.originY], [info.zoom, info.originX, info.originY], 'the view stays the same');
    assert.doesNotMatch(await page.getByTestId('draw-hint').innerText(), /Snap/);
    await page.keyboard.press('Escape');
    const offset = (point) => pageXY(info, [point[0] - 120, point[1] + 3]);
    for (const point of triangle) await page.mouse.click(...offset(point));
    await page.mouse.click(...offset(triangle[0]));
    await waitForStatus(page, '2 pieces');
    const values = await pieceValues(page);
    const width = parseFloat(values.width);
    const height = parseFloat(values.height);
    assert.ok(Math.abs(width - 47) < 0.6 && Math.abs(height - 33) < 0.6, `snap off: ${JSON.stringify(values)}`);
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Select tool: a click selects a piece; Delete, the context menu and the inspector delete it', async () => {
    const { context, page, problems } = await openDrawing();
    const info = await canvasInfo(page);
    await drawPiece(page, QUAD);
    await drawPiece(page, QUAD.map(([x, y]) => [x - 120, y]));
    await waitForStatus(page, '2 pieces');
    await page.keyboard.press('v');
    await page.keyboard.press('Escape');
    // A click inside a piece, then on its outline, selects it; on nothing clears the selection.
    await page.mouse.click(...pageXY(info, [50, 30]));
    assert.deepEqual((await pieceRows(page)).selected, ['Piece 1']);
    await page.mouse.click(...pageXY(info, [-120 + 22.5, 45]));
    assert.deepEqual((await pieceRows(page)).selected, ['Piece 2']);
    await page.mouse.click(...pageXY(info, [50, -40]));
    assert.deepEqual((await pieceRows(page)).selected, []);
    // A click in the list selects it on the canvas too.
    await page.getByRole('treeitem', { name: 'Piece 1' }).click();
    const colors = await canvasColors(page);
    assertColorNear(await grab(page, info.ratio), info.ratio, pageXY(info, ON_SLANT), colors['selection-line'], 'selected from the list');

    // Delete key (the canvas has the focus after a click).
    await page.mouse.click(...pageXY(info, [50, 30]));
    await page.keyboard.press('Delete');
    await waitForStatus(page, '1 piece');
    await page.keyboard.press('ControlOrMeta+z');
    await waitForStatus(page, '2 pieces');

    // Context menu on a piece: it selects the piece and deletes it.
    await page.mouse.click(...pageXY(info, [50, -40]));
    await page.mouse.click(...pageXY(info, [-70, 30]), { button: 'right' });
    await page.getByRole('menu').waitFor();
    assert.deepEqual((await pieceRows(page)).selected, ['Piece 2']);
    await shot(page, 'context-menu');
    await page.getByRole('menuitem', { name: /Delete piece/ }).click();
    await waitForStatus(page, '1 piece');
    // On nothing, Delete piece is off.
    await page.mouse.click(...pageXY(info, [50, -40]), { button: 'right' });
    assert.equal(await page.getByRole('menuitem', { name: /Delete piece/ }).getAttribute('aria-disabled'), 'true');
    await page.keyboard.press('Escape');
    // The inspector.
    await page.getByRole('treeitem', { name: 'Piece 1' }).click();
    await page.getByRole('button', { name: 'Delete piece' }).click();
    await waitForStatus(page, '0 pieces');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Draw piece with taps (touch): a tap adds a point, a one-finger drag still pans', async () => {
    const { context, page, problems } = await openDrawing({ viewport: { width: 1180, height: 820 }, deviceScaleFactor: 2, hasTouch: true });
    const cdp = await context.newCDPSession(page);
    const touch = (type, points) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: points.map(([x, y], id) => ({ x, y, id })) });
    const tap = async (point) => {
      await touch('touchStart', [point]);
      await touch('touchEnd', []);
    };
    await page.getByRole('radio', { name: 'Draw piece' }).tap();
    const start = await canvasInfo(page);
    // The 2D pane is narrow at this size: the QUAD 60 mm to the left stays on the canvas.
    const quad = QUAD.map(([x, y]) => [x - 60, y]);
    await tap(pageXY(start, quad[0]));
    await tap(pageXY(start, quad[1]));
    // A drag pans and adds no point.
    const [cx, cy] = pageXY(start, [-10, 120]);
    await touch('touchStart', [[cx, cy]]);
    for (const d of [10, 20, 30]) await touch('touchMove', [[cx + d, cy]]);
    await touch('touchEnd', []);
    const panned = await canvasInfo(page);
    assert.ok(Math.abs(panned.originX - start.originX - 30) < 0.5, 'one-finger pan');
    await page.getByTestId('draw-hint').getByText(/A piece needs 3 or more points/).waitFor();
    for (const point of [quad[2], quad[3], quad[0]]) await tap(pageXY(panned, point));
    await waitForStatus(page, '1 piece');
    assert.deepEqual(await pieceValues(page), { width: '100.0 mm', height: '60.0 mm', area: '51.0 cm²', perimeter: '297.1 mm' });
    await shot(page, 'draw-touch');
    assert.deepEqual(problems, []);
    await context.close();
  });

  // ---- Apple Pencil and touch gestures (ticket 06) ----
  // Synthetic PointerEvents on the canvas: Chromium has no real pen here. The rules are in
  // app/src/input/pointer-policy.svelte.ts (unit tests in pointer-policy.test.ts).

  const TOUCH_CONTEXT = { viewport: { width: 1180, height: 820 }, deviceScaleFactor: 2, hasTouch: true };
  const PEN = 21;

  /** Sends a synthetic PointerEvent to the 2D canvas at a page CSS position. */
  async function sendPointer(page, type, pointerType, pointerId, [x, y], extra = {}) {
    const pressed = type !== 'pointerup';
    await page.evaluate(
      ({ type, init }) => document.querySelector('canvas').dispatchEvent(new PointerEvent(type, { bubbles: true, cancelable: true, composed: true, ...init })),
      {
        type,
        init: {
          pointerType,
          pointerId,
          isPrimary: true,
          clientX: x,
          clientY: y,
          button: type === 'pointermove' ? -1 : 0,
          buttons: pressed ? 1 : 0,
          pressure: pressed ? 0.5 : 0,
          ...extra,
        },
      },
    );
  }

  async function tapWith(page, pointerType, pointerId, point) {
    await sendPointer(page, 'pointerdown', pointerType, pointerId, point);
    await sendPointer(page, 'pointerup', pointerType, pointerId, point);
  }

  /** Down at `from`, then 6 moves to `to` (page CSS px); it stays down. */
  async function pressAndMove(page, pointerType, pointerId, from, to, extra = {}) {
    await sendPointer(page, 'pointerdown', pointerType, pointerId, from, extra);
    for (let i = 1; i <= 6; i++) {
      const at = [from[0] + ((to[0] - from[0]) * i) / 6, from[1] + ((to[1] - from[1]) * i) / 6];
      await sendPointer(page, 'pointermove', pointerType, pointerId, at, extra);
    }
  }

  /** Down, `hold` ms, up, at one point. */
  async function holdWith(page, pointerType, pointerId, point, hold) {
    await sendPointer(page, 'pointerdown', pointerType, pointerId, point);
    await page.waitForTimeout(hold);
    await sendPointer(page, 'pointerup', pointerType, pointerId, point);
  }

  /** A drag to the right in three steps of 10 CSS px. */
  async function dragWith(page, pointerType, pointerId, [x, y]) {
    await sendPointer(page, 'pointerdown', pointerType, pointerId, [x, y]);
    for (const d of [10, 20, 30]) await sendPointer(page, 'pointermove', pointerType, pointerId, [x + d, y]);
    await sendPointer(page, 'pointerup', pointerType, pointerId, [x + 30, y]);
  }

  /** The Draw tool's hint, as one line. */
  async function drawHint(page) {
    await afterFrames(page);
    return (await page.getByTestId('draw-hint').innerText()).replace(/\s+/g, ' ').trim();
  }

  /** The largest ink (canvas-outline) within 3 device px of a page CSS point. */
  function inkNear(image, ratio, [x, y], colors) {
    let most = 0;
    for (let dy = -3; dy <= 3; dy++) {
      for (let dx = -3; dx <= 3; dx++) most = Math.max(most, inkOf(image.at(Math.floor(x * ratio) + dx, Math.floor(y * ratio) + dy), colors));
    }
    return most;
  }

  await check('Apple Pencil: the pen draws and hovers; then a finger tap adds no point, a finger drag pans, two fingers pinch, a palm is ignored', async () => {
    const { context, page, problems } = await openDrawing(TOUCH_CONTEXT);
    await page.keyboard.press('p');
    const info = await canvasInfo(page);
    const colors = await canvasColors(page);
    const quad = QUAD.map(([x, y]) => [x - 60, y]);
    assert.equal(await page.getByTestId('pen-mode').count(), 0, 'no pen mode before the pen');

    // Pen hover (Apple Pencil hover: pointermove without buttons) shows the rubber band, as the mouse does.
    await tapWith(page, 'pen', PEN, pageXY(info, quad[0]));
    const band = [-75, 15]; // halfway to the hover point (-90, 30), 5 mm from the grid lines
    assert.ok(inkNear(await grab(page, info.ratio), info.ratio, pageXY(info, band), colors) < 0.1, 'no rubber band there yet');
    await sendPointer(page, 'pointermove', 'pen', PEN, pageXY(info, [-90, 30]), { buttons: 0, pressure: 0 });
    assert.ok(inkNear(await grab(page, info.ratio), info.ratio, pageXY(info, band), colors) > 0.3, 'pen hover moves the rubber band');

    for (const point of [...quad.slice(1), quad[0]]) await tapWith(page, 'pen', PEN, pageXY(info, point));
    await waitForStatus(page, '1 piece');
    assert.deepEqual(await pieceValues(page), { width: '100.0 mm', height: '60.0 mm', area: '51.0 cm²', perimeter: '297.1 mm' });
    await page.getByTestId('pen-mode').waitFor();
    assert.match(await statusBar(page), /Pen mode/);
    await shot(page, 'pen-mode');

    // Pen mode: a finger does not draw (after the palm time of the pen).
    await page.waitForTimeout(600);
    await tapWith(page, 'touch', 31, pageXY(info, [-30, 120]));
    assert.match(await drawHint(page), /^Click or tap to add the first point of a piece\./, 'a finger tap adds no point');
    // One finger pans.
    const before = await canvasInfo(page);
    await dragWith(page, 'touch', 32, pageXY(before, [-10, 120]));
    const panned = await canvasInfo(page);
    assert.ok(Math.abs(panned.originX - before.originX - 30) < 0.5 && Math.abs(panned.originY - before.originY) < 0.5, 'one-finger pan');
    assert.match(await drawHint(page), /^Click or tap to add the first point/, 'the drag adds no point');
    // Two fingers pinch: from 100 to 200 px apart.
    const [cx, cy] = [panned.left + panned.width / 2, panned.top + panned.height / 2];
    await sendPointer(page, 'pointerdown', 'touch', 33, [cx - 50, cy]);
    await sendPointer(page, 'pointerdown', 'touch', 34, [cx + 50, cy], { isPrimary: false });
    for (const d of [60, 80, 100]) {
      await sendPointer(page, 'pointermove', 'touch', 33, [cx - d, cy]);
      await sendPointer(page, 'pointermove', 'touch', 34, [cx + d, cy], { isPrimary: false });
    }
    await sendPointer(page, 'pointerup', 'touch', 33, [cx - 100, cy]);
    await sendPointer(page, 'pointerup', 'touch', 34, [cx + 100, cy], { isPrimary: false });
    const pinched = await canvasInfo(page);
    assert.ok(Math.abs(pinched.zoom / panned.zoom - 2) < 0.01, `pinch: ${panned.zoom} -> ${pinched.zoom}`);

    // A palm that touches down during a pen stroke does nothing (Select tool: the pen stroke selects).
    await page.keyboard.press('v');
    const start = await canvasInfo(page);
    const [px, py] = pageXY(start, [-60, -40]);
    await sendPointer(page, 'pointerdown', 'pen', PEN, [px, py]);
    await sendPointer(page, 'pointermove', 'pen', PEN, [px + 20, py]);
    await sendPointer(page, 'pointerdown', 'touch', 35, [px + 200, py + 100]);
    for (const d of [20, 40, 60]) await sendPointer(page, 'pointermove', 'touch', 35, [px + 200 + d, py + 100]);
    await sendPointer(page, 'pointerup', 'touch', 35, [px + 260, py + 100]);
    await sendPointer(page, 'pointerup', 'pen', PEN, [px + 20, py]);
    // A finger right after the pen lifts is a palm too.
    await dragWith(page, 'touch', 36, [px + 200, py + 100]);
    const after = await canvasInfo(page);
    assert.deepEqual([after.originX, after.originY, after.zoom], [start.originX, start.originY, start.zoom], 'the palms did not pan');
    assert.match(await statusBar(page), /1 piece/);
    assert.equal(await page.evaluate(() => window.visualViewport?.scale ?? 1), 1, 'the page did not zoom');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Long press (finger, then pen) opens the context menu of the piece, and draws, drags or pans nothing; Stop pen mode', async () => {
    const { context, page, problems } = await openDrawing(TOUCH_CONTEXT);
    await page.keyboard.press('p');
    const info = await canvasInfo(page);
    const quad = QUAD.map(([x, y]) => [x - 60, y]);
    // A session without a pen: a finger draws.
    for (const point of [...quad, quad[0]]) await tapWith(page, 'touch', 41, pageXY(info, point));
    await waitForStatus(page, '1 piece');
    assert.equal(await page.getByTestId('pen-mode').count(), 0);
    await page.keyboard.press('Escape');
    assert.deepEqual((await pieceRows(page)).selected, []);
    const inside = pageXY(info, [-10, 30]);

    // A finger long press: the menu, the piece is selected, no point, no pan.
    await holdWith(page, 'touch', 42, inside, 700);
    await page.getByRole('menu').waitFor();
    assert.deepEqual((await pieceRows(page)).selected, ['Piece 1']);
    assert.equal((await page.getByRole('menuitem', { name: /Delete piece/ }).getAttribute('aria-disabled')) ?? 'false', 'false');
    await shot(page, 'long-press-menu');
    await page.keyboard.press('Escape');
    await page.getByRole('menu').waitFor({ state: 'detached' });
    assert.match(await drawHint(page), /^Click or tap to add the first point/, 'the long press adds no point');
    assert.deepEqual(await canvasInfo(page), info, 'the long press does not pan');

    // A move beyond the slop before 500 ms is a pan, not a long press.
    await sendPointer(page, 'pointerdown', 'touch', 43, inside);
    await sendPointer(page, 'pointermove', 'touch', 43, [inside[0] + 30, inside[1]]);
    await page.waitForTimeout(700);
    await sendPointer(page, 'pointerup', 'touch', 43, [inside[0] + 30, inside[1]]);
    assert.equal(await page.getByRole('menu').count(), 0, 'no menu after a pan');
    const movedBy = await canvasInfo(page);
    assert.ok(Math.abs(movedBy.originX - info.originX - 30) < 0.5, 'the finger panned');
    await page.getByRole('button', { name: 'Zoom to fit' }).click();
    await page.keyboard.press('Escape');

    // The browser's own long press menu for a finger is dropped (one path): no menu.
    await page.evaluate(() =>
      document.querySelector('canvas').dispatchEvent(new PointerEvent('contextmenu', { bubbles: true, cancelable: true, pointerType: 'touch', clientX: 300, clientY: 300 })),
    );
    await page.waitForTimeout(100);
    assert.equal(await page.getByRole('menu').count(), 0, 'no menu from a touch contextmenu event');

    // A real (CDP) finger long press: one menu.
    const fitted = await canvasInfo(page);
    const cdp = await context.newCDPSession(page);
    const [ix, iy] = pageXY(fitted, [-10, 30]);
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: ix, y: iy, id: 0 }] });
    await page.waitForTimeout(800);
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    await page.getByRole('menu').waitFor();
    assert.equal(await page.getByRole('menu').count(), 1);
    await page.keyboard.press('Escape');
    await page.getByRole('menu').waitFor({ state: 'detached' });
    assert.match(await drawHint(page), /^Click or tap to add the first point/);

    // A pen long press: the menu, no point; pen mode is on.
    await page.keyboard.press('Escape'); // clear the selection
    await holdWith(page, 'pen', PEN, [ix, iy], 700);
    await page.getByRole('menu').waitFor();
    assert.deepEqual((await pieceRows(page)).selected, ['Piece 1']);
    await page.keyboard.press('Escape');
    await page.getByRole('menu').waitFor({ state: 'detached' });
    assert.match(await drawHint(page), /^Click or tap to add the first point/, 'the pen long press adds no point');
    await page.getByTestId('pen-mode').waitFor();

    // Stop pen mode: a finger draws again.
    await axe(page, 'pen mode in the status bar');
    await page.getByRole('button', { name: 'Stop pen mode' }).tap();
    assert.equal(await page.getByTestId('pen-mode').count(), 0);
    await page.waitForTimeout(600);
    await tapWith(page, 'touch', 44, pageXY(fitted, [-60, -40]));
    assert.match(await drawHint(page), /A piece needs 3 or more points/, 'a finger tap adds a point');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('touch density on a coarse pointer (hasTouch + isMobile), compact with a mouse', async () => {
    const touch = await openApp({ ...TOUCH_CONTEXT, isMobile: true });
    assert.equal(await touch.page.evaluate(() => document.documentElement.dataset.density), 'touch');
    const box = await touch.page.getByRole('radio', { name: 'Select' }).boundingBox();
    assert.ok(box.width >= 44 && box.height >= 44, `tool button ${box.width}x${box.height}`);
    assert.deepEqual(touch.problems, []);
    await touch.context.close();
    const mouse = await openApp();
    assert.equal(await mouse.page.evaluate(() => document.documentElement.dataset.density), 'compact');
    await mouse.context.close();
  });

  await check('2D canvas: no browser touch defaults (CSS), no page zoom by Safari gesture events, no rubber band', async () => {
    const { context, page, problems } = await openCanvas(TOUCH_CONTEXT);
    const css = await page.evaluate(() => {
      const canvas = getComputedStyle(document.querySelector('canvas'));
      const app = document.querySelector('.app').getBoundingClientRect();
      return {
        touchAction: canvas.touchAction,
        overscroll: canvas.overscrollBehavior,
        userSelect: canvas.userSelect,
        webkitUserSelect: canvas.webkitUserSelect,
        tapHighlight: canvas.webkitTapHighlightColor,
        html: getComputedStyle(document.documentElement).overscrollBehavior,
        body: getComputedStyle(document.body).overscrollBehavior,
        bodyOverflow: getComputedStyle(document.body).overflow,
        appHeight: app.height,
        windowHeight: window.innerHeight,
      };
    });
    assert.deepEqual(css, {
      touchAction: 'none',
      overscroll: 'none',
      userSelect: 'none',
      webkitUserSelect: 'none',
      tapHighlight: 'rgba(0, 0, 0, 0)',
      html: 'none',
      body: 'none',
      bodyOverflow: 'hidden',
      appHeight: css.windowHeight,
      windowHeight: css.windowHeight,
    });
    // Chromium does not know -webkit-touch-callout (Safari's loupe and callout): read the built CSS.
    const assets = join(dist, 'assets');
    const files = (await readdir(assets)).filter((f) => f.endsWith('.css'));
    const surface = (await Promise.all(files.map((f) => readFile(join(assets, f), 'utf8')))).join('').match(/\.tl-surface\{[^}]*\}/)?.[0] ?? '';
    for (const rule of ['touch-action:none', 'overscroll-behavior:none', '-webkit-user-select:none', '-webkit-touch-callout:none', '-webkit-tap-highlight-color:transparent']) {
      assert.ok(surface.includes(rule), `.tl-surface has ${rule}: ${surface}`);
    }
    // Safari's gesture events are prevented on the canvas, also while fingers pinch (no page zoom).
    const box = await canvasInfo(page);
    const [cx, cy] = [box.left + box.width / 2, box.top + box.height / 2];
    await sendPointer(page, 'pointerdown', 'touch', 51, [cx, cy]);
    await sendPointer(page, 'pointerdown', 'touch', 52, [cx + 80, cy], { isPrimary: false });
    const prevented = await page.evaluate(() =>
      ['gesturestart', 'gesturechange', 'gestureend'].map((type) => {
        const event = new Event(type, { bubbles: true, cancelable: true });
        Object.assign(event, { scale: 1.5, clientX: 300, clientY: 300 });
        document.querySelector('canvas').dispatchEvent(event);
        return event.defaultPrevented;
      }),
    );
    await sendPointer(page, 'pointerup', 'touch', 51, [cx, cy]);
    await sendPointer(page, 'pointerup', 'touch', 52, [cx + 80, cy], { isPrimary: false });
    assert.deepEqual(prevented, [true, true, true]);
    assert.deepEqual(problems, []);
    await context.close();
  });

  for (const ratio of [1, 1.5, 2, 3]) {
    await check(`2D canvas follows the pane size at devicePixelRatio ${ratio}: one canvas pixel per device pixel`, async () => {
      const { context, page, problems } = await openCanvasWithPiece({ viewport: { width: 1180, height: 820 }, deviceScaleFactor: ratio });
      // No seam allowance (ticket 07): in a narrow window, after Zoom to fit, its dashed cutting
      // line is a few device pixels from the outline, inside the window that measures the outline.
      await showInspector(page);
      await page.locator('[role="tree"][aria-label="Pieces"] [role="treeitem"]').first().click();
      const allowance = page.getByRole('spinbutton', { name: 'Seam allowance', exact: true });
      await allowance.fill('0');
      await allowance.press('Enter');
      await allowance.blur();
      await page.keyboard.press('Escape'); // clear the selection: the outline is canvas-outline again
      await hideInspector(page); // the sheet would cover the canvas in the narrow windows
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
        // one of them is (nearly) the full outline color: at ratio 1, at least three quarters of
        // it (a line between two pixels). A stretched canvas spreads it more.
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
        assert.ok(Math.max(...ink) > 0.7, `${size}: outline too faint: ${profile}`);
        assert.ok(covered <= Math.ceil(1.5 * ratio) + 1, `${size}: outline spread over ${covered} px: ${profile}`);
      }
      await shot(page, `canvas-ratio-${ratio}`);
      assert.deepEqual(problems, []);
      await context.close();
    });
  }

  // ---- 3D view (ticket 12) ----
  await viewportChecks({ check, openApp, afterFrames, decodePng, shot });

  // ---- Autosave and projects (ticket 04) ----

  const saveState = (page) => page.evaluate(() => document.querySelector('[data-testid="save-state"]')?.dataset.state);

  /** Waits until autosave has the last change: "Saving" (500 ms after the change at least), then "Saved". */
  async function waitForSave(page) {
    await page.waitForFunction(() => document.querySelector('[data-testid="save-state"]')?.dataset.state === 'saving', null, { timeout: 5_000 });
    await waitForSaved(page);
  }

  async function waitForSaved(page) {
    await page.waitForFunction(() => document.querySelector('[data-testid="save-state"]')?.textContent === 'Saved', null, { timeout: 10_000 });
  }

  /** Types a value in an inspector field (Enter applies it). */
  async function setField(page, name, value) {
    const field = page.getByRole('spinbutton', { name, exact: true });
    await field.fill(String(value));
    await field.press('Enter');
  }

  /** The Undo item of the Edit menu ("Undo place piece"); the menu closes again. */
  async function undoLabel(page) {
    await page.getByRole('button', { name: 'Edit' }).click();
    const item = await page.getByRole('menuitem', { name: /^Undo/ }).innerText();
    await page.keyboard.press('Escape');
    // The open menu blocks pointer events on the page: the next tap must wait until it is closed.
    await page.getByRole('menu').waitFor({ state: 'detached' });
    await page.waitForFunction(() => getComputedStyle(document.body).pointerEvents !== 'none');
    return item.split('\n')[0].trim();
  }

  /** Waits until the 3D canvas has `data-<attr>` equal to `value` ("avatar", "ready"). */
  async function waitForCanvasData(page, attr, value, timeout = 30_000) {
    await page.waitForFunction(
      ([name, wanted]) => document.querySelector('canvas[aria-label="3D view canvas"]')?.dataset[name] === wanted,
      [attr, value],
      { timeout },
    );
  }

  async function openProjectDialog(page) {
    await page.getByRole('button', { name: 'File' }).click();
    await page.getByRole('menuitem', { name: /Open project/ }).click();
    const dialog = page.getByRole('dialog', { name: 'Open project' });
    await dialog.waitFor();
    return dialog;
  }

  /** The names of the projects in the Open project dialog. */
  async function projectRows(dialog) {
    return dialog.getByRole('listitem').evaluateAll((rows) => rows.map((row) => row.querySelector('.name')?.textContent));
  }

  await check('autosave: a piece is saved ("Saved") and is there again after a reload', async () => {
    const { context, page, problems } = await openDrawing();
    await waitForSaved(page);
    await drawPiece(page, QUAD);
    await waitForStatus(page, '1 piece');
    await waitForSave(page);
    await shot(page, 'autosave-saved');
    await page.reload();
    await waitForStatus(page, '1 piece');
    assert.match(await statusBar(page), /^Project open 1 piece .*Saved$/);
    assert.deepEqual((await pieceRows(page)).names, ['Piece 1']);
    assert.equal(await page.getByRole('button', { name: 'Undo' }).isDisabled(), true, 'the undo history is not saved');
    await page.waitForFunction(() => document.querySelector('canvas')?.dataset.zoom, null, { timeout: 10_000 });
    const info = await canvasInfo(page);
    const colors = await canvasColors(page);
    assertColorNear(await grab(page, info.ratio), info.ratio, pageXY(info, ON_SLANT), colors['canvas-outline'], 'the piece after the reload');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Open project dialog: two projects; open, rename and delete; a reload opens the last one', async () => {
    const { context, page, problems } = await openDrawing();
    await drawPiece(page, QUAD);
    await waitForStatus(page, '1 piece');
    await waitForSave(page);
    await page.keyboard.press('ControlOrMeta+n');
    await waitForStatus(page, '0 pieces');
    await waitForSaved(page);
    await drawPiece(page, QUAD);
    await drawPiece(page, QUAD.map(([x, y]) => [x - 120, y]));
    await waitForStatus(page, '2 pieces');
    await waitForSave(page);

    let dialog = await openProjectDialog(page);
    await page.waitForFunction(() => document.querySelectorAll('[role="dialog"] li').length === 2);
    assert.deepEqual(await projectRows(dialog), ['Untitled', 'Untitled']);
    const open = dialog.locator('li[aria-current="true"]');
    assert.match(await open.innerText(), /Open now/);
    // Rename the open project.
    await open.getByRole('button', { name: 'Rename project' }).click();
    const rename = page.getByRole('dialog', { name: 'Rename project' });
    await rename.getByRole('textbox', { name: 'Name' }).fill('Skirt');
    await rename.getByRole('button', { name: 'Rename project' }).click();
    await rename.waitFor({ state: 'detached' });
    await page.waitForFunction(() => [...document.querySelectorAll('[role="dialog"] li .name')].map((n) => n.textContent).join() === 'Skirt,Untitled');
    assert.equal(await page.locator('.project-name').innerText(), 'Skirt');
    await axe(page, 'Open project dialog');
    await shot(page, 'open-project-dialog');
    // Open the other project.
    await dialog.getByRole('button', { name: /^Untitled/ }).click();
    await dialog.waitFor({ state: 'detached' });
    await waitForStatus(page, '1 piece');
    assert.equal(await page.locator('.project-name').innerText(), 'Untitled');

    // A reload opens the project that was open last.
    await page.reload();
    await waitForStatus(page, '1 piece');
    assert.equal(await page.locator('.project-name').innerText(), 'Untitled');

    // Delete Skirt (Ctrl+O opens the dialog).
    await page.keyboard.press('ControlOrMeta+o');
    dialog = page.getByRole('dialog', { name: 'Open project' });
    await dialog.waitFor();
    await page.waitForFunction(() => document.querySelectorAll('[role="dialog"] li').length === 2);
    await dialog.locator('li', { hasText: 'Skirt' }).getByRole('button', { name: 'Delete project' }).click();
    const confirm = page.getByRole('alertdialog', { name: 'Delete the project' });
    assert.match(await confirm.innerText(), /Toile deletes "Skirt" from this device\. You cannot undo this\./);
    await shot(page, 'delete-project');
    await confirm.getByRole('button', { name: 'Delete project' }).click();
    await page.waitForFunction(() => document.querySelectorAll('[role="dialog"] li').length === 1);
    assert.deepEqual(await projectRows(dialog), ['Untitled']);
    await page.keyboard.press('Escape');
    await dialog.waitFor({ state: 'detached' });
    await page.reload();
    await waitForStatus(page, '1 piece');
    dialog = await openProjectDialog(page);
    await page.waitForFunction(() => document.querySelectorAll('[role="dialog"] li').length === 1);
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Export project downloads a .toile file; Open file opens it again as a new project', async () => {
    const { context, page, problems } = await openDrawing();
    await drawPiece(page, QUAD);
    await waitForStatus(page, '1 piece');
    const name = page.getByRole('textbox', { name: 'Name' });
    await name.fill('Front');
    await name.press('Enter');
    const download = page.waitForEvent('download');
    await page.getByRole('button', { name: 'File' }).click();
    await page.getByRole('menuitem', { name: /Export project/ }).click();
    const file = await download;
    assert.equal(file.suggestedFilename(), 'Untitled.toile');
    const content = await readFile(await file.path());
    const json = JSON.parse(content.toString('utf8'));
    assert.equal(json.format, 'toile');
    // The engine's file version (crates/engine/src/document.rs), so a new version needs no change here.
    const engineSource = await readFile(new URL('../../crates/engine/src/document.rs', import.meta.url), 'utf8');
    assert.equal(json.version, Number(/pub const FILE_VERSION: u32 = (\d+);/.exec(engineSource)[1]));
    assert.deepEqual(json.project.pieces.map((p) => p.name), ['Front']);

    await page.keyboard.press('ControlOrMeta+n');
    await waitForStatus(page, '0 pieces');
    await openFile(page, { name: 'Untitled.toile', mimeType: 'application/octet-stream', buffer: content });
    await waitForStatus(page, '1 piece');
    assert.deepEqual((await pieceRows(page)).names, ['Front']);
    await waitForSaved(page);
    const dialog = await openProjectDialog(page);
    await page.waitForFunction(() => document.querySelectorAll('[role="dialog"] li').length === 3);
    assert.deepEqual(problems, []);
    await dialog.getByRole('button', { name: 'Close' }).click();
    await context.close();
  });

  await check('Open file: a bad file or a file from a newer version shows an error that stays; the project stays', async () => {
    const { context, page, problems } = await openDrawing();
    await drawPiece(page, QUAD);
    await waitForStatus(page, '1 piece');
    await openFile(page, { name: 'notes.toile', mimeType: 'text/plain', buffer: Buffer.from('hello') });
    const messages = page.getByRole('region', { name: 'Messages' });
    await messages.getByText('notes.toile: The file is not a Toile project.').waitFor();
    const newer = JSON.stringify({ format: 'toile', version: 99, nextId: 1, project: { name: 'Future', pieces: [] } });
    await openFile(page, { name: 'future.toile', mimeType: 'application/octet-stream', buffer: Buffer.from(newer) });
    await messages.getByText('future.toile: The file is from a newer version of Toile. Update Toile, then open the file again.').waitFor();
    assert.equal(await messages.getByText('notes.toile: The file is not a Toile project.').count(), 1, 'the first message stays');
    await shot(page, 'open-file-errors');
    assert.match(await statusBar(page), /1 piece/);
    assert.deepEqual((await pieceRows(page)).names, ['Piece 1']);
    assert.equal(await saveState(page), 'saved');
    // The details are for developers, in the console.
    assert.ok(problems.length === 2 && problems.every((p) => /console warning: (notes|future)\.toile: /.test(p)), problems.join('\n'));
    await context.close();
  });

  await check('narrow window (Split View) 320x700: the Open project dialog fits the window', async () => {
    const { context, page, problems } = await openApp({ viewport: { width: 320, height: 700 }, hasTouch: true, deviceScaleFactor: 2 });
    await page.getByRole('button', { name: 'File' }).tap();
    await page.getByRole('menuitem', { name: /New project/ }).tap();
    await waitForStatus(page, '0 pieces');
    await waitForSaved(page);
    await assertFitsWindow(page);
    await page.getByRole('button', { name: 'File' }).tap();
    await page.getByRole('menuitem', { name: /Open project/ }).tap();
    const box = await page.getByRole('dialog', { name: 'Open project' }).boundingBox();
    assert.ok(box.x >= 0 && box.x + box.width <= 320 && box.y >= 0 && box.y + box.height <= 700, JSON.stringify(box));
    await assertFitsWindow(page);
    await shot(page, 'narrow-open-project');
    assert.deepEqual(problems, []);
    await context.close();
  });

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

  // ---- Edit points and curves (ticket 05): browser-test-edit.mjs ----
  await editChecks({ check, openDrawing, drawPiece, waitForStatus, canvasInfo, pageXY, grab, canvasColors, assertColorNear, near, pieceValues, shot, axe });
  await sewChecks({ check, openDrawing, drawPiece, waitForStatus, canvasInfo, pageXY, grab, canvasColors, near, shot, axe, waitForSave, waitForSaved });
  await (await import('./browser-test-finger.mjs')).fingerChecks({ check, openDrawing, waitForStatus, canvasInfo, pageXY, grab, canvasColors, assertColorNear, near, pieceValues, shot, axe });
  await (await import('./browser-test-draft.mjs')).draftChecks({
    check,
    openCanvas,
    waitForStatus,
    canvasInfo,
    pageXY,
    pieceValues,
    shot,
    axe,
    afterFrames,
    setTheme,
    TOUCH_CONTEXT,
    tapWith,
    historyLabels,
  }); // ticket 43
  await marksChecks({ check, openDrawing, drawPiece, waitForStatus, canvasInfo, pageXY, grab, near, shot, axe, waitForSaved }); // ticket 08: browser-test-marks.mjs
  await (await import('./browser-test-darts.mjs')).dartChecks({ check, openDrawing, drawPiece, waitForStatus, canvasInfo, pageXY, grab, canvasColors, near, shot, axe, waitForSaved, setField, undoLabel, afterFrames, sendPointer, tapWith, pressAndMove }); // ticket 47
  await (await import('./browser-test-reshape.mjs')).reshapeChecks({ check, openPlain, url, waitForSaved, openDrawing, drawPiece, waitForStatus, canvasInfo, pageXY, shot, axe, setField, undoLabel, afterFrames, pieceRows }); // v2 ticket 28
  await (await import('./browser-test-patterns.mjs')).patternChangeChecks({ check, openPlain, url, waitForSaved, waitForStatus, canvasInfo, pageXY, shot, axe, setField, undoLabel, afterFrames }); // v2 ticket 29
  await (await import('./browser-test-trace.mjs')).traceChecks({ check, openPlain, url, waitForSaved, canvasInfo, pageXY, shot, axe, setField, undoLabel, afterFrames }); // v2 ticket 30
  await (await import('./browser-test-grading.mjs')).gradingChecks({ check, openPlain, url, openDrawing, drawPiece, waitForStatus, canvasInfo, pageXY, shot, axe, setField, undoLabel, afterFrames }); // v2 ticket 33
  await (await import('./browser-test-lining.mjs')).liningChecks({ check, openPlain, url, axe, shot }); // v2 ticket 27
  await (await import('./browser-test-pockets.mjs')).pocketChecks({ check, openPlain, url, openDrawing, drawPiece, waitForStatus, canvasInfo, pageXY, shot, axe, setField, undoLabel, afterFrames }); // v2 ticket 26
  await (await import('./browser-test-turned.mjs')).turnedChecks({ check, openPlain, url, shot, axe, setField, undoLabel, afterFrames }); // v2 ticket 25
  await meshChecks({ check, openDrawing, drawPiece, waitForStatus, canvasInfo, pageXY, grab, near, shot, axe, afterFrames }); // ticket 11: browser-test-mesh.mjs
  await (await import('./browser-test-arrange.mjs')).arrangeChecks({ check, openDrawing, drawPiece, waitForStatus, afterFrames, decodePng, shot, axe, waitForSaved, setField, undoLabel }); // ticket 14
  await (await import('./browser-test-sim.mjs')).simulationChecks({ check, openDrawing, drawPiece, waitForStatus, afterFrames, decodePng, shot, axe }); // ticket 13
  await (await import('./browser-test-collide.mjs')).collideChecks({ check, openDrawing, waitForStatus, shot, axe, undoLabel, waitForCanvasData }); // ticket 46
  await (await import('./browser-test-folds.mjs')).foldAngleChecks({ check, openDrawing, openPlain, tapWith, waitForStatus, afterFrames, canvasInfo, pageXY, shot, axe, undoLabel, waitForCanvasData }); // v2 ticket 23
  await (await import('./browser-test-mannequin.mjs')).mannequinChecks({ check, openDrawing, drawPiece, waitForStatus, afterFrames, shot, axe, waitForSaved, setField, undoLabel, waitForCanvasData }); // ticket 44
  await (await import('./browser-test-drag.mjs')).dragChecks({ check, openDrawing, drawPiece, waitForStatus, afterFrames, decodePng, shot }); // ticket 17
  await (await import('./browser-test-remesh.mjs')).remeshChecks({ check, openDrawing, waitForStatus, canvasInfo, pageXY, afterFrames, shot }); // ticket 19
  await (await import('./browser-test-fabric.mjs')).fabricChecks({ check, openPlain, openDrawing, drawPiece, waitForStatus, afterFrames, decodePng, shot, axe, waitForSaved, warm, blue }); // ticket 18
  await (await import('./browser-test-measure.mjs')).measureChecks({ check, openDrawing, drawPiece, waitForStatus, afterFrames, decodePng, shot, axe, waitForSaved }); // ticket 26
  await (await import('./browser-test-myfabrics.mjs')).myFabricsChecks({ check, openDrawing, drawPiece, waitForStatus, shot, axe, waitForSaved }); // ticket 35
  await (await import('./browser-test-fold.mjs')).foldChecks({ check, openDrawing, drawPiece, waitForStatus, canvasInfo, pageXY, grab, near, shot, axe, waitForSaved }); // ticket 09
  await (await import('./browser-test-allowance.mjs')).allowanceChecks({ check, openDrawing, drawPiece, waitForStatus, canvasInfo, pageXY, grab, shot, axe, waitForSaved }); // ticket 07
  await (await import('./browser-test-export.mjs')).exportChecks({ check, openDrawing, drawPiece, waitForStatus, shot }); // ticket 20
  await (await import('./browser-test-pattern.mjs')).patternChecks({ check, openApp, url, waitForStatus, browser, shot }); // v2 ticket 09
  await (await import('./browser-test-dxf.mjs')).dxfChecks({ check, openApp, url, waitForStatus, browser, axe, shot }); // v2 ticket 31
  await (await import('./browser-test-look.mjs')).lookChecks({ check, openApp, openPlain, waitForStatus, waitForCanvasData, afterFrames, decodePng, shot, axe, waitForSaved, setField, undoLabel, canvasInfo, pageXY }); // v2 ticket 11
  await (await import('./browser-test-trims.mjs')).trimChecks({ check, openApp, openPlain, waitForStatus, waitForCanvasData, afterFrames, decodePng, shot, axe, waitForSaved, canvasInfo, pageXY, browser, url }); // v2 ticket 17
  await (await import('./browser-test-fit.mjs')).fitMapChecks({ check, openDrawing, waitForStatus, afterFrames, decodePng, shot, axe }); // ticket 33

  // ---- Vietnamese (ticket 39) ----
  await (await import('./browser-test-person.mjs')).personChecks({ browser, check, openApp, openPlain, waitForStatus, waitForCanvasData, shot, axe }); // v2 ticket 22
  await (await import('./browser-test-i18n.mjs')).i18nChecks({ check, openApp, waitForStatus, url, axe, shot, canvasInfo, pageXY, afterFrames });

  // ---- The UI/UX pass for iPad (ticket 62): header, inspector, split, touch targets ----
  await (await import('./browser-test-ipad.mjs')).ipadChecks({ check, openApp, waitForStatus, shot, axe });

  // ---- v2: the home screen and the design editor (ticket 03) ----
  await (await import('./browser-test-home.mjs')).homeChecks({ check, browser, url, axe, shot });
  // Advanced › How it is drafted (v2 ticket 14).
  await (await import('./browser-test-drafting.mjs')).draftingChecks({ check, browser, url, axe, shot });
  // v2 ticket 04: the cloth follows each change in the design editor.
  await (await import('./browser-test-follow.mjs')).followChecks({ check, openApp, openPlain, waitForStatus, waitForCanvasData, shot });
  // Export › mockup images and 360° video (v2 ticket 10).
  await (await import('./browser-test-mockup.mjs')).mockupChecks({ check, openApp, openPlain, waitForStatus, waitForCanvasData, shot, axe });
  await (await import('./browser-test-templates.mjs')).templateChecks({ check, browser, openPlain, url, axe, shot }); // v2 ticket 06
  await (await import('./browser-test-stretch.mjs')).stretchChecks({ check, browser, openPlain, url, axe, shot }); // v2 ticket 37
  await (await import('./browser-test-waistcoat.mjs')).waistcoatChecks({ check, openPlain, url, axe, shot }); // v2 ticket 35
  await (await import('./browser-test-jacket.mjs')).jacketChecks({ check, openPlain, url, axe, shot }); // v2 ticket 35
  await (await import('./browser-test-collection.mjs')).collectionChecks({ check, browser, url, axe, shot }); // v2 ticket 12
  await (await import('./browser-test-outfit.mjs')).outfitChecks({ check, browser, openPlain, url, axe, shot }); // v2 ticket 34
  await (await import('./browser-test-tech-pack.mjs')).techPackChecks({ check, browser, url, axe, shot }); // v2 ticket 13
  // Advanced › Edit pattern and the question to leave the template (v2 ticket 15).
  await (await import('./browser-test-advanced.mjs')).advancedChecks({ check, browser, url, axe, shot, canvasInfo, pageXY, afterFrames });

  // ---- Install as an app: manifest, service worker, offline, updates, persistent storage (ticket 21) ----
  await pwaChecks({ check, browser, dist, types: TYPES, openApp, waitForStatus, drawPiece, axe, shot });

  // Without WebGPU (ticket 40): WebGL2 draws both panes; without WebGL2 too, the panes show a message.
  await (await import('./browser-test-webgl2.mjs')).webgl2Checks({
    check,
    openPlain,
    openWebGpu: (options) => browser.newContext(options),
    url,
    waitForStatus,
    waitForCanvasData,
    statusBar,
    afterFrames,
    grab,
    setTheme,
    pageXY,
    shot,
    axe,
    canvasColors,
    assertColorNear,
    near,
    drawPiece,
    REFERENCE,
  });
  // Without WebGPU (ticket 41): the cloth simulates on the CPU in a worker.
  await (await import('./browser-test-cpu.mjs')).cpuClothChecks({
    check,
    openPlain,
    waitForStatus,
    waitForCanvasData,
    afterFrames,
    shot,
    axe,
    canvasInfo,
    pageXY,
    setField,
    CANVAS_3D,
    mm,
    simulationInfo,
    seamGaps,
    picture3d,
    onCloth,
    blue,
  });
} finally {
  await plainBrowser?.close();
  await browser.close();
  server.close();
}

const failed = results.filter((ok) => !ok).length;
console.log(`\nbrowser test: ${results.length - failed} passed, ${failed} failed${shard.of > 1 ? ` (part ${shard.part + 1} of ${shard.of}: ${results.length} of ${checksSeen} checks)` : ''}`);
process.exitCode = failed ? 1 : 0;
