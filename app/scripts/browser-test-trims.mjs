// Browser checks of v2 ticket 17 (buttons, zippers, topstitch), run by browser-test.mjs with its
// helpers. The project is a T-shirt made with commands (node-engine.mjs): 12 red buttons down the
// center front and a green zipper down one side seam, so their pixels can be found.
// - Buttons and zippers show on the placed pieces and, after Simulate, on the cloth at rest, on
//   WebGPU and on WebGL2: 12 separate buttons in one column, which move with the cloth, and from
//   the side they touch it (no background between a button and the cloth behind it).
// - The frame time with 12 buttons, a zipper and topstitched hems, against the same garment without.
import assert from 'node:assert/strict';
import { openProjectFile, projectFile } from './node-engine.mjs';

const CANVAS_3D = 'canvas[aria-label="3D view canvas"]';
export const BUTTON_RED = '#e01010';
export const ZIP_GREEN = '#10c020';

/**
 * A T-shirt, size M. With `trims`: 12 red buttons on the center front, a green zipper down one side
 * seam, an invisible one down the other, and the topstitched hems.
 */
export function trimsFile(trims = true) {
  return projectFile((dispatch) => {
    let snapshot = dispatch({
      type: 'addDesign',
      template: 't-shirt',
      size: { type: 'chart', chart: 'vn-women', size: 'M' },
      names: { design: 'T-shirt', fabric: 'Cotton jersey', pieces: {} },
    });
    if (!trims) return;
    const design = snapshot.project.designs[0].id;
    dispatch({ type: 'setDesignTrim', design, key: 'frontButtons', on: true });
    snapshot = dispatch({ type: 'setDesignTrim', design, key: 'hemStitch', on: true });
    const row = snapshot.project.trims.find((t) => t.spec.kind === 'buttons');
    dispatch({ type: 'setTrim', trim: row.id, spec: { ...row.spec, size: 16, row: { count: 12 } }, color: BUTTON_RED });
    // The side seams: from the underarm (armhole end) of the front to its hem.
    const [back, front] = snapshot.project.pieces.map((p) => p.id);
    const sides = snapshot.project.seams
      .filter((s) => [s.a.piece, s.b.piece].includes(front) && [s.a.piece, s.b.piece].includes(back))
      .map((s) => (s.a.piece === front ? s.a : s.b));
    // The second seam between the front and the back is the side seam (the first: the shoulder).
    const side = sides.at(-1);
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
  const { check, openApp, openPlain, waitForStatus, waitForCanvasData, afterFrames, decodePng, shot } = h;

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
    await view(page, 'Front view');
    await closer(page, 1.0);
    await shot(page, `trims-close-${api}`);
    const close = await canvasPicture(page);
    assert.ok(blobs(close, near(ZIP_GREEN), 20).length > 0 || blobs(side, near(ZIP_GREEN), 4).length > 0, `${api}: the green zipper shows`);
    assert.ok(blobs(side, near(ZIP_GREEN), 4).length > 0, `${api}: the zipper on the side seam`);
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

  await check('v2 ticket 17: the frame time with 12 buttons, a zipper and topstitch', async () => {
    const times = {};
    for (const api of ['webgpu', 'webgl2']) {
      for (const trims of [false, true]) {
        const { context, page } = await (api === 'webgpu'
          ? openApp({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: 1 })
          : openPlain(null, { viewport: { width: 1280, height: 900 }, deviceScaleFactor: 1 }));
        await open(page, await trimsFile(trims));
        await closer(page, 3.2);
        // Each frame: draw, then read the canvas, which waits for the GPU. The median of 40.
        times[`${api} ${trims ? 'with' : 'without'}`] = await page.evaluate(async (sel) => {
          const canvas = document.querySelector(sel);
          const all = [];
          for (let i = 0; i < 45; i++) {
            const start = performance.now();
            window.__toileLook.draw();
            (await createImageBitmap(canvas, 0, 0, 1, 1)).close();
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
