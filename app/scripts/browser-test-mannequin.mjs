// Browser checks of ticket 44 (the mannequin's measurements), run by browser-test.mjs with its
// helpers. The Avatar section of the inspector (no piece selected) has the four measurements; the
// 3D canvas shows the measurements of its avatar in data-mannequin once the avatar worker made
// it. ViewportCanvas.avatarState() (a test hook through window.__toileView) gives the canvas's
// avatar: its girths on the field, its placement points and the middle of each placed piece.
import assert from 'node:assert/strict';

const RECT = [[-80, -60], [80, -60], [80, 60], [-80, 60]];
const CANVAS_3D = 'canvas[aria-label="3D view canvas"]';

export async function mannequinChecks(h) {
  const { check, openDrawing, drawPiece, waitForStatus, afterFrames, shot, axe, waitForSaved } = h;

  const shown = (page) => page.evaluate((sel) => document.querySelector(sel)?.dataset.mannequin, CANVAS_3D);
  async function waitForMannequin(page, key, timeout = 60_000) {
    await page.waitForFunction(([sel, value]) => document.querySelector(sel)?.dataset.mannequin === value, [CANVAS_3D, key], { timeout });
    await afterFrames(page);
  }
  const state = (page) => page.evaluate(() => window.__toileAvatar.state());
  const times = (page) => page.evaluate(() => window.__toileAvatar.times());
  const point = (s, key) => s.points.find((p) => p.key === key);
  const moved = (a, b) => Math.hypot(a.x - b.x, a.y - b.y, a.z - b.z);
  const mm = (m) => `${(m * 1000).toFixed(1)} mm`;

  /** Types a value in an inspector field (Enter applies it). */
  async function setField(page, name, value) {
    const field = page.getByRole('spinbutton', { name, exact: true });
    await field.fill(String(value));
    await field.press('Enter');
  }

  const undoLabel = async (page) => {
    await page.getByRole('button', { name: 'Edit' }).click();
    const item = await page.getByRole('menuitem', { name: /^Undo/ }).innerText();
    await page.keyboard.press('Escape');
    await page.getByRole('menu').waitFor({ state: 'detached' });
    await page.waitForFunction(() => getComputedStyle(document.body).pointerEvents !== 'none');
    return item.split('\n')[0].trim();
  };

  await check('Avatar measurements (ticket 44): each measurement changes the avatar, its placement points and the placed piece; undo, redo; a reload keeps them', async () => {
    const { context, page, problems } = await openDrawing();
    await drawPiece(page, RECT);
    await waitForStatus(page, '1 piece');
    await page.keyboard.press('v');
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.avatar === 'ready', CANVAS_3D, { timeout: 15_000 });
    assert.equal(await shown(page), '175,88,70,96', 'the default avatar');
    const inspector = page.getByRole('complementary');
    // With the piece selected, the Avatar section does not show; place the piece on the front torso.
    assert.equal(await inspector.getByRole('heading', { name: 'Avatar', exact: true }).count(), 0);
    await inspector.getByRole('button', { name: 'Place on avatar' }).click();
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.placed === '1', CANVAS_3D, { timeout: 20_000 });
    await page.keyboard.press('Escape');
    await inspector.getByRole('heading', { name: 'Avatar', exact: true }).waitFor();
    // Show the placement points: their markers move with the avatar.
    await page.getByRole('region', { name: '3D view' }).getByRole('button', { name: 'Show placement points' }).click();
    await page.locator('[data-point="torso-front"]').waitFor();
    await axe(page, 'avatar measurements');
    await shot(page, 'mannequin-default');
    const first = await state(page);
    assert.deepEqual(first.mannequin, { height: 175, bust: 88, waist: 70, hip: 96 });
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
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.avatar === 'ready', CANVAS_3D, { timeout: 15_000 });
    await page.getByRole('button', { name: 'File' }).click();
    await page.getByRole('menuitem', { name: 'Open sample' }).click();
    await waitForStatus(page, '2 pieces');
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.placed === '2', CANVAS_3D, { timeout: 30_000 });
    await page.keyboard.press('Escape');
    // Simulate on the default avatar first.
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.simulation === 'running', CANVAS_3D, { timeout: 60_000 });
    await page.waitForFunction(() => window.__toileSimulation.info().frames >= 20, null, { timeout: 60_000 });
    const before = await page.evaluate(() => window.__toileSimulation.info());
    // A larger avatar while it simulates: the canvas gets the new avatar and its field at once,
    // and the cloth is built again on it.
    await setField(page, 'Avatar bust', 104);
    await setField(page, 'Avatar waist', 88);
    await setField(page, 'Avatar hip', 112);
    await waitForMannequin(page, '175,104,88,112', 120_000);
    await page.waitForFunction((builds) => window.__toileSimulation.info().builds > builds, before.builds, { timeout: 30_000 });
    const timing = await times(page);
    console.log(
      `      avatar worker: shape and points ${timing.shape.toFixed(0)} ms, mesh ${timing.mesh.toFixed(0)} ms, collision field ${timing.field === null ? '–' : timing.field.toFixed(0)} ms`,
    );
    const built = await page.evaluate(() => window.__toileSimulation.contact());
    assert.ok(built.body > 0, `a vertex starts ${mm(-built.body)} inside the new body`);
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.simulation === 'rest', CANVAS_3D, { timeout: 400_000 });
    const info = await page.evaluate(() => window.__toileSimulation.info());
    const seams = await page.evaluate(() => window.__toileSimulation.seams());
    const contact = await page.evaluate(() => window.__toileSimulation.contact());
    console.log(
      `      at rest after ${info.frames} frames on the larger avatar; seam gap max ${mm(seams.maxGap)}; nearest to the body ${mm(contact.body)}, ${contact.touching} vertices touch`,
    );
    // The bodice is cut for the default bust (88 cm): on 104 cm it is tight, and its seams hold
    // under the pull (about 1 mm open; on the default avatar under 0.3 mm).
    assert.ok(seams.maxGap < 1.5e-3, `a seam is ${mm(seams.maxGap)} open`);
    assert.ok(contact.touching >= 10, `${contact.touching} vertices touch the body`);
    assert.ok(contact.body > 0, `a vertex is ${mm(-contact.body)} inside the body`);
    await page.locator(CANVAS_3D).focus();
    await page.keyboard.press('1');
    await afterFrames(page);
    await shot(page, 'mannequin-sample-rest');
    assert.deepEqual(problems, []);
    await context.close();
  });
}
