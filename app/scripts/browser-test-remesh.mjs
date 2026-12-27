// Browser check of ticket 19 (edit the pattern while simulating), run by browser-test.mjs with its
// helpers. The sample bodice (File > Open sample) is sewn on the avatar; while it simulates, a point
// of the front is moved in the 2D view (Select tool, the inspector's X). The mesh worker meshes the
// front again, and the cloth goes on from where it was: window.__toileSimulation (the simulation's
// test hook) gives the cloth's vertices with their pattern positions before and after, how far the
// seams are open, the fastest vertex since the cloth was built, and where it is against the body.
import assert from 'node:assert/strict';
import { openSample } from './browser-test-window.mjs';

export async function remeshChecks(h) {
  const { check, openDrawing, waitForStatus, canvasInfo, pageXY, afterFrames, shot } = h;
  const CANVAS = 'canvas[aria-label="3D view canvas"]';
  const mm = (m) => `${(m * 1000).toFixed(2)} mm`;
  const hook = (page) => page.evaluate(() => window.__toileSimulation.info());
  const seams = (page) => page.evaluate(() => window.__toileSimulation.seams());
  const slots = (page) => page.evaluate(() => window.__toileSimulation.slots());
  const state = (page) => page.evaluate((sel) => document.querySelector(sel)?.dataset.simulation, CANVAS);

  /**
   * How far the cloth's vertices jumped at the re-mesh: for each vertex after it, the vertex of the
   * same piece at the same pattern position before it (within 0.01 mm), if there is one.
   */
  function jumps(before, after) {
    const key = (pattern, i) => `${pattern[i * 3 + 2]}:${Math.round(pattern[i * 3] * 100)}:${Math.round(pattern[i * 3 + 1] * 100)}`;
    const old = new Map();
    for (let i = 0; i < before.pattern.length / 3; i++) old.set(key(before.pattern, i), i);
    const pieces = new Map();
    let finite = true;
    for (let i = 0; i < after.pattern.length / 3; i++) {
      const piece = after.pattern[i * 3 + 2];
      const entry = pieces.get(piece) ?? { vertices: 0, same: 0, jump: 0 };
      pieces.set(piece, entry);
      entry.vertices += 1;
      const p = after.positions.slice(i * 3, i * 3 + 3);
      if (!p.every(Number.isFinite)) finite = false;
      const j = old.get(key(after.pattern, i));
      if (j === undefined) continue;
      const q = before.positions.slice(j * 3, j * 3 + 3);
      entry.same += 1;
      entry.jump = Math.max(entry.jump, Math.hypot(p[0] - q[0], p[1] - q[1], p[2] - q[2]));
    }
    return { finite, pieces: [...pieces.entries()].sort((a, b) => a[0] - b[0]).map(([, entry]) => entry) };
  }

  await check('edit a point of the sample bodice while it simulates: only that piece is meshed again, the cloth goes on from its state, sewn, without a jump or a long task (ticket 19)', async () => {
    // Device pixel ratio 1: SwiftShader draws the 3D view on the CPU, 4 × fewer pixels is faster.
    const { context, page, problems } = await openDrawing({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.avatar === 'ready', CANVAS, { timeout: 15_000 });
    await openSample(page);
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.placed === '2', CANVAS, { timeout: 30_000 });

    // Simulate until the seams are closed and the garment is on the shoulders, then pause. Since
    // ticket 31 the seams close at frame 36 and the garment then settles down the shoulders for a
    // few seconds, while the front's hem corner, the point edited below, folds and unfolds. An
    // edit of a part folded over on itself maps the new strip across the fold and the cloth throws
    // it out: a limit of `carry_state` (README, Edit while simulating). The same edit natively in
    // cotton poplin, with the bending of ticket 32: at frames 130 to 160 a vertex at 0.84 to
    // 1.03 m/s (edges of the new strip down to 0.79 of their length), from frame 200 to 400 at
    // 0.29 to 0.44 m/s. (Before ticket 32 the corner was folded between frames 40 and 105: this
    // check edited at frame 150, at frame 90 before ticket 31.)
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    await page.waitForFunction(() => window.__toileSimulation?.info().frames >= 240, null, { timeout: 300_000 });
    await page.getByRole('button', { name: 'Pause simulation' }).click();
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.simulation === 'paused', CANVAS);
    const built = await hook(page);
    const before = await slots(page);
    const sewn = await seams(page);
    assert.equal(built.builds, 1);
    assert.ok(sewn.maxGap < 1e-3, `the seams are sewn before the edit (${mm(sewn.maxGap)})`);

    // The Select tool, the front's hem corner on the body's left (260, 540).
    await page.keyboard.press('v');
    const view = await canvasInfo(page);
    await page.mouse.click(...pageXY(view, [260, 540]));
    const x = page.getByRole('spinbutton', { name: 'X', exact: true });
    await x.waitFor();
    assert.equal(await x.inputValue(), '260.0');

    // The long tasks of the main thread from the edit until the cloth has gone on for 30 frames.
    await page.evaluate(() => {
      window.__longest = 0;
      window.__tasks = new PerformanceObserver((list) => {
        for (const entry of list.getEntries()) window.__longest = Math.max(window.__longest, entry.duration);
      });
      window.__tasks.observe({ type: 'longtask' });
    });
    // 10 mm out: the hem is wider, the side seam about as long (260.2 → 260.8 mm).
    const started = Date.now();
    await x.fill('270');
    await page.keyboard.press('Enter');
    await page.waitForFunction((n) => window.__toileSimulation.info().builds > n, built.builds, { timeout: 30_000 });
    const took = Date.now() - started;
    const remeshed = await hook(page);
    const after = await slots(page);
    const opened = await seams(page);
    const jump = jumps(before, after);
    // Paused it stays paused, at the state it went on from.
    assert.equal(await state(page), 'paused');
    assert.ok(remeshed.carried, 'the cloth went on from its state');
    // Only the front is meshed again: the back keeps its mesh and each vertex its state.
    assert.equal(remeshed.carried.kept, 1, JSON.stringify(remeshed.carried));
    assert.equal(remeshed.carried.mapped, 1, JSON.stringify(remeshed.carried));
    assert.ok(jump.finite, 'a vertex is not a number');
    const [front, back] = jump.pieces;
    assert.equal(back.same, back.vertices, 'the back has the same mesh');
    assert.equal(back.jump, 0, `the back moved ${mm(back.jump)}`);
    // Most of the front's mesh is the same (the mesher's lattice is anchored at the pattern
    // origin); those vertices stay where they were (or are pushed out of the body a little).
    assert.ok(front.same > front.vertices / 2, `${front.same} of ${front.vertices} front vertices`);
    assert.ok(front.jump < 1e-3, `a front vertex jumped ${mm(front.jump)}`);
    // The new strip at the hem is outside the old outline: the side seam's hem end is open by the
    // corner's step at most.
    assert.ok(opened.maxGap < 0.0105, `a seam is ${mm(opened.maxGap)} open`);
    await shot(page, 'remesh-edited');

    // Simulate again: it goes on from there.
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    await page.waitForFunction(() => window.__toileSimulation.info().frames >= 30, null, { timeout: 60_000 });
    const longest = await page.evaluate(() => {
      window.__tasks.disconnect();
      return window.__longest;
    });
    // Frames enough to sew the new strip, or at rest before that (the app's rule: nothing moved for
    // half a second; on the body of v2 ticket 40 this drape rests near frame 50).
    await page.waitForFunction(
      (sel) => window.__toileSimulation.info().frames >= 60 || document.querySelector(sel)?.dataset.simulation === 'rest',
      CANVAS,
      { timeout: 60_000 },
    );
    if ((await state(page)) === 'running') await page.getByRole('button', { name: 'Pause simulation' }).click();
    const going = await hook(page);
    assert.ok(going.frames >= 40, `${going.frames} frames after the edit`);
    const closed = await seams(page);
    const against = await page.evaluate(() => window.__toileSimulation.contact());
    const away = await page.evaluate(() => window.__toileSimulation.distanceFromStart());
    console.log(
      `      edit to new cloth in ${took} ms; carried ${JSON.stringify(remeshed.carried)}; front ${front.same} of ${front.vertices} vertices unchanged, ` +
        `largest jump ${mm(front.jump)}, back ${mm(back.jump)}; seam gap before ${mm(sewn.maxGap)}, after the edit ${mm(opened.maxGap)}, ` +
        `${going.frames} frames later ${mm(closed.maxGap)}; fastest vertex ${going.fastest.toFixed(3)} m/s; longest task ${longest.toFixed(0)} ms; ` +
        `nearest to the body ${mm(against.body)}; ${(away * 100).toFixed(1)} cm from the first position`,
    );
    // Sewn again, no jerk, nothing inside the body, and not back at the first position (the
    // shoulder seams start 27 cm apart).
    assert.ok(closed.maxGap < 1e-3, `a seam is ${mm(closed.maxGap)} open`);
    assert.ok(going.fastest > 0 && going.fastest < 1, `a vertex at ${going.fastest} m/s`);
    assert.ok(against.body > 0, `a vertex is ${mm(-against.body)} inside the body`);
    assert.ok(away > 0.05, `the cloth is ${mm(away)} from its first position`);
    // The mesh is made in the worker; the page builds the cloth (≈ 1500 vertices) and moves the
    // state on the main thread: no long task over the threshold of the mesh check.
    assert.ok(longest < 150, `a task blocked the main thread for ${longest.toFixed(0)} ms`);
    await page.locator(CANVAS).focus();
    await page.keyboard.press('1');
    await afterFrames(page);
    await shot(page, 'remesh-going-on');
    assert.deepEqual(problems, []);
    await context.close();
  });
}
