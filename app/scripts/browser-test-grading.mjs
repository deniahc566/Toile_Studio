// Browser checks of v2 ticket 33 (sizes for your own pattern), run by browser-test.mjs with its
// helpers: the T-shirt graded by hand (nest, two sizes on the avatar), and a drawn piece in
// Vietnamese at iPad size (a step typed and dragged by touch, the seam list, the export).
import assert from 'node:assert/strict';
import { chooseSetting, showInspector } from './browser-test-window.mjs';

const CANVAS_3D = 'canvas[data-simulation]';
const CANVAS_2D = 'canvas[data-scale]';
/** Inside the pattern pane of an iPad at 50 %. */
const RECT = [
  [-100, -100],
  [50, -100],
  [50, 100],
  [-100, 100],
];

export async function gradingChecks(h) {
  const { check, openPlain, url, drawPiece, waitForStatus, canvasInfo, pageXY, shot, axe, setField, undoLabel, afterFrames } = h;

  async function rest(page) {
    await page.waitForTimeout(3000);
    const deadline = Date.now() + 600_000;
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
    assert.ok(seams.maxGap < 2e-3, `a seam is ${seams.maxGap} m open`);
  }

  /** Front, side and near pictures of the garment. */
  async function looks(page, name) {
    if (!process.env.SCREENSHOTS) return;
    const canvas = page.locator(CANVAS_3D);
    const save = async (side) => {
      await afterFrames(page);
      await canvas.screenshot({ path: `${process.env.SCREENSHOTS}/${name}-${side}.png` });
    };
    await canvas.focus();
    await page.keyboard.press('3');
    await save('side');
    await page.keyboard.press('1');
    await save('front');
    const box = await canvas.boundingBox();
    await page.mouse.move(box.x + box.width / 2, box.y + box.height * 0.25);
    for (let i = 0; i < 40 && Number(await canvas.getAttribute('data-distance')) >= 1.1; i++) {
      await page.mouse.wheel(0, -60);
      await afterFrames(page);
    }
    await page.mouse.move(0, 0);
    await save('near');
    await canvas.focus();
    await page.keyboard.press('0');
  }

  const panel = (page) => page.getByTestId('grading');

  await check('v2 ticket 33: the T-shirt graded by hand: S to XL from the template, the nest, S and XL on the avatar at rest, one undo step each', async () => {
    const { context, page, problems } = await openPlain(undefined, { viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 });
    try {
      await page.goto(url);
      await page.waitForFunction(() => !document.querySelector('[data-testid="splash"]') && document.querySelector('[data-template="tshirt"]')?.disabled === false, null, { timeout: 30_000 });
      await page.locator('[data-template="tshirt"]').click();
      await page.getByTestId('studio').waitFor();
      await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.simulation === 'rest', CANVAS_3D, { timeout: 900_000 });
      await page.getByRole('button', { name: 'Advanced', exact: true }).click();
      await page.getByRole('menuitem', { name: 'Edit pattern' }).click();
      await page.waitForFunction((sel) => Number(document.querySelector(sel)?.dataset.scale) > 0, CANVAS_2D);
      await page.keyboard.press('Escape');
      await panel(page).getByRole('button', { name: 'Grade by hand' }).click();
      await page.getByRole('alertdialog').getByRole('button', { name: 'Leave template' }).click();
      await panel(page).getByRole('radio', { name: 'XL' }).waitFor();
      assert.equal(await undoLabel(page), 'Undo grade by hand');
      assert.equal(await panel(page).getByRole('switch', { name: 'Show all sizes' }).getAttribute('aria-checked'), 'true');
      assert.equal(await panel(page).getByTestId('grade-gaps').count(), 0, "the template's seams fit in every size");
      await page.keyboard.press('Shift+1');
      await afterFrames(page);
      await shot(page, 'v2t33-nest');
      await axe(page, 'the sizes panel');
      for (const size of ['S', 'XL']) {
        await panel(page).getByRole('radio', { name: size, exact: true }).click();
        assert.equal(await undoLabel(page), 'Undo change size');
        await rest(page);
        await looks(page, `v2t33-tshirt-${size}`);
      }
      // Near the shoulder of the front, where the four sizes show apart.
      for (let i = 0; i < 30 && (await canvasInfo(page)).scale < 1.2; i++) {
        await page.mouse.move(225, 425);
        await page.keyboard.down('Control');
        await page.mouse.wheel(0, -40);
        await page.keyboard.up('Control');
        await afterFrames(page);
      }
      await shot(page, 'v2t33-nest-XL');
      assert.deepEqual(problems, []);
    } finally {
      await context.close();
    }
  });

  await check('v2 ticket 33: a drawn piece in Vietnamese at iPad size: add sizes, a step typed, a step dragged by touch, undo, the PDF dialog takes the sizes, axe', async () => {
    const { context, page, problems } = await openPlain(undefined, { viewport: { width: 1180, height: 820 }, deviceScaleFactor: 1, hasTouch: true });
    try {
      await page.keyboard.press('ControlOrMeta+n');
      await waitForStatus(page, '0 pieces');
      await page.keyboard.press('-');
      await page.keyboard.press('-');
      await drawPiece(page, RECT);
      await shot(page, 'v2t33-drawn-debug');
      await waitForStatus(page, '1 piece');
      await page.keyboard.press('v');
      await page.keyboard.press('Escape');
      await chooseSetting(page, 'Tiếng Việt');
      await showInspector(page);
      await panel(page).getByRole('button', { name: 'Thêm cỡ' }).click();
      await panel(page).getByRole('switch', { name: 'Xem chồng các cỡ' }).waitFor();
      // The top right corner: a step typed for each size.
      await afterFrames(page);
      await page.touchscreen.tap(...pageXY(await canvasInfo(page), RECT[1]));
      await setField(page, 'Bước nhảy mỗi cỡ, trục X', 20);
      // The bottom right corner: the size L on the avatar, its handle dragged.
      await panel(page).getByRole('radio', { name: 'L', exact: true }).click();
      await afterFrames(page);
      await page.touchscreen.tap(...pageXY(await canvasInfo(page), RECT[2]));
      await afterFrames(page);
      const info = await canvasInfo(page);
      const from = pageXY(info, RECT[2]);
      const to = pageXY(info, [RECT[2][0] + 30, RECT[2][1] + 20]);
      await page.mouse.move(...from);
      await page.mouse.down();
      await page.mouse.move(...to, { steps: 8 });
      await page.mouse.up();
      await afterFrames(page);
      const step = page.getByRole('spinbutton', { name: 'Bước nhảy mỗi cỡ, trục X', exact: true });
      assert.equal(await step.inputValue(), '30,0');
      await shot(page, 'v2t33-ipad-vi');
      await axe(page, 'the sizes panel in Vietnamese');
      await page.keyboard.press('ControlOrMeta+z');
      await afterFrames(page);
      assert.equal(await step.inputValue(), '0,0', 'one drag is one undo step');
      await page.getByRole('button', { name: 'Tệp' }).click();
      await page.getByRole('menuitem', { name: 'Xuất rập (PDF)' }).click();
      const dialog = page.getByRole('dialog', { name: 'Xuất rập' });
      await dialog.getByRole('radio', { name: /S · M · L/ }).click();
      const [download] = await Promise.all([page.waitForEvent('download', { timeout: 60_000 }), dialog.locator('button[type="submit"]').click()]);
      assert.match(download.suggestedFilename(), /\.pdf$/);
      assert.deepEqual(problems, []);
    } finally {
      await context.close();
    }
  });
}
