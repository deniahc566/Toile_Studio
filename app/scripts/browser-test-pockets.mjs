// Browser checks of v2 ticket 26, run by browser-test.mjs with its helpers: the chest and patch
// pockets are cloth sewn onto a line of the front, they lie on it (GPU as the CPU reference), and
// a traced neck facing lies inside the T-shirt.
import assert from 'node:assert/strict';
import { CHECKER } from './browser-test-look.mjs';
import { addFabric, showInspector } from './browser-test-window.mjs';

const CANVAS_3D = 'canvas[data-simulation]';
const CANVAS_2D = 'canvas[data-scale]';

export async function pocketChecks(h) {
  const { check, openPlain, url, openDrawing, drawPiece, waitForStatus, canvasInfo, pageXY, shot, axe, setField, undoLabel, afterFrames } = h;

  async function open(template) {
    const opened = await openPlain(undefined, { viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 });
    const { page } = opened;
    await page.goto(url);
    await page.waitForFunction((id) => !document.querySelector('[data-testid="splash"]') && document.querySelector(`[data-template="${id}"]`)?.disabled === false, template, { timeout: 30_000 });
    await page.locator(`[data-template="${template}"]`).click();
    await page.getByTestId('studio').waitFor();
    await rest(page);
    return opened;
  }
  const button = (page, name) => page.getByRole('button', { name, exact: true });
  const info = (page) => page.evaluate(() => window.__toileSimulation.info());

  /** Waits for rest with every seam closed. */
  async function rest(page, label) {
    // A change pauses the cloth a moment after it: run it each time it is paused.
    await page.waitForTimeout(2000);
    const deadline = Date.now() + 600_000;
    let gap = 1;
    for (;;) {
      const state = await page.evaluate((sel) => document.querySelector(sel)?.dataset.simulation, CANVAS_3D);
      // Just after a change the state can still be that of the cloth before it.
      if (state === 'rest') gap = (await page.evaluate(() => window.__toileSimulation.seams())).maxGap;
      if (state === 'rest' && gap < 1e-3) break;
      assert.ok(Date.now() < deadline, `${label}: the cloth is ${state}, a seam ${gap} m open`);
      if (state === 'paused' || state === 'off') {
        await page.locator(CANVAS_3D).focus();
        await page.keyboard.press('Shift+Space');
      }
      await page.waitForTimeout(2000);
    }
    if (!label) return;
    const { pieces, vertices, frames } = await info(page);
    console.log(`      ${label}: ${pieces} pieces, ${vertices} vertices, at rest after ${frames} frames, seam gap max ${(gap * 1000).toFixed(2)} mm`);
  }

  async function gpuAgainstCpu(page, label) {
    const result = await page.evaluate(() => window.__toileSimulation.compare(40));
    console.log(`      ${label}: GPU vs CPU over ${result.frames} frames, ${result.vertices} vertices: max difference ${result.maxDifference.toExponential(2)} m`);
    assert.ok(result.maxDifference < 1e-4, `max difference ${result.maxDifference} m`);
  }

  async function detail(page, id) {
    await page.getByRole('toolbar', { name: 'Library' }).getByRole('radio', { name: 'Details' }).click();
    const card = page.locator(`.library .panel [data-detail="${id}"]`);
    await card.waitFor();
    const { builds } = await info(page);
    await card.click();
    await page.waitForFunction((n) => window.__toileSimulation.info().builds > n, builds, { timeout: 120_000 });
    await page.getByRole('toolbar', { name: 'Library' }).getByRole('radio', { name: 'Details' }).click();
  }

  /** Front and side of the garment, and a close view at the height `y` (0 the top) of the view. */
  async function looks(page, name, y, x = 0.5) {
    if (!process.env.SCREENSHOTS) return;
    const canvas = page.locator(CANVAS_3D);
    const save = async (side) => {
      await afterFrames(page);
      await canvas.screenshot({ path: `${process.env.SCREENSHOTS}/${name}-${side}.png` });
    };
    await canvas.focus();
    await page.keyboard.press('Escape');
    for (const [key, side] of [['3', 'side'], ['1', 'front']]) {
      await canvas.focus();
      await page.keyboard.press('0');
      await page.keyboard.press(key);
      await save(side);
    }
    const box = await canvas.boundingBox();
    await page.mouse.move(box.x + box.width * x, box.y + box.height * y);
    for (let i = 0; i < 40 && Number(await canvas.getAttribute('data-distance')) >= 1.0; i++) {
      await page.mouse.wheel(0, -60);
      await afterFrames(page);
    }
    await page.mouse.move(0, 0);
    await save('near');
    await canvas.focus();
    await page.keyboard.press('0');
  }

  async function size(page, name) {
    const { builds } = await info(page);
    await page.locator('.toolbar').getByRole('radio', { name, exact: true }).click();
    await page.waitForFunction((n) => window.__toileSimulation.info().builds > n, builds, { timeout: 120_000 });
  }

  /** The pattern editor, all pieces in the view. */
  async function editPattern(page) {
    await button(page, 'Advanced').click();
    await page.getByRole('menuitem', { name: 'Edit pattern' }).click();
    await page.waitForFunction((sel) => Number(document.querySelector(sel)?.dataset.scale) > 0, CANVAS_2D);
    await page.keyboard.press('Escape');
    await page.keyboard.press('Shift+1');
    await afterFrames(page);
  }

  /** Every piece gets a library fabric. */
  async function fabric(page, name) {
    await editPattern(page);
    const box = await page.locator(CANVAS_2D).boundingBox();
    await page.mouse.move(box.x + 4, box.y + 4);
    await page.mouse.down();
    await page.mouse.move(box.x + box.width - 4, box.y + box.height - 4, { steps: 5 });
    await page.mouse.up();
    await showInspector(page);
    const { builds } = await info(page);
    await addFabric(page, name);
    await page.waitForFunction((n) => window.__toileSimulation.info().builds > n, builds, { timeout: 120_000 });
  }

  await check('v2 ticket 26: a chest pocket on the T-shirt is cloth: at S and XL, in a soft and a stiff fabric, it rests on the front with its seam closed, and the GPU matches the CPU', async () => {
    const { context, page, problems } = await open('tshirt');
    await detail(page, 'pocket-chest-t-shirt');
    await rest(page, 'T-shirt M with a chest pocket');
    assert.equal((await info(page)).pieces, 7);
    await looks(page, 'v2t26-tshirt-m', 0.3, 0.55);
    for (const chosen of ['S', 'XL']) {
      await size(page, chosen);
      await rest(page, `T-shirt ${chosen}`);
      await looks(page, `v2t26-tshirt-${chosen.toLowerCase()}`, 0.3, 0.55);
    }
    await fabric(page, 'Denim');
    await rest(page, 'T-shirt XL in denim');
    await looks(page, 'v2t26-tshirt-denim', 0.3, 0.55);
    await shot(page, 'v2t26-tshirt-pattern');
    await axe(page, 'T-shirt pattern with a sewn pocket');
    // Its own fabric and print: only the pocket changes (the check of the look is by eye).
    await page.getByRole('treeitem', { name: /^Chest pocket/ }).click();
    await showInspector(page);
    let { builds } = await info(page);
    await addFabric(page, 'Linen');
    await page.waitForFunction((n) => window.__toileSimulation.info().builds > n, builds, { timeout: 120_000 });
    const chooser = page.waitForEvent('filechooser');
    await page.getByRole('button', { name: 'Upload print', exact: true }).click();
    await (await chooser).setFiles({ name: 'checker.png', mimeType: 'image/png', buffer: CHECKER() });
    await page.getByRole('button', { name: 'Upload print', exact: true }).waitFor();
    await rest(page, 'T-shirt XL, the pocket with a print');
    await looks(page, 'v2t26-tshirt-print', 0.3, 0.55);
    // Last: the comparison puts the cloth back at its start.
    await gpuAgainstCpu(page, 'T-shirt XL');
    assert.deepEqual(problems.filter((p) => !p.startsWith('console warning')), []);
    await context.close();
  });

  await check('v2 ticket 26: the chest pocket of the shirt and the patch pockets of the skirt and the dress rest on the avatar with their seams closed', async () => {
    for (const [template, id, pieces, name, y, x] of [
      ['shirt', 'pocket-chest-shirt', null, 'v2t26-shirt', 0.3, 0.56],
      ['a-line-skirt', 'pocket-patch-skirt', 8, 'v2t26-skirt', 0.45, 0.5],
      ['shift-dress', 'pocket-patch-dress', 8, 'v2t26-dress', 0.55, 0.5],
    ]) {
      const { context, page, problems } = await open(template);
      await detail(page, id);
      await rest(page, template);
      if (pieces) assert.equal((await info(page)).pieces, pieces);
      await looks(page, name, y, x);
      for (const chosen of ['S', 'XL']) {
        await size(page, chosen);
        await rest(page, `${template} ${chosen}`);
        await looks(page, `${name}-${chosen.toLowerCase()}`, y, x);
      }
      assert.deepEqual(problems.filter((p) => !p.startsWith('console warning')), []);
      await context.close();
    }
  });

  await check('v2 ticket 26: the Sew tool sews an edge onto a line inside another piece, and onto a part of it; the seam list and Flip; touch', async () => {
    const LEFT = [[-110, 0], [-10, 0], [-10, 60], [-110, 60]];
    const RIGHT = [[20, 0], [110, 0], [110, 70], [20, 60]];
    for (const touch of [false, true]) {
      const { context, page, problems } = await openDrawing({ viewport: { width: 1280, height: 820 }, deviceScaleFactor: 1, hasTouch: touch });
      await drawPiece(page, LEFT);
      await drawPiece(page, RIGHT);
      await waitForStatus(page, '2 pieces');
      await page.keyboard.press('i');
      const info = await canvasInfo(page);
      for (const at of [[60, 10], [60, 30]]) await page.mouse.click(...pageXY(info, at));
      await page.mouse.dblclick(...pageXY(info, [60, 50]));
      await page.getByTestId('draw-hint').getByText(/start an internal line/).waitFor();
      await page.keyboard.press('s');
      const press = async (at) => {
        await afterFrames(page);
        if (touch) await page.touchscreen.tap(...pageXY(await canvasInfo(page), at));
        else await page.mouse.click(...pageXY(await canvasInfo(page), at));
        await afterFrames(page);
      };
      const rows = page.getByTestId('seam-row');
      const lengths = () => rows.getByTestId('seam-lengths').allInnerTexts();
      // The whole line: its first segment, then the next one, then the edge of 60 mm.
      await press([60, 20]);
      await press([60, 40]);
      assert.match(await page.getByTestId('sew-hint').innerText(), /2 edges/);
      await press([-10, 30]);
      await rows.first().waitFor();
      assert.deepEqual((await lengths()).map((t) => t.replace(/\s+/g, ' ')), ['40.0 mm · 60.0 mm']);
      assert.equal(await undoLabel(page), 'Undo sew edges');
      await shot(page, touch ? 'v2t26-sew-touch' : 'v2t26-sew-line');
      await rows.first().click();
      await page.getByRole('button', { name: /^Flip/ }).click();
      assert.match(await undoLabel(page), /Undo flip/i);
      await axe(page, 'a seam onto an inner line');
      await page.keyboard.press('ControlOrMeta+z');
      await page.keyboard.press('ControlOrMeta+z');
      await rows.first().waitFor({ state: 'detached' });
      // A part of the line, point by point.
      await page.keyboard.press('s');
      for (const at of [[60, 30], [60, 10], [-10, 0], [-10, 60]]) await press(at);
      await rows.first().waitFor();
      assert.deepEqual((await lengths()).map((t) => t.replace(/\s+/g, ' ')), ['20.0 mm · 60.0 mm']);
      assert.deepEqual(problems.filter((p) => !p.startsWith('console warning')), []);
      await context.close();
    }
  });

  await check('v2 ticket 26: a neck facing traced from the T-shirt front is put inside the shirt and stays there', async () => {
    const { context, page, problems } = await open('tshirt');
    await looks(page, 'v2t26-facing-before', 0.2);
    await editPattern(page);
    await page.mouse.click(...pageXY(await canvasInfo(page), [885, 52]));
    await button(page, 'Trace a new piece').click();
    await page.getByRole('list', { name: 'Chosen lines' }).getByRole('button').first().waitFor();
    await setField(page, 'Band width', 50);
    const { builds } = await info(page);
    await button(page, 'Apply').click();
    const dialog = page.getByRole('alertdialog');
    if (await dialog.waitFor({ timeout: 3000 }).then(() => true, () => false)) await dialog.getByRole('button').last().click();
    await page.waitForFunction((n) => window.__toileSimulation.info().builds > n, builds, { timeout: 120_000 });
    assert.equal(await button(page, 'Remove from avatar').count(), 1, 'the facing has a place on the body');
    await rest(page, 'T-shirt with a neck facing');
    assert.equal((await info(page)).pieces, 7);
    await looks(page, 'v2t26-facing', 0.2);
    await gpuAgainstCpu(page, 'facing');
    assert.deepEqual(problems.filter((p) => !p.startsWith('console warning')), []);
    await context.close();
  });
}
