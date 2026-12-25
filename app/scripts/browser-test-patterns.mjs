// Browser checks of v2 ticket 29, run by browser-test.mjs with its helpers: move a dart, slash and
// spread, princess seam on the shift dress.
import assert from 'node:assert/strict';

const CANVAS_3D = 'canvas[data-simulation]';
const CANVAS_2D = 'canvas[data-scale]';
/** Places on the shift dress pattern, mm: in the bust dart, on the front, the shoulder, the skirt front. */
const DART = [950, 258];
const FRONT = [900, 130];
const SHOULDER = [873, 20];
const SKIRT = [2080, 300];

export async function patternChangeChecks(h) {
  const { check, openPlain, url, waitForStatus, waitForSaved, canvasInfo, pageXY, shot, axe, setField, undoLabel, afterFrames } = h;

  async function openShift(options) {
    const opened = await openPlain(undefined, options);
    const { page } = opened;
    await page.goto(url);
    await page.waitForFunction(() => !document.querySelector('[data-testid="splash"]') && document.querySelector('[data-template="shift-dress"]')?.disabled === false, null, { timeout: 30_000 });
    await page.locator('[data-template="shift-dress"]').click();
    await page.getByTestId('studio').waitFor();
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.simulation === 'rest', CANVAS_3D, { timeout: 900_000 });
    await page.getByRole('button', { name: 'Advanced', exact: true }).click();
    await page.getByRole('menuitem', { name: 'Edit pattern' }).click();
    await page.waitForFunction((sel) => Number(document.querySelector(sel)?.dataset.scale) > 0, CANVAS_2D);
    await page.keyboard.press('Escape');
    await page.keyboard.press('Shift+1');
    await afterFrames(page);
    return opened;
  }

  /** Zooms the pattern to a place of it (Control and the wheel), so that a screenshot shows it. */
  async function zoomOn(page, at, scale = 0.9) {
    for (let i = 0; i < 40; i++) {
      await afterFrames(page);
      const info = await canvasInfo(page);
      if (info.scale >= scale) break;
      await page.mouse.move(...pageXY(info, at));
      await page.keyboard.down('Control');
      await page.mouse.wheel(0, -40);
      await page.keyboard.up('Control');
    }
  }
  const button = (page, name) => page.getByRole('button', { name, exact: true });
  /** A click (or a tap) at a place of the pattern. */
  async function press(page, at, tap = false) {
    await afterFrames(page);
    const point = pageXY(await canvasInfo(page), at);
    if (tap) await page.touchscreen.tap(...point);
    else await page.mouse.click(...point);
  }
  async function apply(page, name = 'Apply') {
    await button(page, name).click();
    const dialog = page.getByRole('alertdialog');
    if (await dialog.waitFor({ timeout: 3000 }).then(() => true, () => false)) await dialog.getByRole('button').last().click();
    await button(page, name).waitFor({ state: 'detached' });
  }

  async function rest(page) {
    // A change of the pattern pauses the cloth a moment after it: run it each time it is paused.
    await page.waitForTimeout(3000);
    const deadline = Date.now() + 300_000;
    for (;;) {
      const state = await page.evaluate((sel) => document.querySelector(sel)?.dataset.simulation, CANVAS_3D);
      if (state === 'rest') break;
      assert.ok(Date.now() < deadline, `the cloth is ${state}`);
      if (state === 'paused' || state === 'off') {
        await page.locator(CANVAS_3D).focus();
        await page.keyboard.press('Shift+Space');
      }
      await page.waitForTimeout(2000);
    }
    const seams = await page.evaluate(() => window.__toileSimulation.seams());
    console.log(`      seam gap max ${(seams.maxGap * 1000).toFixed(2)} mm`);
    assert.ok(seams.maxGap < 1.5e-3, `a seam is ${seams.maxGap} m open`);
  }
  async function looks(page, name) {
    const canvas = page.locator(CANVAS_3D);
    const save = async (side) => {
      await afterFrames(page);
      if (process.env.SCREENSHOTS) await canvas.screenshot({ path: `${process.env.SCREENSHOTS}/${name}-${side}.png` });
    };
    for (const [key, side] of [['3', 'side'], ['1', 'front']]) {
      await canvas.focus();
      await page.keyboard.press(key);
      await save(side);
    }
    const box = await canvas.boundingBox();
    await page.mouse.move(box.x + box.width / 2, box.y + box.height * 0.35);
    for (let i = 0; i < 40 && Number(await canvas.getAttribute('data-distance')) >= 1.4; i++) {
      await page.mouse.wheel(0, -60);
      await afterFrames(page);
    }
    await page.mouse.move(0, 0);
    await save('near');
    await canvas.focus();
    await page.keyboard.press('0');
  }

  await check('v2 ticket 29: move the bust dart to the shoulder, then slash and spread the skirt: preview, one undo step each, the garment rests closed; axe', async () => {
    const { context, page, problems } = await openShift({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 });
    await rest(page);
    await looks(page, 'v2t29-before');

    await zoomOn(page, [900, 210]);
    await press(page, DART);
    await button(page, 'Move this dart').click();
    assert.ok(await button(page, 'Apply').isDisabled(), 'no place yet');
    await press(page, SHOULDER);
    assert.ok(Number(await page.getByRole('spinbutton', { name: 'Distance along the outline, from its first point' }).inputValue()) > 10);
    await axe(page, 'move a dart');
    await shot(page, 'v2t29-dart-preview');
    await page.evaluate(() => (document.documentElement.dataset.theme = 'dark'));
    await page.waitForTimeout(500);
    await shot(page, 'v2t29-dart-preview-dark');
    await page.evaluate(() => (document.documentElement.dataset.theme = 'light'));
    await apply(page);
    assert.equal(await undoLabel(page), 'Undo move dart to a new place');
    await afterFrames(page);
    await shot(page, 'v2t29-dart');
    await rest(page);
    await looks(page, 'v2t29-dart');
    await page.keyboard.press('ControlOrMeta+z');

    await page.keyboard.press('Escape');
    await page.keyboard.press('Shift+1');
    await zoomOn(page, [2080, 270], 0.6);
    await press(page, SKIRT);
    await button(page, 'Slash and spread').click();
    await page.getByText(/The smooth edge moves/).waitFor();
    await setField(page, 'Spread of each line, as a number', 8);
    await axe(page, 'slash and spread');
    await shot(page, 'v2t29-slash-preview');
    // Lines of one's own: the preview follows.
    await page.getByRole('radio', { name: 'My own' }).click();
    assert.ok(await button(page, 'Apply').isDisabled(), 'no line yet');
    await press(page, [2060, 0]);
    await press(page, [2090, 536]);
    await page.getByText(/The smooth edge moves/).waitFor();
    await shot(page, 'v2t29-slash-drawn');
    await page.getByRole('radio', { name: 'Even' }).click();
    await apply(page);
    assert.equal(await undoLabel(page), 'Undo slash and spread');
    await rest(page);
    await looks(page, 'v2t29-flare');
    assert.deepEqual(problems.filter((p) => !p.startsWith('console warning')), []);
    await context.close();
  });

  await check('v2 ticket 29, touch and Vietnamese: a princess seam from the shoulder, explained in steps; the garment rests closed', async () => {
    const { context, page, problems } = await openShift({ viewport: { width: 1280, height: 820 }, deviceScaleFactor: 1, hasTouch: true });
    await waitForSaved(page);
    await page.evaluate(() => localStorage.setItem('toile.locale', 'vi'));
    await page.reload();
    await page.waitForFunction((sel) => Number(document.querySelector(sel)?.dataset.scale) > 0, CANVAS_2D, { timeout: 60_000 });
    await page.keyboard.press('Shift+1');
    await zoomOn(page, [900, 200]);
    await press(page, FRONT, true);
    const start = button(page, 'Đường may princess');
    await start.scrollIntoViewIfNeeded();
    assert.ok((await start.boundingBox()).height >= 44);
    await start.tap();
    await press(page, SHOULDER, true);
    await page.getByText(/Chạm vai con/).scrollIntoViewIfNeeded();
    await axe(page, 'Vietnamese, princess seam');
    // The whole of the preview, the side pieces below too.
    await page.keyboard.press('Shift+1');
    await zoomOn(page, [1000, 500], 0.3);
    await shot(page, 'v2t29-vi-princess');
    await apply(page, 'Áp dụng');
    await afterFrames(page);
    await page.keyboard.press('Shift+1');
    await zoomOn(page, [1000, 500], 0.3);
    await shot(page, 'v2t29-princess');
    await rest(page);
    await looks(page, 'v2t29-princess');
    assert.deepEqual(problems.filter((p) => !p.startsWith('console warning')), []);
    await context.close();
  });
}
