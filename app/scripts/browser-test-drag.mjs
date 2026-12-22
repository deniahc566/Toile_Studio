// Browser checks of tickets 17 and 34 (drag the cloth in 3D; a firmer drag that holds a patch),
// run by browser-test.mjs with its helpers. A rectangle is drawn in the 2D view, put on the avatar's
// front torso and simulated; then a mouse, a finger (Chromium touch events through CDP) and the pen
// (synthetic PointerEvents: Chromium has no real pen here) take the cloth. window.__toileSimulation
// is the simulation's test hook: drag() is the drag now (the held vertex with the largest share, its
// target, how many vertices are held), position(slot) reads one vertex back from the GPU.
import assert from 'node:assert/strict';

/** 300 × 400 mm, the top edge at y = −200 (pattern y is down). */
const RECT = [[-150, -200], [150, -200], [150, 200], [-150, 200]];
const CANVAS = 'canvas[aria-label="3D view canvas"]';
const PEN = 31;

const distance = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
const target = (drag) => [drag.targetX, drag.targetY, drag.targetZ];

export async function dragChecks(h) {
  const { check, openDrawing, drawPiece, waitForStatus, afterFrames, decodePng, shot } = h;

  /** A new project with the rectangle on the front torso, simulated for 30 frames. */
  async function simulating(contextOptions = {}) {
    // Device pixel ratio 1: SwiftShader draws the 3D view on the CPU, 4 × fewer pixels is faster.
    const opened = await openDrawing({
      viewport: { width: 1280, height: 800 },
      deviceScaleFactor: 1,
      ...contextOptions,
    });
    const { page } = opened;
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.avatar === 'ready', CANVAS, { timeout: 15_000 });
    await page.keyboard.press('-');
    await page.keyboard.press('-');
    await drawPiece(page, RECT);
    await waitForStatus(page, '1 piece');
    await page.keyboard.press('v');
    const box = await page.locator('[data-point="torso-front"]').boundingBox({ timeout: 10_000 });
    await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.placed === '1', CANVAS, { timeout: 20_000 });
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.simulation === 'running', CANVAS, { timeout: 20_000 });
    await framesFrom(page, 0, 30);
    return opened;
  }

  /** Runs `run(opened)` on a simulating page, and closes it also after a failure (SwiftShader would go on). */
  async function withCloth(contextOptions, run) {
    const opened = await simulating(contextOptions);
    try {
      await run(opened);
      assert.deepEqual(opened.problems, []);
    } finally {
      await opened.context.close();
    }
  }

  /** Waits until the simulation has made `count` frames after `from` (the frame count then). */
  async function framesFrom(page, from, count) {
    await page.waitForFunction((n) => window.__toileSimulation.info().frames >= n, from + count, { timeout: 60_000 });
  }
  const frames = (page) => page.evaluate(() => window.__toileSimulation.info().frames);
  const drag = (page) => page.evaluate(() => window.__toileSimulation.drag());
  const position = (page, slot) => page.evaluate((s) => window.__toileSimulation.position(s), slot);
  const canvasData = (page) => page.evaluate((sel) => ({ ...document.querySelector(sel).dataset }), CANVAS);

  /** Waits until a drag holds the cloth, and returns it. */
  async function taken(page) {
    await page.waitForFunction(() => window.__toileSimulation.drag() !== null, null, { timeout: 15_000 });
    return drag(page);
  }

  /** A page point on the cloth: the cloth pixel (warm ecru) nearest the middle of all cloth pixels. */
  async function onCloth(page) {
    await afterFrames(page);
    const box = await page.evaluate((sel) => {
      const r = document.querySelector(sel).getBoundingClientRect();
      return {
        left: r.left,
        top: r.top,
        width: r.width,
        height: r.height,
        ratio: window.devicePixelRatio,
      };
    }, CANVAS);
    const image = decodePng(await page.screenshot());
    const cloth = [];
    for (let y = box.top; y < box.top + box.height; y += 2) {
      for (let x = box.left; x < box.left + box.width; x += 2) {
        const [r, , b] = image.at(Math.floor(x * box.ratio), Math.floor(y * box.ratio));
        if (r - b >= 10 && r > 90) cloth.push([x, y]);
      }
    }
    assert.ok(cloth.length > 200, `the cloth shows (${cloth.length} px)`);
    const mx = cloth.reduce((sum, p) => sum + p[0], 0) / cloth.length;
    const my = cloth.reduce((sum, p) => sum + p[1], 0) / cloth.length;
    let best = cloth[0];
    for (const p of cloth) if (Math.hypot(p[0] - mx, p[1] - my) < Math.hypot(best[0] - mx, best[1] - my)) best = p;
    return { point: best, box };
  }

  /**
   * Counts reads of the cloth's positions from now on, in window.__toileMaps: mapAsync of a buffer
   * larger than the 16-byte motion reading (its own async read every 6 frames).
   */
  async function countReads(page) {
    await page.evaluate(() => {
      if (!window.__toileMapAsync) {
        window.__toileMapAsync = GPUBuffer.prototype.mapAsync;
        GPUBuffer.prototype.mapAsync = function (...args) {
          if (this.size > 64) window.__toileMaps += 1;
          return window.__toileMapAsync.apply(this, args);
        };
      }
      window.__toileMaps = 0;
    });
  }

  /**
   * The smallest z (m; the avatar looks along +z) of the vertex at `slot` in the next 180 frames
   * (3 s), or the first z smaller than `z`. It stops when the cloth comes to rest (no more frames).
   */
  async function swingsBackBehind(page, slot, z) {
    const start = await frames(page);
    let nearest = Infinity;
    while (nearest >= z && (await frames(page)) < start + 180) {
      const now = await frames(page);
      await page.waitForFunction((n) => window.__toileSimulation.info().frames >= n || window.__toileSimulation.info().state !== 'running', now + 10, {
        timeout: 60_000,
      });
      nearest = Math.min(nearest, (await position(page, slot))[2]);
      if ((await page.evaluate(() => window.__toileSimulation.info().state)) !== 'running') break;
    }
    return nearest;
  }

  await check(
    'drag the cloth (mouse): the vertex follows the pointer, one readback per press, the release lets it swing back; a drag beside the cloth orbits',
    async () => {
      await withCloth({}, async ({ page }) => {
        // From the side: the drag moves in the view plane, so it can pull the cloth off the body.
        // (Not up along the body: there the cloth folds and friction can hold it where the drag
        // left it, 6–92 mm lower after 3 s, by the frame of the press; README, Drag the cloth.)
        await page.locator(CANVAS).focus();
        await page.keyboard.press('3');
        const { point, box } = await onCloth(page);
        const [x, y] = point;
        await page.mouse.move(x, y);
        await countReads(page);
        await page.mouse.down();
        const first = await taken(page);
        assert.equal(await page.evaluate(() => window.__toileMaps), 1, 'the press read the cloth back once');
        assert.equal((await canvasData(page)).dragging, 'cloth');
        const start = await position(page, first.slot);
        assert.ok(distance(start, target(first)) < 0.03, `the vertex under the pointer: ${distance(start, target(first))} m from the press`);

        // 30 px to the front (left in this view): the target goes off the chest, the vertex follows
        // (ticket 34: a patch held by a firm drag), with no read of the cloth while the drag goes on.
        await countReads(page);
        await page.mouse.move(x - 30, y, { steps: 6 });
        await framesFrom(page, await frames(page), 30);
        assert.equal(await page.evaluate(() => window.__toileMaps), 0, 'no read of the positions in the frames of the drag');
        const held = await drag(page);
        assert.equal(held.slot, first.slot);
        const pull = held.targetZ - first.targetZ;
        assert.ok(pull > 0.03, `the target went ${pull} m to the front`);
        assert.ok(Math.abs(held.targetX - first.targetX) < 0.01, `x stays (${held.targetX - first.targetX} m)`);
        assert.ok(Math.abs(held.targetY - first.targetY) < 0.01, `y stays (${held.targetY - first.targetY} m)`);
        const at = await position(page, held.slot);
        const pulled = at[2] - start[2];
        const behind = distance(at, target(held));
        console.log(
          `      slot ${held.slot} (${held.held} vertices held): target ${(pull * 1000).toFixed(0)} mm to the front, the vertex ${(pulled * 1000).toFixed(0)} mm, ${(behind * 1000).toFixed(1)} mm from its target`,
        );
        assert.ok(held.held > 1, `the drag holds a patch: ${held.held} vertices`);
        assert.ok(pulled > pull / 2, `the vertex follows: ${pulled} m of ${pull} m`);
        await shot(page, 'drag-held');

        // The release lets it go: nothing holds it off the body, so it swings back.
        await page.mouse.up();
        assert.equal(await drag(page), null);
        assert.equal((await canvasData(page)).dragging, undefined);
        const back = await swingsBackBehind(page, held.slot, at[2] - pulled / 2);
        console.log(`      after the release: ${((at[2] - back) * 1000).toFixed(0)} mm back`);
        assert.ok(back < at[2] - pulled / 2, `it swings back: z ${at[2]} -> ${back}`);

        // A drag on empty space (beside the avatar) orbits, also while the cloth moves.
        const yaw = Number((await canvasData(page)).yaw);
        const [ex, ey] = [box.left + 30, box.top + 30];
        await page.mouse.move(ex, ey);
        await page.mouse.down();
        await page.mouse.move(ex + 40, ey, { steps: 4 });
        await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.dragging === 'orbit', CANVAS, { timeout: 15_000 });
        await page.mouse.up();
        const orbited = Number((await canvasData(page)).yaw);
        assert.ok(Math.abs(orbited - yaw) > 10, `it orbits: yaw ${yaw} -> ${orbited}`);
        assert.equal(await drag(page), null, 'the cloth is not taken');
      });
    },
  );

  await check('drag the cloth: the GPU solver matches the CPU reference with the drag of a patch (30 frames)', async () => {
    await withCloth({}, async ({ page }) => {
      const [x, y] = (await onCloth(page)).point;
      await page.mouse.move(x, y);
      await page.mouse.down();
      await taken(page);
      await page.mouse.move(x + 20, y - 50, { steps: 5 });
      const result = await page.evaluate(() => window.__toileSimulation.compare(30));
      const { before, after, held } = result.drag;
      console.log(
        `      GPU vs CPU with a drag of ${held} vertices: ${result.vertices} vertices: max difference ${result.maxDifference.toExponential(2)} m; the held vertex ${(before * 1000).toFixed(0)} -> ${(after * 1000).toFixed(1)} mm from its target`,
      );
      assert.ok(held > 1, `the drag holds a patch: ${held} vertices`);
      assert.ok(after < before / 2, `the CPU reference has the drag springs: ${before} -> ${after} m`);
      // The same operations in the same order (cpu.rs, solver.wgsl): equal on SwiftShader.
      assert.equal(result.maxDifference, 0, `max difference ${result.maxDifference} m`);
      // A reset keeps the drag; the release ends it.
      assert.notEqual(await drag(page), null);
      await page.mouse.up();
      assert.equal(await drag(page), null);
    });
  });

  await check(
    'drag the cloth (touch, pen): a finger takes it, a second finger lets it go and pinches; the pen takes it, then a finger only moves the camera',
    async () => {
      await withCloth({ hasTouch: true }, async ({ context, page }) => {
        const cdp = await context.newCDPSession(page);
        const touch = (type, points) =>
          cdp.send('Input.dispatchTouchEvent', {
            type,
            touchPoints: points.map(([x, y], id) => ({ x, y, id })),
          });
        const pointer = (type, pointerType, pointerId, [x, y]) =>
          page.evaluate(
            ({ sel, type, init }) =>
              document.querySelector(sel).dispatchEvent(
                new PointerEvent(type, {
                  bubbles: true,
                  cancelable: true,
                  composed: true,
                  ...init,
                }),
              ),
            {
              sel: CANVAS,
              type,
              init: {
                pointerType,
                pointerId,
                isPrimary: true,
                clientX: x,
                clientY: y,
                button: type === 'pointermove' ? -1 : 0,
                buttons: type === 'pointerup' ? 0 : 1,
                pressure: type === 'pointerup' ? 0 : 0.5,
              },
            },
          );

        // One finger: held until it moves, then it takes the cloth where it went down.
        const [x, y] = (await onCloth(page)).point;
        await touch('touchStart', [[x, y]]);
        for (const d of [10, 20, 30]) await touch('touchMove', [[x, y - d]]);
        const fingerDrag = await taken(page);
        assert.equal((await canvasData(page)).dragging, 'cloth');
        for (const d of [40, 50, 60]) await touch('touchMove', [[x, y - d]]);
        await afterFrames(page);
        const moved = await drag(page);
        assert.ok(moved.targetY > fingerDrag.targetY + 0.01, `the finger moves the target: ${fingerDrag.targetY} -> ${moved.targetY}`);

        // A second finger: the cloth goes, the two fingers pinch.
        const zoom = Number((await canvasData(page)).distance);
        await touch('touchStart', [
          [x, y - 60],
          [x + 100, y - 60],
        ]);
        assert.equal(await drag(page), null, 'a second finger lets the cloth go');
        for (const d of [120, 140, 160, 180, 200])
          await touch('touchMove', [
            [x, y - 60],
            [x + d, y - 60],
          ]);
        await touch('touchEnd', []);
        const pinched = Number((await canvasData(page)).distance);
        assert.ok(Math.abs(zoom / pinched - 2) < 0.1, `the fingers pinch: distance ${zoom} -> ${pinched}`);

        // The pen: held until it moves more than its slop, then it takes the cloth where it went down.
        const pen = (await onCloth(page)).point;
        await pointer('pointerdown', 'pen', PEN, pen);
        await pointer('pointermove', 'pen', PEN, [pen[0], pen[1] - 4]);
        assert.equal(await drag(page), null, 'the pen is held');
        for (const d of [10, 20, 30, 40]) await pointer('pointermove', 'pen', PEN, [pen[0], pen[1] - d]);
        const penDrag = await taken(page);
        for (const d of [50, 60]) await pointer('pointermove', 'pen', PEN, [pen[0], pen[1] - d]);
        await afterFrames(page);
        assert.ok((await drag(page)).targetY > penDrag.targetY + 0.005, 'the pen moves the target');
        await pointer('pointerup', 'pen', PEN, [pen[0], pen[1] - 60]);
        assert.equal(await drag(page), null, 'the pen lets it go');

        // Pen mode: after the palm time, a finger on the cloth orbits and does not take it.
        await page.waitForTimeout(600);
        const yaw = Number((await canvasData(page)).yaw);
        const finger = (await onCloth(page)).point;
        await touch('touchStart', [finger]);
        for (const d of [10, 20, 30, 40]) await touch('touchMove', [[finger[0] + d, finger[1]]]);
        await touch('touchEnd', []);
        assert.ok(Math.abs(Number((await canvasData(page)).yaw) - yaw) > 10, 'in pen mode a finger orbits');
        assert.equal(await drag(page), null, 'in pen mode a finger does not take the cloth');
      });
    },
  );
}
