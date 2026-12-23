// Browser checks of ticket 44 (the mannequin's measurements), run by browser-test.mjs with its
// helpers. The Avatar section of the inspector (no piece selected) has the four measurements; the
// 3D canvas shows the measurements of its avatar in data-mannequin once the avatar worker made
// it. ViewportCanvas.avatarState() (a test hook through window.__toileAvatar) gives the canvas's
// avatar: its girths on the field, its placement points and the middle of each placed piece.
// largerAvatarWhileSimulating is the same check on the GPU (here) and on the CPU
// (browser-test-cpu.mjs).
import assert from 'node:assert/strict';
import { openSample } from './browser-test-window.mjs';

const RECT = [[-80, -60], [80, -60], [80, 60], [-80, 60]];
const CANVAS_3D = 'canvas[aria-label="3D view canvas"]';
const mm = (m) => `${(m * 1000).toFixed(2)} mm`;

/**
 * The sample bodice simulating on the default avatar (on `page`, open), then a larger avatar:
 * the canvas gets the new avatar and its field at once, and the cloth is built again on it. It
 * starts outside the new body, its solver equals the CPU reference (0 m: on the CPU path, the
 * cloth worker has the new field), and it rests with no vertex inside and the seams closed.
 * The measurements are larger than the default but keep ease for the bodice (cut for an 88 cm
 * bust): on 104 cm it is tight and its seams stay about 1 mm open under the pull.
 */
export async function largerAvatarWhileSimulating(page, { setField, waitForCanvasData }) {
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: 'Simulate', exact: true }).click();
  await waitForCanvasData(page, 'simulation', 'running', 60_000);
  await page.waitForFunction(() => window.__toileSimulation.info().frames >= 20, null, { timeout: 120_000 });
  const before = await page.evaluate(() => window.__toileSimulation.info());
  await setField(page, 'Avatar height', 178);
  await setField(page, 'Avatar bust', 92);
  await setField(page, 'Avatar hip', 100);
  await waitForCanvasData(page, 'mannequin', '178,92,70,100', 120_000);
  await page.waitForFunction((builds) => window.__toileSimulation.info().builds > builds, before.builds, { timeout: 30_000 });
  const timing = await page.evaluate(() => window.__toileAvatar.times());
  const built = await page.evaluate(() => window.__toileSimulation.contact());
  assert.ok(built.body > 0, `a vertex starts ${mm(-built.body)} inside the new body`);
  const compared = await page.evaluate(() => window.__toileSimulation.compare(40));
  assert.equal(compared.maxDifference, 0, 'the solver against the CPU reference on the new body');
  await page.getByRole('button', { name: 'Simulate', exact: true }).click();
  await waitForCanvasData(page, 'simulation', 'rest', 400_000);
  const info = await page.evaluate(() => window.__toileSimulation.info());
  const seams = await page.evaluate(() => window.__toileSimulation.seams());
  const contact = await page.evaluate(() => window.__toileSimulation.contact());
  console.log(
    `      avatar worker: shape and points ${timing.shape.toFixed(0)} ms, mesh ${timing.mesh.toFixed(0)} ms, collision field ${timing.field === null ? '–' : timing.field.toFixed(0)} ms; ` +
      `against the CPU reference after 40 frames ${compared.maxDifference} m; at rest after ${info.frames} frames; seam gap ${mm(seams.maxGap)}; nearest to the body ${mm(contact.body)}, ${contact.touching} vertices touch`,
  );
  assert.ok(seams.maxGap < 1e-3, `a seam is ${mm(seams.maxGap)} open`);
  assert.ok(contact.touching >= 10, `${contact.touching} vertices touch the body`);
  assert.ok(contact.body > 0, `a vertex is ${mm(-contact.body)} inside the body`);
}

export async function mannequinChecks(h) {
  const { check, openDrawing, drawPiece, waitForStatus, afterFrames, shot, axe, waitForSaved, setField, undoLabel, waitForCanvasData } = h;

  const shown = (page) => page.evaluate((sel) => document.querySelector(sel)?.dataset.mannequin, CANVAS_3D);
  async function waitForMannequin(page, key) {
    await waitForCanvasData(page, 'mannequin', key, 60_000);
    await afterFrames(page);
  }
  const state = (page) => page.evaluate(() => window.__toileAvatar.state());
  const times = (page) => page.evaluate(() => window.__toileAvatar.times());
  const point = (s, key) => s.points.find((p) => p.key === key);
  const moved = (a, b) => Math.hypot(a.x - b.x, a.y - b.y, a.z - b.z);

  await check('Avatar measurements (ticket 44): each measurement changes the avatar, its placement points and the placed piece; undo, redo; a reload keeps them', async () => {
    const { context, page, problems } = await openDrawing();
    await drawPiece(page, RECT);
    await waitForStatus(page, '1 piece');
    await page.keyboard.press('v');
    await waitForCanvasData(page, 'avatar', 'ready', 15_000);
    assert.equal(await shown(page), '175,88,70,96', 'the default avatar');
    const inspector = page.getByRole('complementary');
    // With the piece selected, the Avatar section does not show; place the piece on the front torso.
    assert.equal(await inspector.getByRole('heading', { name: 'Avatar', exact: true }).count(), 0);
    await inspector.getByRole('button', { name: 'Place on avatar' }).click();
    await waitForCanvasData(page, 'placed', '1', 20_000);
    await page.keyboard.press('Escape');
    await inspector.getByRole('heading', { name: 'Avatar', exact: true }).waitFor();
    // Show the placement points: their markers move with the avatar.
    await page.getByRole('region', { name: '3D view' }).getByRole('button', { name: 'Show placement points' }).click();
    await page.locator('[data-point="torso-front"]').waitFor();
    await axe(page, 'avatar measurements');
    await shot(page, 'mannequin-default');
    const first = await state(page);
    assert.deepEqual(first.mannequin, { kind: 'female', height: 175, bust: 88, waist: 70, hip: 96, neck: 39.4, shoulder: 35.6, backLength: 44.5, armLength: 59.1, underBust: 75.9, upperArm: 26.1, thigh: 50.8, crotchHeight: 70.6 });
    // Turn the camera a little: then it stays where it is when the avatar changes (until Reset
    // camera, it frames each new avatar, so a taller one looks the same on the screen).
    await page.locator(CANVAS_3D).focus();
    await page.keyboard.press('ArrowLeft');
    await afterFrames(page);
    const marker = async () => page.locator('[data-point="torso-front"]').boundingBox();
    const firstMarker = await marker();

    // Height: every point and the placed piece go up; the marker moves on the screen.
    await setField(page, 'Avatar height', 190);
    await waitForMannequin(page, '190,88,70,96');
    assert.equal(await undoLabel(page), 'Undo change avatar measurements');
    const taller = await state(page);
    for (const p of first.points) {
      assert.ok(point(taller, p.key).y > p.y + 0.01, `${p.key} goes up: ${p.y} → ${point(taller, p.key).y}`);
    }
    assert.ok(taller.placed[0].y > first.placed[0].y + 0.05, `the placed piece goes up: ${mm(taller.placed[0].y - first.placed[0].y)}`);
    const tallerMarker = await marker();
    assert.ok(firstMarker.y - tallerMarker.y > 15, `the marker moves up: ${firstMarker.y} → ${tallerMarker.y}`);
    // The girths stay (the shape is the taller body of the same girths).
    for (const [name, value] of Object.entries({ bust: 88, waist: 70, hip: 96 })) {
      assert.ok(Math.abs(taller.girths[name] - value) < 0.2, `${name} ${taller.girths[name]} cm`);
    }
    const timing = await times(page);
    console.log(`      avatar worker: shape and points ${timing.shape.toFixed(0)} ms, mesh ${timing.mesh.toFixed(0)} ms`);

    // Bust, waist, hip: the girths on the canvas's avatar are the values set; the front torso point moves out with the bust, the hips point with the hip.
    await setField(page, 'Avatar bust', 110);
    await waitForMannequin(page, '190,110,70,96');
    const bust = await state(page);
    assert.ok(point(bust, 'torso-front').z > point(taller, 'torso-front').z + 0.02, `the front torso point moves out: ${mm(point(bust, 'torso-front').z - point(taller, 'torso-front').z)}`);
    assert.ok(bust.placed[0].z > taller.placed[0].z + 0.02, 'the placed piece moves out with it');
    await setField(page, 'Avatar waist', 92);
    await waitForMannequin(page, '190,110,92,96');
    await setField(page, 'Avatar hip', 120);
    await waitForMannequin(page, '190,110,92,120');
    const all = await state(page);
    for (const [name, value] of Object.entries({ bust: 110, waist: 92, hip: 120 })) {
      assert.ok(Math.abs(all.girths[name] - value) < 0.2, `${name} ${all.girths[name]} cm`);
    }
    assert.ok(point(all, 'hips-front').z > point(bust, 'hips-front').z + 0.02, 'the front hips point moves out with the hip');
    await shot(page, 'mannequin-larger');

    // Undo goes back one measurement at a time; redo forward.
    const undo = page.getByRole('button', { name: 'Undo', exact: true });
    await undo.click();
    await waitForMannequin(page, '190,110,92,96');
    await undo.click();
    await waitForMannequin(page, '190,110,70,96');
    assert.equal(await page.getByRole('spinbutton', { name: 'Avatar waist', exact: true }).inputValue(), '70.0');
    await page.getByRole('button', { name: 'Redo', exact: true }).click();
    await waitForMannequin(page, '190,110,92,96');
    await page.getByRole('button', { name: 'Redo', exact: true }).click();
    await waitForMannequin(page, '190,110,92,120');

    // A reload keeps the measurements (the project file has them).
    await waitForSaved(page);
    await page.reload();
    await waitForStatus(page, '1 piece');
    await waitForMannequin(page, '190,110,92,120');
    assert.equal(await page.getByRole('spinbutton', { name: 'Avatar hip', exact: true }).inputValue(), '120.0');
    assert.deepEqual((await state(page)).placed.length, 1);

    // Reset measurements: the default avatar again (the bundled file, no worker), as one undo step.
    await page.getByRole('complementary').getByRole('button', { name: 'Reset measurements' }).click();
    await waitForMannequin(page, '175,88,70,96');
    const reset = await state(page);
    assert.ok(moved(point(reset, 'torso-front'), point(first, 'torso-front')) < 1e-6, 'the default points again');
    assert.equal(await undoLabel(page), 'Undo change avatar measurements');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('the sample bodice simulates to rest on a larger avatar (ticket 44), rebuilt on the new body when the measurements change, no vertex inside', async () => {
    // Device pixel ratio 1: SwiftShader draws the 3D view on the CPU, 4 × fewer pixels is faster.
    const { context, page, problems } = await openDrawing({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
    await waitForCanvasData(page, 'avatar', 'ready', 15_000);
    await openSample(page);
    await waitForCanvasData(page, 'placed', '2', 30_000);
    await largerAvatarWhileSimulating(page, h);
    await page.locator(CANVAS_3D).focus();
    await page.keyboard.press('1');
    await afterFrames(page);
    await shot(page, 'mannequin-sample-rest');
    assert.deepEqual(problems, []);
    await context.close();
  });
}
