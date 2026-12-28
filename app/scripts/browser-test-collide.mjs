// Browser checks of ticket 46 (the cloth collides with itself and with its other pieces, pieces
// have layers), run by browser-test.mjs with its helpers. Two pieces on the front torso, the
// second on layer 1 over the middle of the first (the project made by the engine in node and
// opened with File > Open file): the GPU solver against the CPU reference with the contacts
// pushing (difference 0), and the cloth at rest; the layer in the inspector and in the pieces
// list's menu (one undo step each); the sample T-shirt with the collision on, the GPU against the
// CPU reference across its seams. The cloth worker's check is in browser-test-cpu.mjs.
import assert from 'node:assert/strict';
import { collidingSampleFile, facingFile, layersFile, openProjectFile } from './node-engine.mjs';

const mm = (m) => `${(m * 1000).toFixed(2)} mm`;

/**
 * The solver of the page (the GPU, or the cloth worker) against the CPU reference after 40 frames
 * with the cloth's contacts (ticket 46): 0 m, the cloth moved, contacts found, and more than
 * `touching` of them pushing in a frame. Also the worker's check (browser-test-cpu.mjs).
 */
export async function compareWithContacts(page, what, touching = 20, frames = 40) {
  const result = await page.evaluate((n) => window.__toileSimulation.compare(n), frames);
  console.log(
    `      ${what}: ${result.vertices} vertices, ${result.frames} frames: max difference ${result.maxDifference} m, max move ${mm(result.maxMove)}; ` +
      `contacts ${result.contacts.found} found, ${result.contacts.touching} pushing (the most in a frame)`,
  );
  assert.ok(result.contacts.found > 0, `${result.contacts.found} contacts found`);
  assert.ok(result.contacts.touching > touching, `${result.contacts.touching} contacts pushed`);
  assert.ok(result.maxMove > 0.005, `the cloth moved ${result.maxMove} m`);
  assert.equal(result.maxDifference, 0, `max difference ${result.maxDifference} m`);
  return result;
}

export async function collideChecks(h) {
  const { check, openDrawing, waitForStatus, shot, axe, undoLabel, waitForCanvasData } = h;
  const CANVAS = 'canvas[aria-label="3D view canvas"]';
  const waitForState = (page, value, timeout = 30_000) => waitForCanvasData(page, 'simulation', value, timeout);

  async function openLayers() {
    const opened = await openDrawing({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
    const { page } = opened;
    await waitForCanvasData(page, 'avatar', 'ready', 15_000);
    await openProjectFile(page, await layersFile(), 'layers.toile');
    await waitForStatus(page, '2 pieces');
    await waitForCanvasData(page, 'placed', '2');
    return opened;
  }

  await check('self-collision (ticket 46): a piece on layer 1 over another on the front torso: the GPU matches the CPU reference with the contacts pushing (0 m); the cloth rests, nothing inside the body', async () => {
    const { context, page, problems } = await openLayers();
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    await waitForState(page, 'running');
    await compareWithContacts(page, 'GPU vs CPU');
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    await waitForState(page, 'rest', 300_000);
    const info = await page.evaluate(() => window.__toileSimulation.info());
    const against = await page.evaluate(() => window.__toileSimulation.contact());
    console.log(`      at rest after ${info.frames} frames; nearest to the body ${mm(against.body)}`);
    assert.ok(info.frames < 900, `${info.frames} frames`);
    assert.ok(against.body > 0, `a vertex is ${mm(-against.body)} inside the body`);
    await page.locator(CANVAS).focus();
    await page.keyboard.press('1');
    await shot(page, 'collide-layers-rest');
    assert.deepEqual(problems, []);
    await context.close();
  });

  // A piece laid over the piece it is sewn to drapes in two stages (v2 ticket 47, stage.rs):
  // 200 frames take in the stage, the pass that lays it and the contacts after it.
  await check('facing (ticket 47): the sample bodice with a neck facing on layer 1: the GPU matches the CPU reference through the stage (0 m); the cloth rests with the seams closed', async () => {
    const { context, page, problems } = await openDrawing({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
    await waitForCanvasData(page, 'avatar', 'ready', 15_000);
    await openProjectFile(page, await facingFile(), 'facing.toile');
    await waitForStatus(page, '3 pieces');
    await waitForCanvasData(page, 'placed', '3');
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    await waitForState(page, 'running');
    await compareWithContacts(page, 'GPU vs CPU', 20, 200);
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    await waitForState(page, 'rest', 300_000);
    const info = await page.evaluate(() => window.__toileSimulation.info());
    const against = await page.evaluate(() => window.__toileSimulation.contact());
    console.log(`      at rest after ${info.frames} frames; nearest to the body ${mm(against.body)}`);
    assert.ok(info.frames > 150 && info.frames < 900, `${info.frames} frames`);
    assert.ok(against.body > 0, `a vertex is ${mm(-against.body)} inside the body`);
    await page.locator(CANVAS).focus();
    await page.keyboard.press('1');
    await shot(page, 'facing-rest');
    assert.deepEqual(problems, []);
    await context.close();
  });

  // The sample T-shirt: the sample bodice does not come near itself while it is sewn (nothing of
  // it pushes on the body of v2 ticket 40), so it would prove nothing about the contacts.
  await check('self-collision (ticket 46): the sample T-shirt with the cloth collision on: the GPU matches the CPU reference across its seams (0 m)', async () => {
    const { context, page, problems } = await openDrawing({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
    await waitForCanvasData(page, 'avatar', 'ready', 15_000);
    await openProjectFile(page, await collidingSampleFile('t-shirt'), 't-shirt.toile');
    await page.waitForFunction((sel) => Number(document.querySelector(sel)?.dataset.placed) >= 2, CANVAS, { timeout: 30_000 });
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    await waitForState(page, 'running');
    await compareWithContacts(page, 'GPU vs CPU');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('layers (ticket 46): the inspector and the pieces list menu put pieces on a layer, one undo step each; a layer change goes on from the cloth; so does the Simulation menu\'s cloth collision', async () => {
    const { context, page, problems } = await openLayers();
    const field = page.getByRole('spinbutton', { name: 'Layer of the piece in the cloth', exact: true });
    const row = (n) => page.getByRole('treeitem', { name: new RegExp(`^Piece ${n}`) });
    /** The layer of each piece, from the inspector. */
    async function layers() {
      const values = [];
      for (const n of [1, 2]) {
        await row(n).click();
        values.push(Number(await field.inputValue()));
      }
      return values;
    }
    assert.deepEqual(await layers(), [0, 1]);
    // The inspector: the first piece on layer 3, one undo step.
    await row(1).click();
    await field.fill('3');
    await page.keyboard.press('Enter');
    assert.equal(await undoLabel(page), 'Undo change layer');
    assert.deepEqual(await layers(), [3, 1]);
    // The pieces list's menu: Layer, Layer 2 (the current layer has the check mark).
    await row(1).click({ button: 'right' });
    await page.getByRole('menuitem', { name: 'Layer', exact: true }).click();
    assert.equal(await page.getByRole('menuitemcheckbox', { name: 'Layer 3', exact: true }).getAttribute('aria-checked'), 'true');
    await axe(page, 'the layer submenu of the pieces list');
    await shot(page, 'collide-layer-menu');
    await page.getByRole('menuitemcheckbox', { name: 'Layer 2', exact: true }).click();
    await page.getByRole('menu').first().waitFor({ state: 'detached' });
    await page.waitForFunction(() => getComputedStyle(document.body).pointerEvents !== 'none');
    assert.equal(await undoLabel(page), 'Undo change layer');
    assert.deepEqual(await layers(), [2, 1]);
    // While the cloth simulates, a layer change goes on from the cloth's state (ticket 30's path).
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    await waitForState(page, 'running');
    await page.waitForFunction(() => window.__toileSimulation.info().frames > 30, null, { timeout: 60_000 });
    const before = await page.evaluate(() => window.__toileSimulation.info().builds);
    await row(1).click();
    await field.fill('0');
    await page.keyboard.press('Enter');
    await page.waitForFunction((n) => window.__toileSimulation.info().builds > n, before, { timeout: 60_000 });
    const after = await page.evaluate(() => window.__toileSimulation.info());
    assert.ok(after.carried, 'the cloth went on from its state');
    assert.deepEqual(await layers(), [0, 1]);
    // The Simulation menu: the cloth collision is on (the file turns it on; off by default, with
    // a hint that the layers need it); off is one undo step, and the cloth goes on from its state
    // without it. The inspector's layer field then says that the layers have no effect.
    const note = page.getByText('While Collide cloth with cloth (Simulation menu) is off, a higher layer only stays a little farther from the body.');
    assert.equal(await note.count(), 0);
    await page.getByRole('button', { name: 'Simulation', exact: true }).click();
    const collide = page.getByRole('menuitemcheckbox', { name: 'Collide cloth with cloth', exact: true });
    assert.equal(await collide.getAttribute('aria-checked'), 'true');
    assert.equal(await collide.getAttribute('aria-describedby').then((id) => page.locator(`[id="${id}"]`).textContent()), 'The layers push on each other only when this is on.');
    await axe(page, 'the Simulation menu');
    await collide.click();
    await page.getByRole('menu').first().waitFor({ state: 'detached' });
    await page.waitForFunction(() => getComputedStyle(document.body).pointerEvents !== 'none');
    assert.equal(await undoLabel(page), 'Undo change cloth collision');
    await page.waitForFunction((n) => window.__toileSimulation.info().builds > n, after.builds, { timeout: 60_000 });
    assert.ok((await page.evaluate(() => window.__toileSimulation.info())).carried, 'the cloth went on from its state');
    await page.getByRole('button', { name: 'Simulation', exact: true }).click();
    assert.equal(await collide.getAttribute('aria-checked'), 'false');
    await page.keyboard.press('Escape');
    await note.waitFor();
    assert.deepEqual(problems, []);
    await context.close();
  });
}
