// Browser check of v2 ticket 25, run by browser-test.mjs with its helpers: the turned hem of the
// sleeves of a shirt and a T-shirt and of the A-line skirt (each at rest with its seams closed, the
// GPU as the CPU reference) and the fold angle of a seam in the inspector.
import assert from 'node:assert/strict';
import { showInspector } from './browser-test-window.mjs';

const CANVAS_3D = 'canvas[data-simulation]';
const CANVAS_2D = 'canvas[data-scale]';

export async function turnedChecks(h) {
  const { check, openPlain, url, shot, axe, setField, undoLabel, afterFrames } = h;

  async function open(template) {
    const opened = await openPlain(undefined, { person: !!process.env.SCREENSHOTS, viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 });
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
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.person === 'shown', CANVAS_3D, { timeout: 120_000 });
    await page.addStyleTag({ content: '.tl-toast { display: none !important }' });
    const save = async (side) => {
      await afterFrames(page);
      await canvas.screenshot({ path: `${process.env.SCREENSHOTS}/${name}-${side}.png` });
    };
    await canvas.focus();
    await page.keyboard.press('Escape');
    for (const [key, side] of [['3', 'side'], ['2', 'back'], ['1', 'front']]) {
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

  await check('v2 ticket 25: the turned hems of the sleeves of a shirt and a T-shirt and of a skirt rest with their seams closed (GPU as CPU); a seam takes a fold angle; axe', async () => {
    for (const [template, id, name, y] of [
      ['shirt', 'sleeve-turned', 'shirt-sleeve', 0.3],
      ['tshirt', 'sleeve-turned', 'sleeve', 0.3],
      ['a-line-skirt', 'hem-turned-skirt', 'skirt', 0.7],
    ]) {
      const { context, page, problems } = await open(template);
      await detail(page, id);
      await rest(page, name);
      // The pictures first: the comparison starts the cloth again.
      await looks(page, `v2t25-${name}`, y);
      await gpuAgainstCpu(page, name);
      await axe(page, name);
      if (name === 'shirt-sleeve') {
        await button(page, 'Advanced').click();
        await page.getByRole('menuitem', { name: 'Edit pattern' }).click();
        await showInspector(page);
        const row = page.getByTestId('seam-row').first();
        await row.focus();
        await page.keyboard.press(' ');
        const field = page.getByRole('spinbutton', { name: 'Fold angle', exact: true });
        await field.fill('180');
        await page.keyboard.press('Enter');
        assert.equal(await undoLabel(page), 'Undo fold seam');
        await axe(page, 'the fold angle of a seam');
        await shot(page, 'v2t25-seam-fold');
        await field.blur();
        await page.keyboard.press('ControlOrMeta+z');
        assert.equal(await field.inputValue(), '0.0');
      }
      assert.deepEqual(problems, []);
      await context.close();
    }
  });
}
