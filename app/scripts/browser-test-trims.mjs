// Browser checks of v2 ticket 17 (buttons, zippers, topstitch), run by browser-test.mjs with its
// helpers. The project is a T-shirt made with commands (node-engine.mjs): 12 red buttons down the
// center front and a green zipper down one side seam, so their pixels can be found.
// - Buttons and zippers show on the placed pieces and, after Simulate, on the cloth at rest, on
//   WebGPU and on WebGL2: 12 separate buttons in one column, which move with the cloth, and from
//   the side they touch it (no background between a button and the cloth behind it). A zipper
//   shows down the side seam in a three-quarter view.
// - The frame time without trims, with 12 buttons, with topstitched hems, and with all of them and
//   two zippers.
// - The design editor: the toolbar's Trims panel puts on the front buttons and the topstitched
//   hems of the T-shirt and changes them (mouse, English; touch, Vietnamese: 44 px targets, no
//   clipped text, axe), and the 3D model export has their meshes.
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { clipped } from './browser-test-i18n.mjs';
import { openProjectFile, projectFile } from './node-engine.mjs';
import { targetProblems } from './browser-test-window.mjs';

const CANVAS_3D = 'canvas[aria-label="3D view canvas"]';
const STUDIO_3D = '.view[data-view="3d"] canvas';
export const BUTTON_RED = '#e01010';
export const ZIP_GREEN = '#10c020';
export const STITCH_BLUE = '#1020f0';

/**
 * A T-shirt, size M. With `trims`: 12 red buttons on the center front, a green zipper down each
 * side seam, and blue topstitched hems.
 */
export function trimsFile(trims = true, coarse = true) {
  return projectFile((dispatch) => {
    let snapshot = dispatch({
      type: 'addDesign',
      template: 't-shirt',
      size: { type: 'chart', chart: 'vn-women', size: 'M' },
      names: { design: 'T-shirt', fabric: 'Cotton jersey', pieces: {} },
    });
    // A coarse mesh: the drape to rest takes less than a third of the time on a software GPU.
    if (coarse) snapshot = dispatch({ type: 'setMeshEdgeLength', pieces: snapshot.project.pieces.map((p) => p.id), length: 30 });
    if (!trims) return;
    if (trims === 'stitch') {
      dispatch({ type: 'setDesignTrim', design: snapshot.project.designs[0].id, key: 'hemStitch', on: true });
      return;
    }
    const design = snapshot.project.designs[0].id;
    dispatch({ type: 'setDesignTrim', design, key: 'frontButtons', on: true });
    snapshot = dispatch({ type: 'setDesignTrim', design, key: 'hemStitch', on: true });
    const row = snapshot.project.trims.find((t) => t.spec.kind === 'buttons');
    snapshot = dispatch({ type: 'setTrim', trim: row.id, spec: { ...row.spec, size: 16, row: { count: 12 } }, color: BUTTON_RED });
    if (trims === 'buttons') {
      dispatch({ type: 'deleteTrims', trims: snapshot.project.trims.filter((t) => t.spec.kind !== 'buttons').map((t) => t.id) });
      return;
    }
    // The side seams: from the underarm (armhole end) of the front to its hem.
    const [back, front] = snapshot.project.pieces.map((p) => p.id);
    const sides = snapshot.project.seams
      .filter((s) => [s.a.piece, s.b.piece].includes(front) && [s.a.piece, s.b.piece].includes(back))
      .map((s) => (s.a.piece === front ? s.a : s.b));
    // The second seam between the front and the back is the side seam (the first: the shoulder).
    const side = sides.at(-1);
    const hems = snapshot.project.trims.find((t) => t.spec.kind === 'topstitch');
    dispatch({ type: 'setTrim', trim: hems.id, spec: hems.spec, color: STITCH_BLUE });
    const zip = (place, invisible, color) => dispatch({ type: 'addTrim', places: [place], spec: { kind: 'zip', length: 400, invisible }, color });
    zip({ piece: side.piece, from: side.from, to: side.to }, false, ZIP_GREEN);
    zip({ piece: side.piece, from: side.from, to: side.to, mirrored: true }, false, ZIP_GREEN);
  });
}

const chroma = (r, g, b) => {
  const sum = r + g + b || 1;
  return [r / sum, g / sum];
};
const near = (hex) => {
  const [r, g, b] = chroma(...[1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)));
  return (pixel) => {
    const [x, y] = chroma(pixel[0], pixel[1], pixel[2]);
    return Math.max(pixel[0], pixel[1], pixel[2]) > 40 && Math.hypot(x - r, y - g) < 0.1;
  };
};

/** The blue thread of the topstitch, also blended with the gray cloth (a thread thinner than a pixel). */
const thread = (pixel) => pixel[2] - pixel[0] > 45;

/** The connected groups of pixels of a picture that `match`, of at least `min` pixels. */
export function blobs(picture, match, min = 4) {
  const { width, height } = picture;
  const seen = new Uint8Array(width * height);
  const found = [];
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      if (seen[y * width + x] || !match(picture.at(x, y))) continue;
      const stack = [[x, y]];
      seen[y * width + x] = 1;
      const blob = { n: 0, x: 0, y: 0, pixels: [] };
      while (stack.length) {
        const [px, py] = stack.pop();
        blob.n += 1;
        blob.x += px;
        blob.y += py;
        blob.pixels.push([px, py]);
        for (const [dx, dy] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
          const [qx, qy] = [px + dx, py + dy];
          if (qx < 0 || qy < 0 || qx >= width || qy >= height || seen[qy * width + qx] || !match(picture.at(qx, qy))) continue;
          seen[qy * width + qx] = 1;
          stack.push([qx, qy]);
        }
      }
      blob.x /= blob.n;
      blob.y /= blob.n;
      if (blob.n >= min) found.push(blob);
    }
  }
  return found.sort((a, b) => a.y - b.y);
}

export async function trimChecks(h) {
  const { check, openApp, openPlain, waitForStatus, waitForCanvasData, afterFrames, decodePng, shot, axe, browser, url } = h;
  const validator = createRequire(import.meta.url)('gltf-validator');

  async function canvasPicture(page) {
    await page.mouse.move(0, 0);
    await afterFrames(page);
    await afterFrames(page);
    const box = await page.locator(CANVAS_3D).boundingBox();
    return decodePng(await page.screenshot({ clip: box }));
  }

  async function open(page, bytes) {
    await openProjectFile(page, bytes, 'trims.toile');
    await waitForStatus(page, '6 pieces');
    await waitForCanvasData(page, 'avatar', 'ready');
    await waitForCanvasData(page, 'placed', '6');
  }

  const trimCount = (page) => page.evaluate(() => window.__toileLook.trims());

  /** The wheel at the middle of the canvas until the camera is nearer than `distance` m. */
  async function closer(page, distance) {
    const box = await page.locator(CANVAS_3D).boundingBox();
    await page.mouse.move(box.x + box.width / 2, box.y + box.height * 0.42);
    for (let i = 0; i < 40; i++) {
      if (Number(await page.locator(CANVAS_3D).getAttribute('data-distance')) < distance) break;
      await page.mouse.wheel(0, -60);
      await afterFrames(page);
    }
  }

  /** Turns the camera around the body by a drag over `share` of the canvas's width. */
  async function orbit(page, share) {
    const box = await page.locator(CANVAS_3D).boundingBox();
    const [x, y] = [box.x + box.width * 0.5, box.y + box.height * 0.85];
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.mouse.move(x + box.width * share, y, { steps: 8 });
    await page.mouse.up();
    await afterFrames(page);
  }

  async function view(page, name) {
    await page.getByRole('button', { name: 'View', exact: true }).click();
    await page.getByRole('menuitem', { name: new RegExp(`^${name}`) }).click();
    await page.getByRole('menu').waitFor({ state: 'detached' });
    await afterFrames(page);
  }

  async function simulate(page) {
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.simulation === 'running', CANVAS_3D, { timeout: 60_000 });
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.simulation === 'rest', CANVAS_3D, { timeout: 420_000 });
  }

  /** Blobs of one button (its holes and thread split its color) as one: those less than `gap` px apart. */
  function merged(found, gap) {
    const groups = [];
    for (const b of found) {
      const g = groups.find((q) => Math.hypot(q.x - b.x, q.y - b.y) < gap);
      if (!g) groups.push({ ...b });
      else {
        g.x = (g.x * g.n + b.x * b.n) / (g.n + b.n);
        g.y = (g.y * g.n + b.y * b.n) / (g.n + b.n);
        g.n += b.n;
      }
    }
    return groups.sort((a, b) => a.y - b.y);
  }

  /** The 12 buttons of the front view: one column, top to bottom. */
  function buttonsOf(picture, label) {
    const found = merged(blobs(picture, near(BUTTON_RED), 6), 22);
    assert.equal(found.length, 12, `${label}: ${found.length} buttons`);
    const xs = found.map((b) => b.x);
    assert.ok(Math.max(...xs) - Math.min(...xs) < 25, `${label}: one column (${xs.map(Math.round)})`);
    return found;
  }

  async function run(api) {
    const { context, page, problems } = await (api === 'webgpu'
      ? openApp({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: 2 })
      : openPlain(null, { viewport: { width: 1280, height: 900 }, deviceScaleFactor: 2 }));
    await open(page, await trimsFile());
    // 12 buttons, and on each of the two zippers a tape on both sides of its seam and a slider.
    assert.ok((await trimCount(page)) > 12 + 2 * 2 * 10, `${await trimCount(page)} shapes`);
    await view(page, 'Front view');
    await closer(page, 3.2);
    await shot(page, `trims-placed-${api}`);
    const placed = buttonsOf(await canvasPicture(page), `${api} placed`);
    await simulate(page);
    const rest = buttonsOf(await canvasPicture(page), `${api} at rest`);
    await shot(page, `trims-rest-front-${api}`);
    // Topstitch shows from far (the whole garment) and near (the hem, below).
    const far = blobs(await canvasPicture(page), thread, 1).reduce((n, b) => n + b.n, 0);
    assert.ok(far > 100, `${api}: topstitch from far (${far} px)`);
    const moved = Math.max(...rest.map((b, i) => Math.hypot(b.x - placed[i].x, b.y - placed[i].y)));
    console.log(`      ${api}: ${await trimCount(page)} shapes; the buttons moved up to ${moved.toFixed(0)} px with the cloth`);
    assert.ok(moved > 3, 'the buttons move with the cloth');

    // From the side: each button is on the cloth, no background between them.
    await view(page, 'Left view');
    const side = await canvasPicture(page);
    await shot(page, `trims-rest-side-${api}`);
    // The zipper on the side seam, seen from the front and the side (for the screenshot).
    await view(page, 'Front view');
    await orbit(page, -0.24);
    await closer(page, 1.6);
    await shot(page, `trims-zip-${api}`);
    // Here the zipper is in full view: from the left the arm and the hand hang in front of the
    // side seam, and only chance slivers of it show past them.
    const zip = await canvasPicture(page);
    await view(page, 'Front view');
    await closer(page, 1.0);
    await shot(page, `trims-close-${api}`);
    const close = await canvasPicture(page);
    // Near, the two rows of the hem are stitches: many short runs, not one line.
    const dashes = blobs(close, thread, 3);
    assert.ok(dashes.length > 20, `${api}: ${dashes.length} stitches near`);
    const green = blobs(zip, near(ZIP_GREEN), 20).flatMap((b) => b.pixels);
    assert.ok(green.length > 500, `${api}: the green zipper shows (${green.length} px)`);
    // It runs down the side seam, at the right of this view.
    const ys = green.map(([, y]) => y);
    const tall = (Math.max(...ys) - Math.min(...ys)) / zip.height;
    assert.ok(tall > 0.3, `${api}: the zipper on the side seam (${tall.toFixed(2)} of the view high)`);
    assert.ok(green.every(([x]) => x > zip.width / 2), `${api}: the zipper on the side seam`);
    const red = blobs(side, near(BUTTON_RED), 2);
    assert.ok(red.length > 0, `${api}: buttons at the silhouette`);
    // The background of the ground gradient and grid is light and neutral; the cloth of a new
    // T-shirt is not the background.
    const background = side.at(3, Math.round(side.height * 0.4));
    const isBackground = (p) => Math.max(...p.map((v, i) => Math.abs(v - background[i]))) < 6;
    let gaps = 0;
    for (const blob of red) {
      // Behind the button, toward the body (right in the left view or left in it): the cloth.
      const behind = [-6, 6].filter((dx) => isBackground(side.at(Math.round(blob.x + dx), Math.round(blob.y))));
      if (behind.length === 2) gaps += 1;
    }
    assert.equal(gaps, 0, `${api}: ${gaps} buttons in front of the background`);
    assert.deepEqual(problems, []);
    await context.close();
  }

  await check('v2 ticket 17: buttons and zippers on the placed pieces and on the cloth at rest (WebGPU)', () => run('webgpu'));
  await check('v2 ticket 17: buttons and zippers on the placed pieces and on the cloth at rest (WebGL2)', () => run('webgl2'));

  /** A new T-shirt in the design editor, its live cloth on the avatar. */
  async function designTShirt(options, touch) {
    const context = await browser.newContext(options);
    const page = await context.newPage();
    const problems = [];
    page.on('pageerror', (error) => problems.push(`page error: ${error.message}`));
    page.on('console', (message) => {
      if (message.type() === 'error' || message.type() === 'warning') problems.push(`console ${message.type()}: ${message.text()}`);
    });
    await page.goto(url);
    await page.waitForFunction(
      () => !document.querySelector('[data-testid="splash"]') && document.querySelector('[data-template="tshirt"]')?.disabled === false,
      null,
      { timeout: 30_000 },
    );
    const card = page.locator('[data-template="tshirt"]');
    if (touch) await card.tap();
    else await card.click();
    await page.getByTestId('studio').waitFor();
    await page.waitForFunction(
      (sel) => {
        const canvas = document.querySelector(sel);
        return ['running', 'rest'].includes(canvas?.dataset.simulation) && canvas.dataset.placed === '0' && window.__toileSimulation.info().pieces === 6;
      },
      STUDIO_3D,
      { timeout: 120_000 },
    );
    return { context, page, problems };
  }

  /** The names of the meshes of a .glb file. */
  const meshNames = (bytes) => JSON.parse(bytes.subarray(20, 20 + bytes.readUInt32LE(12)).toString('utf8')).meshes.map((m) => m.name);

  /** The front selected in the pattern: its Trims panel, with the keyboard only. */
  async function partTrims(page) {
    const views = page.getByRole('group', { name: 'Show' });
    await views.getByRole('radio', { name: 'Pattern' }).click();
    await page.getByRole('button', { name: 'Fit' }).click();
    const box = await page.locator('.view[data-view="pattern"] canvas').boundingBox();
    const title = () => page.evaluate(() => document.querySelector('.toolbar h2').textContent);
    // A click on each piece of the row in the middle of the pattern, until it is the front.
    for (let x = 0.05; x < 1 && !(await title()).includes('Front'); x += 0.05) {
      await page.mouse.click(box.x + box.width * x, box.y + box.height * 0.5);
      await afterFrames(page);
    }
    assert.match(await title(), /Front/);
    // The selection stays in the 3D view.
    await views.getByRole('radio', { name: '3D' }).click();
    const open = page.locator('.toolbar').getByRole('button', { name: 'Trims', exact: true });
    await open.focus();
    await page.keyboard.press('Enter');
    const panel = page.getByRole('dialog', { name: 'Trims' });
    await panel.waitFor();
    await panel.getByRole('spinbutton', { name: 'Buttons' }).focus();
    await page.keyboard.press('ArrowUp');
    await page.waitForFunction(() => window.__toileLook.trims() === 9);
    // A second press goes on from the new number.
    await page.keyboard.press('ArrowUp');
    await page.waitForFunction(() => window.__toileLook.trims() === 10, null, { timeout: 5000 });
    await axe(page, 'the trims of a selected piece');
    await shot(page, 'trims-part-en');
    // Remove trim on the buttons: the hems stay, so the panel does too.
    await panel.locator('[data-section]').first().getByRole('button', { name: 'Remove trim' }).focus();
    await page.keyboard.press('Enter');
    await page.waitForFunction(() => window.__toileLook.trims() === 0);
  }

  const EN = { trims: 'Trims', buttons: 'Front buttons', hems: 'Topstitched hems', count: 'Buttons', navy: /^Navy/, export: 'Export', model: /^Export 3D model \(\.glb\)/ };
  const VI = { trims: 'Phụ liệu', buttons: 'Hàng cúc trước', hems: 'Diễu gấu', count: 'Số cúc', navy: /#1f2a44/, export: 'Xuất', model: /^Xuất mô hình 3D \(\.glb\)/ };
  for (const [label, options, touch, text] of [
    ['mouse, English, 1180 px', { viewport: { width: 1180, height: 820 } }, false, EN],
    ['touch, Vietnamese, portrait', { viewport: { width: 1024, height: 1366 }, hasTouch: true, locale: 'vi-VN' }, true, VI],
  ]) {
    await check(`v2 ticket 17: the Trims panel of the design editor (${label}): front buttons, topstitched hems, their settings, the 3D model; no clipped text${touch ? ', touch targets' : ''}; axe`, async () => {
      const { context, page, problems } = await designTShirt(options, touch);
      const press = (locator) => (touch ? locator.tap() : locator.click());
      const toolbarHeight = () => page.evaluate(() => document.querySelector('.toolbar').getBoundingClientRect().height);
      await press(page.getByRole('button', { name: text.trims, exact: true }));
      const panel = page.getByRole('dialog', { name: text.trims });
      await panel.waitFor();
      assert.equal(await trimCount(page), 0);
      await press(panel.getByRole('switch', { name: text.buttons }));
      await page.waitForFunction(() => window.__toileLook.trims() === 5);
      await press(panel.getByRole('switch', { name: text.hems }));
      const buttons = panel.locator('[data-section="frontButtons"]');
      const count = buttons.getByRole('spinbutton', { name: text.count });
      await press(count);
      await count.fill('8');
      await count.press('Enter');
      await page.waitForFunction(() => window.__toileLook.trims() === 8);
      await press(buttons.getByRole('button', { name: text.navy }));
      assert.deepEqual(await clipped(page), []);
      // Every control is inside the panel's box.
      const outside = await panel.evaluate((box) => {
        const edge = box.getBoundingClientRect();
        return [...box.querySelectorAll('button, input, label')]
          .filter((c) => c.getBoundingClientRect().width > 0 && (c.getBoundingClientRect().left < edge.left || c.getBoundingClientRect().right > edge.right))
          .map((c) => c.getAttribute('aria-label') ?? c.textContent);
      });
      assert.deepEqual(outside, [], 'controls outside the panel');
      if (touch) assert.deepEqual(await targetProblems(page, '[role="dialog"]'), [], 'touch targets');
      await axe(page, label);
      await shot(page, `trims-panel-${touch ? 'vi-touch' : 'en'}`);
      // Escape in a field that is being edited ends the edit first.
      for (let k = 0; k < 3 && (await panel.count()) > 0; k++) {
        await page.keyboard.press('Escape');
        await afterFrames(page);
      }
      await panel.waitFor({ state: 'detached' });
      assert.ok((await toolbarHeight()) < (touch ? 190 : 100), `the toolbar is at most two rows: ${await toolbarHeight()} px`);
      await shot(page, `trims-design-${touch ? 'vi-touch' : 'en'}`);

      await press(page.getByRole('button', { name: text.export, exact: true }));
      const menu = page.getByRole('menu');
      await menu.waitFor();
      const [download] = await Promise.all([page.waitForEvent('download', { timeout: 60_000 }), press(menu.getByRole('menuitem', { name: text.model }).first())]);
      const model = await readFile(await download.path());
      const { issues } = await validator.validateBytes(model);
      assert.deepEqual([issues.numErrors, issues.numWarnings], [0, 0], JSON.stringify(issues.messages.slice(0, 5)));
      const names = meshNames(model);
      // The front's buttons, and the thread on the front, the back and both sleeves.
      assert.equal(names.filter((n) => / (buttons|topstitch)$/.test(n)).length, 5, names.join(', '));
      if (!touch) await partTrims(page);
      assert.deepEqual(problems, []);
      await context.close();
    });
  }

  await check('v2 ticket 17: the frame time with 12 buttons, zippers and topstitch', async () => {
    const times = {};
    for (const api of ['webgpu', 'webgl2']) {
      for (const trims of [false, 'buttons', 'stitch', true]) {
        const { context, page } = await (api === 'webgpu'
          ? openApp({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: 1 })
          : openPlain(null, { viewport: { width: 1280, height: 900 }, deviceScaleFactor: 1 }));
        // The default mesh of the T-shirt.
        await open(page, await trimsFile(trims, false));
        await closer(page, 3.2);
        // Each frame: draw, then read one pixel of the canvas, which waits for the GPU. The median
        // of 40.
        times[`${api} ${trims === true ? 'all' : trims || 'none'}`] = await page.evaluate(async (sel) => {
          const canvas = document.querySelector(sel);
          const probe = new OffscreenCanvas(1, 1).getContext('2d', { willReadFrequently: true });
          const all = [];
          for (let i = 0; i < 45; i++) {
            const start = performance.now();
            window.__toileLook.draw();
            probe.drawImage(canvas, 0, 0, 1, 1, 0, 0, 1, 1);
            probe.getImageData(0, 0, 1, 1);
            all.push(performance.now() - start);
            await new Promise(requestAnimationFrame);
          }
          return all.slice(5).sort((a, b) => a - b)[20];
        }, CANVAS_3D);
        await context.close();
      }
    }
    console.log(`      frame (draw and wait for the GPU, median, ms): ${Object.entries(times).map(([k, v]) => `${k} ${v.toFixed(1)}`).join(', ')}`);
  });
}
