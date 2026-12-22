// Browser checks of tickets 13 (hanging cloth: the first GPU solver), 15 (collision with the
// avatar) and 16 (sewing), run by browser-test.mjs with its helpers. The cloth is a rectangle drawn
// in the 2D view and put on the avatar's front torso or left arm (ticket 14, a tap on its placement
// point): it starts there, hangs from its two top corners and falls onto the body; or the sample
// bodice (File > Open sample), whose seams sew its front and back together on the body.
// window.__toileSimulation is the simulation's test hook (not in the UI): the state and frame
// count, the GPU vs CPU check, where the cloth is against the body, how far the seams are open and
// the GPU time of a frame. Ticket 36: the folded bodice (the sample `folded-bodice`, made by the
// engine in node and opened with File > Open file) sews on both sides of its fold lines.
import assert from 'node:assert/strict';
import { openProjectFile, sampleFile } from './node-engine.mjs';
// The status bar's count format, from the library (ticket 62: one rounding path).
import { formatCount } from '../../ui/dist/i18n.js';
import { openSample } from './browser-test-window.mjs';

/** 300 × 400 mm, the top edge at y = −200 (pattern y is down). */
const RECT = [[-150, -200], [150, -200], [150, 200], [-150, 200]];

/** Counts requestAnimationFrame calls in window.__toileFrames (run in the page). */
function countFrames() {
  const request = window.requestAnimationFrame.bind(window);
  window.__toileFrames = 0;
  window.requestAnimationFrame = (callback) => {
    window.__toileFrames += 1;
    return request(callback);
  };
}

/** Run in the page before the app: the names of the workers that it starts (they share one script). */
function namesOfWorkers() {
  window.__toileWorkers = [];
  const Base = window.Worker;
  window.Worker = class extends Base {
    constructor(url, options) {
      super(url, options);
      window.__toileWorkers.push(options?.name);
    }
  };
}

export async function simulationChecks(h) {
  const { check, openDrawing, drawPiece, waitForStatus, afterFrames, decodePng, shot, axe } = h;
  const CANVAS = 'canvas[aria-label="3D view canvas"]';

  /** A new project with `points` drawn and put on `point` (the front torso), the frames counted. */
  async function openPiece(points = RECT, { zoomOut = 2, point = 'torso-front' } = {}) {
    // Device pixel ratio 1: SwiftShader draws the 3D view on the CPU, 4 × fewer pixels is faster.
    const opened = await openDrawing({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
    const { page } = opened;
    // The app calls the global requestAnimationFrame each time: a wrapper set now counts them all.
    await page.evaluate(countFrames);
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.avatar === 'ready', CANVAS, { timeout: 15_000 });
    // Smaller, so that a large piece fits in the 2D view.
    for (let i = 0; i < zoomOut; i++) await page.keyboard.press('-');
    await drawPiece(page, points);
    await waitForStatus(page, '1 piece');
    await page.keyboard.press('v');
    assert.equal(await page.getByRole('button', { name: 'Simulate', exact: true }).isDisabled(), true, 'nothing on the avatar yet');
    await place(page, point, 1);
    return opened;
  }

  /** Taps a placement point (the selected piece goes there) and waits until `count` placed pieces show. */
  async function place(page, key, count) {
    const box = await page.locator(`[data-point="${key}"]`).boundingBox({ timeout: 10_000 });
    await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
    await page.waitForFunction(([sel, n]) => document.querySelector(sel)?.dataset.placed === String(n), [CANVAS, count], { timeout: 20_000 });
  }

  /** A new page with the sample bodice (File > Open sample): two pieces placed on the avatar, four seams. */
  async function openSampleIn3d() {
    const opened = await openDrawing({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
    const { page } = opened;
    await page.evaluate(countFrames);
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.avatar === 'ready', CANVAS, { timeout: 15_000 });
    await openSample(page);
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.placed === '2', CANVAS, { timeout: 30_000 });
    return opened;
  }

  const state = (page) => page.evaluate((sel) => document.querySelector(sel)?.dataset.simulation, CANVAS);
  const seams = (page) => page.evaluate(() => window.__toileSimulation.seams());
  const contact = (page) => page.evaluate(() => window.__toileSimulation.contact());
  const mm = (m) => `${(m * 1000).toFixed(2)} mm`;
  const hook = (page) => page.evaluate(() => window.__toileSimulation.info());
  const status = async (page) => (await page.getByTestId('simulation-status').innerText()).replace(/\s+/g, ' ').trim();
  /** A count as the status bar writes it, after the spaces are made plain: 1509 -> "1 509". */
  const count = (n) => formatCount(n).replace(/\s/g, ' ');

  async function waitForState(page, expected, timeout = 20_000) {
    await page.waitForFunction(([sel, value]) => document.querySelector(sel)?.dataset.simulation === value, [CANVAS, expected], { timeout });
  }

  /** The 3D canvas as pixels, `at(x, y)` in canvas CSS px. */
  async function picture(page) {
    await afterFrames(page);
    const box = await page.evaluate((sel) => {
      const r = document.querySelector(sel).getBoundingClientRect();
      return { left: r.left, top: r.top, width: r.width, height: r.height, ratio: window.devicePixelRatio };
    }, CANVAS);
    const image = decodePng(await page.screenshot());
    return { box, at: (x, y) => image.at(Math.floor((box.left + x) * box.ratio), Math.floor((box.top + y) * box.ratio)) };
  }

  /** The canvas pixels in the cloth color (warm ecru; the avatar and the ground are neutral gray), every 2 CSS px. */
  function clothPixels(picture) {
    let count = 0;
    for (let y = 0; y < picture.box.height; y += 2) {
      for (let x = 0; x < picture.box.width; x += 2) {
        const [r, , b] = picture.at(x, y);
        if (r - b >= 10 && r > 90) count++;
      }
    }
    return count;
  }

  /** Mean absolute difference (0–255) between two pictures of the canvas, on a 60 × 60 grid. */
  function difference(a, b) {
    let sum = 0;
    let count = 0;
    for (let i = 0; i < 60; i++) {
      for (let j = 0; j < 60; j++) {
        const x = ((i + 0.5) / 60) * a.box.width;
        const y = ((j + 0.5) / 60) * a.box.height;
        const p = a.at(x, y);
        const q = b.at(x, y);
        sum += Math.abs(p[0] - q[0]) + Math.abs(p[1] - q[1]) + Math.abs(p[2] - q[2]);
        count += 3;
      }
    }
    return sum / count;
  }

  await check('the body field is made at the first Simulate only: no body worker before, one after, none for later Simulates (ticket 29)', async () => {
    const opened = await openDrawing({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
    const { context, page, problems } = opened;
    // Again with the workers counted from the start of the app, then a new project as openDrawing does.
    await page.addInitScript(namesOfWorkers);
    await page.reload();
    await page.waitForFunction(() => document.querySelector('canvas')?.dataset.zoom, null, { timeout: 10_000 });
    await afterFrames(page);
    await page.keyboard.press('ControlOrMeta+n');
    await waitForStatus(page, '0 pieces');
    for (let i = 0; i < 2; i++) await page.keyboard.press('-');
    const workerStarts = () => page.evaluate(() => window.__toileWorkers.filter((name) => name === 'body-worker').length);
    await page.evaluate(countFrames);
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.avatar === 'ready', CANVAS, { timeout: 15_000 });
    for (let i = 0; i < 2; i++) await page.keyboard.press('-');
    await drawPiece(page, RECT);
    await waitForStatus(page, '1 piece');
    await page.keyboard.press('v');
    await place(page, 'torso-front', 1);
    await page.waitForTimeout(3000);
    assert.equal(await workerStarts(), 0, 'no body worker after start-up and drawing');
    assert.equal(await page.locator(CANVAS).getAttribute('data-body'), 'idle');
    // Collect the status texts: the first Simulate shows that it prepares the avatar.
    await page.evaluate(() => {
      window.__toileTexts = new Set();
      const read = () => {
        const text = document.querySelector('[data-testid="simulation-status"]')?.textContent?.replace(/\s+/g, ' ').trim();
        if (text) window.__toileTexts.add(text);
      };
      new MutationObserver(read).observe(document.body, { subtree: true, childList: true, characterData: true });
      read();
    });
    await page.evaluate(() => {
      window.__long = [];
      new PerformanceObserver((list) => {
        for (const e of list.getEntries()) window.__long.push([Math.round(e.startTime), Math.round(e.duration)]);
      }).observe({ type: 'longtask', buffered: true });
      window.__pressed = performance.now();
      new MutationObserver(() => {
        if (window.__arrived === undefined && document.querySelector('canvas[aria-label="3D view canvas"]')?.dataset.body === 'ready') window.__arrived = performance.now();
      }).observe(document.body, { subtree: true, attributes: true });
    });
    await page.keyboard.press('Shift+Space');
    await waitForState(page, 'running');
    assert.equal(await workerStarts(), 1, 'one body worker after the first Simulate');
    const texts = await page.evaluate(() => [...window.__toileTexts]);
    assert.ok(texts.some((text) => text.startsWith('Cloth waits for the avatar')), `the status says that it prepares the avatar (saw: ${texts.join(' | ')})`);
    assert.equal(await page.locator(CANVAS).getAttribute('data-body'), 'ready');
    await page.waitForTimeout(2000);
    const long = await page.evaluate(() => ({ pressed: Math.round(window.__pressed), arrived: Math.round(window.__arrived), long: window.__long }));
    console.log(`      Simulate at ${long.pressed} ms, field arrived at ${long.arrived} ms; long tasks (start, duration ms): ${JSON.stringify(long.long)}`);
    // A later Simulate does not wait and does not start another worker.
    await page.getByRole('button', { name: 'Reset simulation' }).click();
    await waitForState(page, 'paused');
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    await waitForState(page, 'running');
    assert.equal(await workerStarts(), 1, 'no second body worker');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Simulate (Shift+Space): the placed piece becomes the cloth, moves, comes to rest, and then no frame is drawn', async () => {
    const { context, page, problems } = await openPiece();
    const button = page.getByRole('button', { name: 'Simulate', exact: true });
    assert.equal(await button.isEnabled(), true);
    assert.equal(await page.getByRole('button', { name: 'Reset simulation' }).isDisabled(), true);
    assert.equal(await page.getByTestId('simulation-status').count(), 0, 'no simulation status before Simulate');
    const before = await picture(page);
    const placed = clothPixels(before);
    await shot(page, 'sim-placed');
    assert.ok(placed > 500, `the placed piece shows (${placed} px)`);

    await page.keyboard.press('Shift+Space');
    await waitForState(page, 'running');
    await page.getByRole('button', { name: 'Pause simulation' }).waitFor();
    assert.match(await status(page), /^Cloth active/);
    // The cloth starts where the piece was placed and replaces its preview.
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.placed === '0', CANVAS, { timeout: 10_000 });
    const start = await picture(page);
    await shot(page, 'sim-start');
    await page.waitForFunction(() => window.__toileSimulation.info().frames >= 40, null, { timeout: 30_000 });
    const later = await picture(page);
    const vertices = (await hook(page)).vertices;
    assert.ok(vertices > 200, `${vertices} vertices`);
    // Ticket 62: one phrase, the counts with a narrow space ("1 509"), the frame time a whole number.
    assert.match(await status(page), new RegExp(`Cloth active (· \\d[\\d ]* ms per frame )?· ${count(vertices)} vertices`));
    const shown = clothPixels(start);
    console.log(`      cloth px: placed ${placed}, cloth ${shown}, after 40 frames ${clothPixels(later)}; picture change ${difference(start, later).toFixed(3)}`);
    assert.ok(Math.abs(shown - placed) < 0.3 * placed, `the cloth shows where the piece was (${shown} px, placed ${placed} px)`);
    assert.ok(difference(start, later) > 0.2, `the cloth moves (${difference(start, later).toFixed(3)})`);
    await shot(page, 'sim-running');

    await waitForState(page, 'rest', 120_000);
    const info = await hook(page);
    console.log(`      at rest after ${info.frames} frames (${(info.frames / 60).toFixed(1)} s simulated), ${vertices} vertices, ${info.frameMs} ms per frame`);
    assert.match(await status(page), new RegExp(`^Cloth at rest · ${count(vertices)} vertices$`));
    // At rest within a few simulated seconds, away from its first position.
    assert.ok(info.frames < 600, `${info.frames} frames`);
    const moved = await page.evaluate(() => window.__toileSimulation.distanceFromStart());
    assert.ok(moved > 0.01, `the cloth moved ${moved} m`);
    // Ticket 15: no vertex inside the body (this piece hangs from its pins in front of the bust).
    const against = await contact(page);
    console.log(`      nearest to the body ${mm(against.body)} (field ${mm(against.field)}), ${against.touching} vertices touch`);
    assert.equal(against.vertices, vertices);
    assert.ok(against.body > 0, `a vertex is ${mm(-against.body)} inside the body`);
    // No more frames once at rest.
    await afterFrames(page);
    const frames = await page.evaluate(() => window.__toileFrames);
    await page.waitForTimeout(500);
    assert.equal(await page.evaluate(() => window.__toileFrames), frames, 'requestAnimationFrame stopped');
    assert.equal((await hook(page)).frames, info.frames, 'no step at rest');
    await shot(page, 'sim-rest');
    await axe(page, 'simulation at rest');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('a piece on the left arm falls onto it and comes to rest on the body, no vertex inside (ticket 15)', async () => {
    const { context, page, problems } = await openPiece(RECT, { point: 'arm-left' });
    await page.keyboard.press('Shift+Space');
    await waitForState(page, 'running');
    assert.equal(await page.locator(CANVAS).getAttribute('data-body'), 'ready', 'the collision field is made (in a worker) before the cloth runs');
    await page.waitForFunction(() => window.__toileSimulation.info().frames >= 30, null, { timeout: 30_000 });
    const falling = await contact(page);
    assert.ok(falling.body > 0, `a vertex is ${mm(-falling.body)} inside the body after 30 frames`);
    await waitForState(page, 'rest', 120_000);
    const info = await hook(page);
    const rest = await contact(page);
    console.log(`      at rest after ${info.frames} frames; nearest to the body ${mm(rest.body)} (field ${mm(rest.field)}), ${rest.touching} of ${rest.vertices} vertices touch`);
    assert.ok(info.frames < 600, `${info.frames} frames`);
    // It lies on the arm: vertices at their contact distance (2 mm + half the thickness), none
    // inside the body.
    assert.ok(rest.touching >= 10, `${rest.touching} vertices touch the body`);
    assert.ok(rest.body > 0.001, `a vertex is ${mm(rest.body)} from the body`);
    assert.ok(rest.field > 0.001, `a vertex is ${mm(rest.field)} from the body in the field`);
    await shot(page, 'sim-arm-rest');
    // Seen from the avatar's left (View, Left: 3).
    await page.locator(CANVAS).focus();
    await page.keyboard.press('3');
    await afterFrames(page);
    await shot(page, 'sim-arm-rest-left');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('the GPU solver matches the CPU reference (wasm) after 40 frames, with the cloth on the body', async () => {
    const { context, page, problems } = await openPiece(RECT, { point: 'arm-left' });
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    await waitForState(page, 'running');
    const result = await page.evaluate(() => window.__toileSimulation.compare(40));
    console.log(`      GPU vs CPU: ${result.vertices} vertices, ${result.frames} frames: max difference ${result.maxDifference.toExponential(2)} m, max move ${(result.maxMove * 1000).toFixed(1)} mm`);
    assert.ok(result.maxMove > 0.01, `the cloth moved ${result.maxMove} m`);
    // f32 rounding (fused multiply-adds, the GPU's division) differs between the two; Gauss–Seidel
    // spreads it but damps it: well under a tenth of a millimetre while the cloth moved centimetres.
    assert.ok(result.maxDifference < 1e-4, `max difference ${result.maxDifference} m`);
    assert.equal(await state(page), 'paused');
    // The comparison covers the contact: after 40 frames (run again on the GPU) the piece lies on the arm.
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    await page.waitForFunction(() => window.__toileSimulation.info().frames >= 40, null, { timeout: 30_000 });
    const against = await contact(page);
    assert.ok(against.touching >= 5, `${against.touching} vertices touch the body`);
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('File > Open sample, Simulate: the seams sew the bodice into a garment that rests on the avatar, the seams closed (ticket 16)', async () => {
    const { context, page, problems } = await openSampleIn3d();
    await shot(page, 'sew-sample-placed');
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    await waitForState(page, 'running');
    const open = await seams(page);
    // The two sides of each seam have as many vertices (the mesher matches them): a pair each.
    assert.ok(open.springs >= 30, `${open.springs} sewn pairs`);
    await page.waitForFunction(() => window.__toileSimulation.info().frames >= 30, null, { timeout: 60_000 });
    const closing = await seams(page);
    console.log(`      ${open.springs} sewn pairs; largest seam gap at the start ${mm(open.maxGap)}, after ${(await hook(page)).frames} frames ${mm(closing.maxGap)}`);
    await shot(page, 'sew-sample-running');
    await waitForState(page, 'rest', 240_000);
    const info = await hook(page);
    const rest = await seams(page);
    const against = await contact(page);
    console.log(
      `      at rest after ${info.frames} frames (${(info.frames / 60).toFixed(1)} s simulated), ${info.vertices} vertices; seam gap max ${mm(rest.maxGap)}, mean ${mm(rest.meanGap)}; nearest to the body ${mm(against.body)}, ${against.touching} vertices touch`,
    );
    assert.ok(open.maxGap > 0.05, `the pieces start apart (${mm(open.maxGap)})`);
    assert.ok(info.frames < 600, `${info.frames} frames`);
    // At rest the seams are closed (a sewn pair at most 1 mm apart), the garment lies on the body
    // (it hangs on the shoulders) and no vertex is inside it.
    assert.ok(rest.maxGap < 1e-3, `a seam is ${mm(rest.maxGap)} open`);
    assert.ok(against.touching >= 10, `${against.touching} vertices touch the body`);
    assert.ok(against.body > 0, `a vertex is ${mm(-against.body)} inside the body`);
    // The sewn garment from the front and from the avatar's left (View: 1, 3).
    await page.locator(CANVAS).focus();
    await page.keyboard.press('1');
    await afterFrames(page);
    await shot(page, 'sew-sample-rest-front');
    await page.keyboard.press('3');
    await afterFrames(page);
    await shot(page, 'sew-sample-rest-left');
    await axe(page, 'sewn garment at rest');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('the GPU solver matches the CPU reference (wasm) after 40 frames with seams (the sample bodice)', async () => {
    const { context, page, problems } = await openSampleIn3d();
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    await waitForState(page, 'running');
    const result = await page.evaluate(() => window.__toileSimulation.compare(40));
    console.log(`      GPU vs CPU: ${result.vertices} vertices, ${result.frames} frames: max difference ${result.maxDifference.toExponential(2)} m, max move ${(result.maxMove * 1000).toFixed(1)} mm`);
    // The seams pull the pieces together by centimetres in these frames.
    assert.ok(result.maxMove > 0.02, `the cloth moved ${result.maxMove} m`);
    assert.ok(result.maxDifference < 1e-4, `max difference ${result.maxDifference} m`);
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('The folded bodice (ticket 36): two halves on fold lines and two seams; it shows the mirrors of its seams, sews on both sides and rests; the GPU matches the CPU', async () => {
    const opened = await openDrawing({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
    const { context, page, problems } = opened;
    await page.evaluate(countFrames);
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.avatar === 'ready', CANVAS, { timeout: 15_000 });
    await openProjectFile(page, await sampleFile('folded-bodice'), 'folded-bodice.toile');
    await waitForStatus(page, '2 pieces');
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.placed === '2', CANVAS, { timeout: 30_000 });
    // 2D: two seams in the list (the front's drawn half to the back's mirrored half); each seam and
    // its mirror have a tag on each side: 8 tags, 4 of them for the mirrors.
    assert.equal(await page.getByTestId('seam-row').count(), 2);
    await page.waitForFunction(() => document.querySelectorAll('[data-testid="seam-tag"]').length === 8, null, { timeout: 10_000 });
    assert.equal(await page.locator('[data-testid="seam-tag"][data-mirror="true"]').count(), 4);
    await page.getByTestId('seam-row').first().click();
    assert.equal(await page.getByTestId('seam-mirror').innerText(), 'Toile also sews this seam on the other half of each folded piece.');
    assert.match(await page.getByTestId('seam-side-a').innerText(), /^Front, /);
    assert.match(await page.getByTestId('seam-side-b').innerText(), /^Back \(mirrored half\), /);
    await shot(page, 'fold-sew-bodice-2d');

    // Simulate to rest: the seams and their mirrors close (no pair more than 1 mm apart), on the body.
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    await waitForState(page, 'running');
    const open = await seams(page);
    // About 1.6 times the frames of the bodice (240 s there): on a loaded machine SwiftShader needs it.
    await waitForState(page, 'rest', 400_000);
    const info = await hook(page);
    const rest = await seams(page);
    const against = await contact(page);
    console.log(
      `      ${open.springs} sewn pairs (the seams and their mirrors); at rest after ${info.frames} frames (${(info.frames / 60).toFixed(1)} s simulated), ${info.vertices} vertices; seam gap max ${mm(rest.maxGap)}, mean ${mm(rest.meanGap)}; nearest to the body ${mm(against.body)}, ${against.touching} vertices touch`,
    );
    // 40 natively (6 and 14 pairs a seam, and as many for each mirror); 20 if the mirrors were not sewn.
    assert.ok(open.springs >= 36, `${open.springs} sewn pairs: both sides are sewn`);
    assert.ok(open.maxGap > 0.05, `the pieces start apart (${mm(open.maxGap)})`);
    // Later than the bodice (frame 379): its mesh has two more outline corners, at the centre
    // front and back. With the app's numbers the CPU reference (native) rests the bodice at frame
    // 377, the folded bodice at 628, and the folded bodice unfolded (plain pieces, the same mesh
    // outline, four seams) at 799: the mesh makes the difference, not the fold.
    assert.ok(info.frames < 900, `${info.frames} frames`);
    assert.ok(rest.maxGap < 1e-3, `a seam is ${mm(rest.maxGap)} open`);
    assert.ok(against.touching >= 10, `${against.touching} vertices touch the body`);
    assert.ok(against.body > 0, `a vertex is ${mm(-against.body)} inside the body`);
    await page.locator(CANVAS).focus();
    await page.keyboard.press('1');
    await afterFrames(page);
    await shot(page, 'fold-sew-bodice-rest-front');

    // The GPU solver and the CPU reference after 40 frames from the first position, with the four
    // seams and the mirrored grain.
    const result = await page.evaluate(() => window.__toileSimulation.compare(40));
    console.log(`      GPU vs CPU: ${result.vertices} vertices, ${result.frames} frames: max difference ${result.maxDifference.toExponential(2)} m, max move ${(result.maxMove * 1000).toFixed(1)} mm`);
    assert.ok(result.maxMove > 0.02, `the cloth moved ${result.maxMove} m`);
    assert.ok(result.maxDifference < 1e-4, `max difference ${result.maxDifference} m`);
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Pause, Reset simulation (menu) puts the cloth back; a hidden page pauses; an edit while paused builds the cloth again', async () => {
    const { context, page, problems } = await openPiece();
    await page.keyboard.press('Shift+Space');
    await page.waitForFunction(() => window.__toileSimulation.info().frames >= 20, null, { timeout: 20_000 });

    // Hidden: no frames; visible: it goes on.
    const setVisibility = (value) =>
      page.evaluate((v) => {
        Object.defineProperty(document, 'visibilityState', { configurable: true, get: () => v });
        document.dispatchEvent(new Event('visibilitychange'));
      }, value);
    await setVisibility('hidden');
    await afterFrames(page);
    const hidden = (await hook(page)).frames;
    await page.waitForTimeout(400);
    assert.equal((await hook(page)).frames, hidden, 'no step while hidden');
    assert.equal(await state(page), 'running');
    await setVisibility('visible');
    await page.waitForFunction((n) => window.__toileSimulation.info().frames > n + 5, hidden, { timeout: 10_000 });

    // Pause (Shift+Space): the frames stop, the cloth stays where it is.
    await page.keyboard.press('Shift+Space');
    await waitForState(page, 'paused');
    assert.match(await status(page), /^Cloth paused/);
    const paused = (await hook(page)).frames;
    await page.waitForTimeout(300);
    assert.equal((await hook(page)).frames, paused);
    assert.ok((await page.evaluate(() => window.__toileSimulation.distanceFromStart())) > 0.005);
    const moved = await picture(page);

    // Reset simulation in the Simulation menu.
    await page.getByRole('button', { name: 'Simulation', exact: true }).click();
    await page.getByRole('menuitem', { name: 'Reset simulation' }).click();
    await afterFrames(page);
    assert.ok((await page.evaluate(() => window.__toileSimulation.distanceFromStart())) < 1e-6, 'back at the first position');
    assert.equal(await state(page), 'paused');
    const reset = await picture(page);
    assert.ok(difference(moved, reset) > 0.1, 'the picture changed');

    // A second piece while paused: not on the avatar, it is not simulated; placed (front hips),
    // the cloth is built again with both, at its first position.
    const before = (await hook(page)).vertices;
    // (Inside the first one in 2D, so that it fits in the view.)
    await drawPiece(page, [[-100, -100], [100, -100], [100, 100], [-100, 100]]);
    await waitForStatus(page, '2 pieces');
    await page.keyboard.press('v');
    await afterFrames(page);
    assert.equal((await hook(page)).vertices, before, 'an unplaced piece is not simulated');
    const hips = await page.locator('[data-point="hips-front"]').boundingBox({ timeout: 10_000 });
    await page.mouse.click(hips.x + hips.width / 2, hips.y + hips.height / 2);
    await page.waitForFunction((n) => window.__toileSimulation.info().vertices > n, before, { timeout: 20_000 });
    assert.equal(await state(page), 'paused');
    assert.ok((await page.evaluate(() => window.__toileSimulation.distanceFromStart())) < 1e-6);
    await shot(page, 'sim-two-pieces');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('performance: the GPU time of a frame at about 5k and 20k vertices (SwiftShader)', async () => {
    const big = [[-300, -400], [300, -400], [300, 400], [-300, 400]];
    const { context, page, problems } = await openPiece(big, { zoomOut: 4 });
    const field = page.getByRole('spinbutton', { name: 'Mesh edge length', exact: true });
    const report = [];
    for (const [edge, frames] of [['10', 5], ['5', 3]]) {
      await field.fill(edge);
      await page.keyboard.press('Enter');
      if ((await state(page)) === 'off') {
        await page.getByRole('button', { name: 'Simulate', exact: true }).click();
      }
      await page.waitForFunction(
        ([sel, edgeLength]) => {
          const info = window.__toileSimulation?.info();
          return info && info.vertices > (edgeLength === '5' ? 15_000 : 4_000) && document.querySelector(sel)?.dataset.simulation !== 'waiting';
        },
        [CANVAS, edge],
        { timeout: 60_000 },
      );
      const { vertices } = await hook(page);
      const ms = await page.evaluate((n) => window.__toileSimulation.benchmark(n), frames);
      report.push(`${vertices} vertices: ${ms.toFixed(0)} ms per frame`);
      assert.ok(Number.isFinite(ms) && ms > 0);
    }
    console.log(`      SwiftShader GPU time: ${report.join(', ')}`);
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('New from template > T-shirt (v2 ticket 01): the Design panel; Simulate sews the T-shirt, it rests on the avatar with the seams closed; the GPU matches the CPU; a size change makes the pieces again (one undo step) and the cloth follows', async () => {
    const opened = await openDrawing({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
    const { context, page, problems } = opened;
    await page.evaluate(countFrames);
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.avatar === 'ready', CANVAS, { timeout: 15_000 });
    await page.getByRole('button', { name: 'File' }).click();
    await page.getByRole('menuitem', { name: 'New from template' }).click();
    await page.getByRole('menuitem', { name: 'T-shirt' }).click();
    await waitForStatus(page, '6 pieces');
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.placed === '6', CANVAS, { timeout: 30_000 });
    // The Design panel (no piece selected): the template, size M, the options.
    await page.getByRole('heading', { name: 'Design' }).waitFor();
    assert.equal(await page.getByTestId('design-template').innerText(), 'T-shirt');
    assert.equal(await page.getByRole('radio', { name: 'M', exact: true }).getAttribute('aria-checked'), 'true');
    assert.equal(await page.getByRole('radio', { name: 'Regular' }).getAttribute('aria-checked'), 'true');
    assert.ok(await page.getByRole('spinbutton', { name: 'Body length' }).isVisible());
    assert.equal(await page.getByTestId('seam-row').count(), 11);
    await shot(page, 'design-t-shirt-placed');

    /** Simulate to rest: the seams (and the mirrors of the shoulder and side seams) closed, on the body. */
    async function toRest(label, { apart = true } = {}) {
      if ((await state(page)) !== 'running') await page.getByRole('button', { name: 'Simulate', exact: true }).click();
      await waitForState(page, 'running', 60_000).catch(async (error) => {
        throw new Error(`${label}: the simulation is ${await state(page)} (${await status(page)}): ${error.message}; ${problems.join('; ')}`);
      });
      const open = await seams(page);
      await waitForState(page, 'rest', 600_000);
      const info = await hook(page);
      const rest = await seams(page);
      const against = await contact(page);
      console.log(
        `      ${label}: ${open.springs} sewn pairs; at rest after ${info.frames} frames (${(info.frames / 60).toFixed(1)} s simulated), ${info.vertices} vertices; seam gap max ${mm(rest.maxGap)}, mean ${mm(rest.meanGap)}; nearest to the body ${mm(against.body)}, ${against.touching} vertices touch`,
      );
      if (apart) assert.ok(open.maxGap > 0.05, `the pieces start apart (${mm(open.maxGap)})`);
      assert.ok(rest.maxGap < 1e-3, `a seam is ${mm(rest.maxGap)} open`);
      assert.ok(against.touching >= 10, `${against.touching} vertices touch the body`);
      assert.ok(against.body > 0, `a vertex is ${mm(-against.body)} inside the body`);
      return info;
    }
    const m = await toRest('size M');
    await page.locator(CANVAS).focus();
    await page.keyboard.press('1');
    await afterFrames(page);
    await shot(page, 'design-t-shirt-rest-front');
    await page.keyboard.press('3');
    await afterFrames(page);
    await shot(page, 'design-t-shirt-rest-left');
    const result = await page.evaluate(() => window.__toileSimulation.compare(40));
    console.log(`      GPU vs CPU: ${result.vertices} vertices, ${result.frames} frames: max difference ${result.maxDifference.toExponential(2)} m, max move ${(result.maxMove * 1000).toFixed(1)} mm`);
    assert.ok(result.maxMove > 0.02, `the cloth moved ${result.maxMove} m`);
    assert.ok(result.maxDifference < 1e-4, `max difference ${result.maxDifference} m`);

    // Size L: the pieces are made again in one undo step; undo and redo.
    await page.getByRole('radio', { name: 'L', exact: true }).click();
    await page.getByRole('button', { name: 'Edit' }).click();
    const undo = (await page.getByRole('menuitem', { name: /^Undo/ }).innerText()).split('\n')[0].trim();
    await page.keyboard.press('Escape');
    assert.equal(undo, 'Undo change design size');
    await page.keyboard.press('ControlOrMeta+z');
    await page.getByRole('radio', { name: 'M', exact: true }).and(page.locator('[aria-checked="true"]')).waitFor();
    await page.keyboard.press('ControlOrMeta+Shift+z');
    await page.getByRole('radio', { name: 'L', exact: true }).and(page.locator('[aria-checked="true"]')).waitFor();
    await waitForStatus(page, '6 pieces');
    // The cloth follows (v2 ticket 04): the larger T-shirt on the larger avatar, from its drape.
    await page.waitForFunction((n) => window.__toileSimulation.info().vertices > n, m.vertices, { timeout: 30_000 });
    const followed = await hook(page);
    console.log(`      after the size change: the cloth goes on from its drape (${followed.vertices} vertices, carried ${JSON.stringify(followed.carried)}), ${await state(page)}`);
    assert.ok(followed.carried, 'the cloth went on from its drape');
    const l = await toRest('size L', { apart: false });
    assert.ok(l.vertices > m.vertices, `size L has more vertices (${l.vertices}) than M (${m.vertices})`);
    await shot(page, 'design-t-shirt-l-rest');
    assert.deepEqual(problems, []);
    await context.close();
  });
}
