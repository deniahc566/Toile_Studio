// Browser checks of ticket 11 (mesh a piece), run by browser-test.mjs with its helpers.
//
// The piece is a 160 × 120 mm rectangle around the origin (the middle of the canvas at 50 %); its
// edges are on grid lines. The checks
// count the pixels of the canvas-mesh color inside the piece (the mesh lines are opaque and
// 1 CSS px wide, so their middle has exactly that color).
import assert from 'node:assert/strict';
import { setTheme } from './browser-test-window.mjs';

const RECT = [[-80, -60], [80, -60], [80, 60], [-80, 60]];

/** The tasks of the page's main thread in a trace ('toplevel'): how many, and the longest one's CPU time and time on the clock, ms. */
function mainThreadTasks(events) {
  const mains = new Set(events.filter((e) => e.name === 'thread_name' && e.args.name === 'CrRendererMain').map((e) => `${e.pid}:${e.tid}`));
  const tasks = events.filter((e) => e.ph === 'X' && e.tdur !== undefined && mains.has(`${e.pid}:${e.tid}`));
  const most = (key) => tasks.reduce((max, e) => Math.max(max, e[key]), 0) / 1000;
  return { cpu: most('tdur'), wall: most('dur'), count: tasks.length };
}

export async function meshChecks(h) {
  const { check, openDrawing, drawPiece, waitForStatus, canvasInfo, pageXY, grab, near, shot, axe, afterFrames } = h;

  /** A new project with RECT, the Select tool, the piece selected. */
  async function openRect() {
    const opened = await openDrawing();
    const { page } = opened;
    await drawPiece(page, RECT);
    await waitForStatus(page, '1 piece');
    await page.keyboard.press('v');
    return { ...opened, info: await canvasInfo(page) };
  }

  /** The canvas-mesh color of the current theme, [r, g, b]. */
  async function meshColor(page) {
    const value = await page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue('--canvas-mesh').trim());
    assert.match(value, /^#[0-9a-f]{6}$/i, `--canvas-mesh is not a hex color: ${value}`);
    return [1, 3, 5].map((i) => parseInt(value.slice(i, i + 2), 16));
  }

  /** The share of device pixels with the mesh color in a rectangle (mm, [x0, y0, x1, y1]). */
  async function meshShare(page, info, [x0, y0, x1, y1]) {
    const color = await meshColor(page);
    const image = await grab(page, info.ratio);
    const [left, top] = pageXY(info, [x0, y0]).map((v) => Math.ceil(v * info.ratio));
    const [right, bottom] = pageXY(info, [x1, y1]).map((v) => Math.floor(v * info.ratio));
    let hits = 0;
    let all = 0;
    for (let y = top; y < bottom; y++) {
      for (let x = left; x < right; x++) {
        all += 1;
        if (near(image.at(x, y), color, 6)) hits += 1;
      }
    }
    return hits / all;
  }

  /**
   * Waits until the status bar shows the mesh counts and nothing is meshing (and the counts are not
   * `unlike`, or are `like`), then reads them. It waits 250 ms first: the status changes at the
   * next meshing round (at most 100 ms after an edit), so an older status does not count.
   */
  async function meshCounts(page, { unlike = null, like = null } = {}) {
    await page.waitForTimeout(250);
    await page.waitForFunction(
      ([unlike, like]) => {
        // "Mesh not ready · 1 509 vertices · 3 000 triangles" (ticket 62: a narrow space in a count).
        const text = document.querySelector('[data-testid="mesh-status"]')?.textContent?.replace(/\s+/g, ' ') ?? '';
        const match = /(\d[\d ]*) vertices · (\d[\d ]*) triangles/.exec(text);
        const counts = match && `${match[1].replaceAll(' ', '')} vertices ${match[2].replaceAll(' ', '')} triangles`;
        return match && !text.includes('not ready') && counts !== unlike && (like === null || counts === like);
      },
      [unlike, like],
      { timeout: 20_000 },
    );
    const text = (await page.getByTestId('mesh-status').innerText()).replace(/\s+/g, ' ').trim();
    const [, vertices, triangles] = /(\d[\d ]*) vertices · (\d[\d ]*) triangles/.exec(text).map((n) => Number(n.replaceAll(' ', '')));
    return { vertices, triangles, text: `${vertices} vertices ${triangles} triangles` };
  }

  const value = (page, name) => page.getByRole('spinbutton', { name, exact: true }).inputValue();
  const INSIDE = [-76, -56, 76, 56];
  const OUTSIDE = [-120, -56, -84, 56];

  await check('Show mesh (M): the canvas draws the mesh inside the piece; the status bar counts vertices and triangles', async () => {
    const { context, page, problems, info, wasmResponses } = await openRect();
    assert.equal(await page.getByTestId('mesh-status').count(), 0, 'no mesh counts while the mesh is hidden');
    // Relative shares (ticket 62): the mesh color is near the anti-aliased edges of the other lines
    // (the grainline), so what counts is the share that Show mesh adds to the same picture.
    const without = { inside: await meshShare(page, info, INSIDE), outside: await meshShare(page, info, OUTSIDE) };
    console.log(`      mesh-colored pixels before Show mesh: ${(without.inside * 100).toFixed(2)} % inside, ${(without.outside * 100).toFixed(2)} % outside`);
    assert.ok(without.inside < 0.01, `hardly any mesh-colored pixel before Show mesh: ${(without.inside * 100).toFixed(2)} %`);

    await page.keyboard.press('m');
    const counts = await meshCounts(page);
    // A 160 × 120 mm piece at 20 mm: about 70 vertices (28 on the outline).
    assert.ok(counts.vertices > 50 && counts.vertices < 110, counts.text);
    assert.ok(counts.triangles > counts.vertices, counts.text);
    const inside = (await meshShare(page, info, INSIDE)) - without.inside;
    assert.ok(inside > 0.03, `mesh lines inside the piece: ${(inside * 100).toFixed(1)} % of the pixels`);
    assert.ok((await meshShare(page, info, OUTSIDE)) - without.outside < 0.002, 'no mesh lines outside the piece');
    assert.equal(await page.getByRole('button', { name: 'Show mesh' }).getAttribute('aria-pressed'), 'true');
    assert.equal((await page.getByTestId('mesh-vertices').innerText()).replace(/\s/g, ''), String(counts.vertices));
    await shot(page, 'mesh-shown');
    await axe(page, 'Show mesh on, the Mesh section of the inspector');

    // The dark theme (Nocturne) has its own mesh color.
    await setTheme(page, 'Dark');
    assert.ok((await meshShare(page, info, INSIDE)) > 0.03, 'mesh lines in the dark theme');
    await shot(page, 'mesh-dark');
    await setTheme(page, 'Light');

    // View > Show mesh is a checked item; it hides the mesh.
    await page.getByRole('button', { name: 'View' }).click();
    const item = page.getByRole('menuitemcheckbox', { name: /Show mesh/ });
    assert.equal(await item.getAttribute('aria-checked'), 'true');
    await item.click();
    await page.getByTestId('mesh-status').waitFor({ state: 'detached' });
    assert.ok((await meshShare(page, info, INSIDE)) - without.inside < 0.002, 'the mesh is hidden again');
    // The pane button shows it again, from the cache: no new meshing.
    await page.getByRole('button', { name: 'Show mesh' }).click();
    assert.equal((await meshCounts(page)).text, counts.text);
    assert.equal(wasmResponses.length, 1, 'the mesh worker did not download the .wasm again');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Mesh edge length (inspector): a shorter length gives more vertices, in one undo step; the file keeps it', async () => {
    const { context, page, problems, info } = await openRect();
    await page.keyboard.press('m');
    const coarse = await meshCounts(page);
    const coarseShare = await meshShare(page, info, INSIDE);
    assert.equal(await value(page, 'Mesh edge length'), '20.0');

    await page.getByRole('spinbutton', { name: 'Mesh edge length', exact: true }).fill('10');
    await page.keyboard.press('Enter');
    const fine = await meshCounts(page, { unlike: coarse.text });
    assert.ok(fine.vertices > 3 * coarse.vertices, `${coarse.text} -> ${fine.text}`);
    assert.equal((await page.getByTestId('mesh-vertices').innerText()).replace(/\s/g, ''), String(fine.vertices));
    assert.ok((await meshShare(page, info, INSIDE)) > 1.5 * coarseShare, 'more mesh lines');
    await shot(page, 'mesh-10mm');

    // Out of range: the field keeps 5 to 100 mm.
    await page.getByRole('spinbutton', { name: 'Mesh edge length', exact: true }).fill('1');
    await page.keyboard.press('Enter');
    assert.equal(await value(page, 'Mesh edge length'), '5.0');

    // One undo step each; undo gives the 20 mm mesh back.
    await page.getByRole('button', { name: 'Edit' }).click();
    assert.match(await page.getByRole('menuitem', { name: /^Undo/ }).innerText(), /Undo change mesh edge length/);
    await page.keyboard.press('Escape');
    await page.keyboard.press('ControlOrMeta+z');
    await page.keyboard.press('ControlOrMeta+z');
    assert.equal(await value(page, 'Mesh edge length'), '20.0');
    await meshCounts(page, { like: coarse.text });
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Show mesh: a piece with an internal line meshes again, with the line as mesh edges', async () => {
    const { context, page, problems, info } = await openRect();
    await page.keyboard.press('m');
    const before = await meshCounts(page);
    // Internal line (ticket 08) from (-50, 15) to (50, 15); Enter finishes it.
    await page.keyboard.press('i');
    await page.mouse.click(...pageXY(info, [-50, 15]));
    await page.mouse.click(...pageXY(info, [50, 15]));
    await page.keyboard.press('Enter');
    await page.getByTestId('line-count').getByText('1').waitFor();
    const after = await meshCounts(page, { unlike: before.text });
    assert.doesNotMatch(await page.getByTestId('mesh-status').innerText(), /not meshed/);
    assert.ok((await meshShare(page, info, INSIDE)) > 0.03, 'mesh lines inside the piece');
    console.log(`      without the line: ${before.text}; with it: ${after.text}`);
    await shot(page, 'mesh-internal-line');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Show mesh: a drag of a point remeshes the piece; the mesh follows the new outline after the drag', async () => {
    const { context, page, problems, info } = await openRect();
    await page.keyboard.press('m');
    const before = await meshCounts(page);
    // C (80, 60) to (120, 100): the triangle between the old and the new outline is inside now.
    const NEW_AREA = [84, 30, 100, 62];
    assert.ok((await meshShare(page, info, NEW_AREA)) < 0.002, 'no mesh there before');
    const at = (point) => pageXY(info, point);
    await page.mouse.move(...at([80, 60]));
    await page.mouse.down();
    await page.mouse.move(...at([120, 100]), { steps: 12 });
    await page.mouse.up();
    const after = await meshCounts(page, { unlike: before.text });
    assert.ok(after.vertices > before.vertices, `${before.text} -> ${after.text}`);
    assert.ok((await meshShare(page, info, NEW_AREA)) > 0.01, 'the mesh covers the new part of the piece');
    await shot(page, 'mesh-dragged');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Show mesh: the page stays responsive while the worker meshes a large piece', async () => {
    const { context, page, problems } = await openDrawing();
    // A piece as large as the canvas shows at 1/4 of the zoom, then a 5 mm mesh: many thousand vertices.
    for (let i = 0; i < 4; i++) await page.keyboard.press('-');
    const view = await canvasInfo(page);
    // Corners on the 100 mm grid, at least 20 px inside the canvas (ticket 62: the draft buttons are
    // in the pane header, so the top of the canvas draws too).
    const mm = (px, round) => round(px / view.scale / 100) * 100;
    const [x0, y0] = [mm(20 - view.originX, Math.ceil), mm(20 - view.originY, Math.ceil)];
    const [x1, y1] = [mm(view.width - 20 - view.originX, Math.floor), mm(view.height - 20 - view.originY, Math.floor)];
    await drawPiece(page, [[x0, y0], [x1, y0], [x1, y1], [x0, y1]]);
    await waitForStatus(page, '1 piece');
    await page.keyboard.press('v');
    await page.keyboard.press('m');
    const coarse = await meshCounts(page);

    // A timer on the main thread every 10 ms (its longest gap), and the CPU time of each task of the
    // main thread, while the worker meshes. Not the time on the clock (the long tasks): that counts
    // the wait for the GPU too, which is a program on the CPU here. On a slow machine a scroll or a
    // change of the page waited 300 to 750 ms for its last frame (WaitForCommitCompletion) while
    // the page itself worked for 3 ms.
    const field = page.getByRole('spinbutton', { name: 'Mesh edge length', exact: true });
    await field.fill('5');
    await page.evaluate(() => {
      window.__gaps = { last: performance.now(), max: 0, ticks: 0 };
      window.__timer = setInterval(() => {
        const now = performance.now();
        window.__gaps.max = Math.max(window.__gaps.max, now - window.__gaps.last);
        window.__gaps.last = now;
        window.__gaps.ticks += 1;
      }, 10);
    });
    const browser = context.browser();
    await browser.startTracing(page, { categories: ['toplevel'] });
    const start = Date.now();
    await field.press('Enter');
    const fine = await meshCounts(page, { unlike: coarse.text });
    const took = Date.now() - start;
    await afterFrames(page); // the frame that draws the mesh
    const { max: gap, ticks } = await page.evaluate(() => {
      clearInterval(window.__timer);
      return window.__gaps;
    });
    const { cpu, wall, count } = mainThreadTasks(JSON.parse((await browser.stopTracing()).toString()).traceEvents);
    console.log(
      `      ${(x1 - x0) / 1000} m × ${(y1 - y0) / 1000} m at 5 mm: ${fine.text} in ${took} ms; ` +
        `timer: ${ticks} ticks, longest gap ${gap.toFixed(0)} ms; ${count} tasks, the longest works ${cpu.toFixed(0)} ms (${wall.toFixed(0)} ms with waits)`,
    );
    assert.ok(count > 20, `the trace has the main thread's tasks (${count})`);
    assert.ok(fine.vertices > 10_000, fine.text);
    // The page takes the mesh (2 MB) and draws 150 000 lines on the main thread (about 30 ms);
    // the meshing itself (120 ms or more in wasm) is in the worker.
    assert.ok(cpu < 100, `a task worked on the main thread for ${cpu.toFixed(0)} ms`);
    assert.ok(gap < took, `the timer did not run while the worker meshed (${gap.toFixed(0)} ms gap)`);
    await shot(page, 'mesh-large');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Show mesh: a piece whose outline crosses itself shows why it has no mesh', async () => {
    const { context, page, problems, info } = await openRect();
    await page.keyboard.press('m');
    await meshCounts(page);
    // Points C and D change sides: the outline crosses itself.
    for (const [point, x] of [[[80, 60], '-100'], [[-80, 60], '100']]) {
      await page.mouse.click(...pageXY(info, point));
      await page.getByRole('spinbutton', { name: 'X', exact: true }).fill(x);
      await page.keyboard.press('Enter');
    }
    await page.getByText('The outline crosses itself. Move the points so that the outline does not cross.').waitFor();
    await page.waitForFunction(() => /1 not meshed/.test(document.querySelector('[data-testid="mesh-status"]')?.textContent ?? ''));
    assert.ok((await meshShare(page, info, [-60, -56, 60, 0])) < 0.002, 'the overlay skips the piece');
    await shot(page, 'mesh-crossing');
    assert.deepEqual(problems, []);
    await context.close();
  });
}
