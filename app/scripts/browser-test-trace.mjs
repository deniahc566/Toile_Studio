// Browser checks of v2 ticket 30, run by browser-test.mjs with its helpers: trace a neck facing of
// the T-shirt, a yoke and a pocket bag of the skirt.
import assert from 'node:assert/strict';

const CANVAS_3D = 'canvas[data-simulation]';
const CANVAS_2D = 'canvas[data-scale]';

export async function traceChecks(h) {
  const { check, openPlain, url, waitForSaved, canvasInfo, pageXY, shot, axe, setField, undoLabel, afterFrames } = h;

  async function open(template, options = { viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 }) {
    const opened = await openPlain(undefined, options);
    const { page } = opened;
    await page.goto(url);
    await page.waitForFunction((id) => !document.querySelector('[data-testid="splash"]') && document.querySelector(`[data-template="${id}"]`)?.disabled === false, template, { timeout: 30_000 });
    await page.locator(`[data-template="${template}"]`).click();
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

  /** 1 if the selected piece has a place on the body. */
  const onBody = (page) => page.getByRole('button', { name: 'Remove from avatar' }).count();

  async function zoomOn(page, at, scale = 0.9) {
    for (let i = 0; i < 60; i++) {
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
    await afterFrames(page);
  }
  async function apply(page, name = 'Apply') {
    await button(page, name).click();
    const dialog = page.getByRole('alertdialog');
    if (await dialog.waitFor({ timeout: 3000 }).then(() => true, () => false)) await dialog.getByRole('button').last().click();
    await button(page, name).waitFor({ state: 'detached' });
  }
  const chosen = (page) => page.getByRole('list', { name: 'Chosen lines' }).getByRole('button');

  const vertices = async (page) => Number((await page.getByText(/[\d\s]+vertices/).innerText()).replace(/\D/g, ''));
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
    assert.ok(seams.maxGap < 2e-3, `a seam is ${seams.maxGap} m open`);
  }
  /** Front, side, back and near pictures of the garment (`height`: where near looks, 0 top). */
  async function looks(page, name, height = 0.35) {
    if (!process.env.SCREENSHOTS) return;
    const canvas = page.locator(CANVAS_3D);
    const save = async (side) => {
      await afterFrames(page);
      await canvas.screenshot({ path: `${process.env.SCREENSHOTS}/${name}-${side}.png` });
    };
    for (const [key, side] of [['3', 'side'], ['2', 'back'], ['1', 'front']]) {
      await canvas.focus();
      await page.keyboard.press(key);
      await save(side);
    }
    const box = await canvas.boundingBox();
    await page.mouse.move(box.x + box.width / 2, box.y + box.height * height);
    for (let i = 0; i < 40 && Number(await canvas.getAttribute('data-distance')) >= 1.1; i++) {
      await page.mouse.wheel(0, -60);
      await afterFrames(page);
    }
    await page.mouse.move(0, 0);
    await save('near');
    await canvas.focus();
    await page.keyboard.press('0');
  }

  await check('v2 ticket 30: a neck facing of the T-shirt, front and back across the shoulder: preview, one undo step, sewn, the garment rests closed; a corner rounded; axe', async () => {
    const { context, page, problems } = await open('tshirt');
    await rest(page);
    await looks(page, 'v2t30-tshirt-before', 0.2);
    await press(page, [885, 52]);
    await button(page, 'Trace a new piece').click();
    // The edge that was selected is chosen already.
    await chosen(page).first().waitFor();
    assert.equal(await chosen(page).count(), 1);
    await setField(page, 'Band width', 50);
    await shot(page, 'v2t30-facing-front-preview');
    await press(page, [310, 17]);
    assert.equal(await chosen(page).count(), 2);
    await axe(page, 'trace a new piece');
    await shot(page, 'v2t30-facing-preview');
    await page.evaluate(() => (document.documentElement.dataset.theme = 'dark'));
    await page.waitForTimeout(500);
    await shot(page, 'v2t30-facing-preview-dark');
    await page.evaluate(() => (document.documentElement.dataset.theme = 'light'));
    // Too wide: refused with a reason, the chosen lines stay.
    await setField(page, 'Band width', 900);
    await page.getByText('The band is wider than the piece.').waitFor();
    assert.ok(await button(page, 'Apply').isDisabled());
    await setField(page, 'Band width', 50);
    await apply(page);
    assert.equal(await undoLabel(page), 'Undo trace a new piece');
    await page.getByText(/Traced from Front, Back/).waitFor();
    // From two pieces, it is not put on the body, and the panel says so.
    assert.equal(await onBody(page), 0);
    await page.getByText(/Toile does not put this traced piece on the avatar/).waitFor();
    assert.equal(await page.getByTestId('placement-hint').count(), 0);
    await page.keyboard.press('Shift+1');
    await shot(page, 'v2t30-facing');
    await rest(page);
    await looks(page, 'v2t30-facing', 0.2);
    await page.keyboard.press('ControlOrMeta+z');
    // A rounded hem corner of the front.
    await page.keyboard.press('Escape');
    await press(page, [1110, 600]);
    await setField(page, 'Corner radius', 30);
    await button(page, 'Round the corner').click();
    const leave = button(page, 'Leave template');
    if (await leave.waitFor({ timeout: 3000 }).then(() => true, () => false)) await leave.click();
    assert.equal(await undoLabel(page), 'Undo round the corner');
    await shot(page, 'v2t30-round');
    await rest(page);
    assert.deepEqual(problems.filter((p) => !p.startsWith('console warning')), []);
    await context.close();
  });

  await check('v2 ticket 30: a yoke and a pocket bag of the skirt from drawn lines; the dart of the waist is closed; the garment rests closed', async () => {
    const { context, page, problems } = await open('a-line-skirt');
    await rest(page);
    await looks(page, 'v2t30-skirt-before', 0.3);

    // No snap (its step is large at this zoom), and close enough to hit a line.
    const snap = button(page, 'Snap to grid');
    if ((await snap.getAttribute('aria-pressed')) === 'true') await snap.click();
    async function line(points) {
      await zoomOn(page, [300, 130]);
      await page.keyboard.press('i');
      for (const at of points.slice(0, -1)) await press(page, at);
      await afterFrames(page);
      await page.mouse.dblclick(...pageXY(await canvasInfo(page), points.at(-1)));
      // The first change of a template asks first.
      const leave = button(page, 'Leave template');
      if (await leave.waitFor({ timeout: 3000 }).then(() => true, () => false)) await leave.click();
      await page.getByTestId('draw-hint').getByText(/start an internal line/).waitFor();
      await page.keyboard.press('v');
      await page.keyboard.press('Escape');
    }
    await line([[288, 125], [400, 130], [511, 120]]);
    // The line, the waist and the side.
    await press(page, [344, 127.5]);
    await button(page, 'Trace a new piece').click();
    await page.getByRole('radio', { name: 'Chosen lines' }).click();
    await press(page, [330, 6]);
    await press(page, [492, 40]);
    await shot(page, 'v2t30-yoke-preview');
    assert.equal(await chosen(page).count(), 3);
    await apply(page);
    await page.keyboard.press('Shift+1');
    await zoomOn(page, [640, 150], 0.7);
    await shot(page, 'v2t30-yoke');
    await rest(page);
    await looks(page, 'v2t30-yoke', 0.3);
    // Held by two seams, the yoke is on the body too.
    assert.equal(await onBody(page), 1, 'the yoke has a place on the body');
    // The trace goes back; its line stays, and the pocket line crosses it.
    await page.keyboard.press('ControlOrMeta+z');
    assert.equal(await page.evaluate(() => document.querySelector('canvas').dataset.tool), 'select');
    await page.keyboard.press('Escape');
    await page.keyboard.press('Shift+1');
    await rest(page);

    await line([[425, 5], [425, 140], [465, 180], [524, 182]]);
    await press(page, [425, 80]);
    await button(page, 'Trace a new piece').click();
    await page.getByRole('radio', { name: 'Chosen lines' }).click();
    await press(page, [450, 2]);
    await press(page, [500, 60]);
    await shot(page, 'v2t30-pocket-preview');
    await apply(page);
    await page.keyboard.press('Shift+1');
    await shot(page, 'v2t30-pocket');
    await rest(page);
    // The skirt front is still on the body.
    assert.ok((await vertices(page)) > 1900, `${await vertices(page)} vertices`);
    assert.equal(await onBody(page), 1, 'the pocket bag has a place on the body');
    await looks(page, 'v2t30-pocket', 0.3);
    assert.deepEqual(problems.filter((p) => !p.startsWith('console warning')), []);
    await context.close();
  });

  await check('v2 ticket 30, touch and Vietnamese, narrow: trace by taps and from the list', async () => {
    const { context, page, problems } = await open('tshirt', { viewport: { width: 1280, height: 820 }, deviceScaleFactor: 1, hasTouch: true });
    await waitForSaved(page);
    await page.evaluate(() => localStorage.setItem('toile.locale', 'vi'));
    await page.reload();
    await page.waitForFunction((sel) => Number(document.querySelector(sel)?.dataset.scale) > 0, CANVAS_2D, { timeout: 60_000 });
    await page.keyboard.press('Shift+1');
    await press(page, [885, 52], true);
    const open2 = button(page, 'Can rập chi tiết mới');
    await open2.scrollIntoViewIfNeeded();
    assert.ok((await open2.boundingBox()).height >= 44);
    await open2.tap();
    const parts = page.getByRole('list', { name: 'Đường đã chọn' }).getByRole('button');
    // From the list, with the keyboard: the seventh edge of the first piece is its neck.
    const list = page.getByRole('combobox', { name: 'Thêm đường từ danh sách' });
    await list.focus();
    await page.keyboard.press('Enter');
    await page.getByRole('combobox').last().fill('Front: cạnh 7');
    await page.keyboard.press('Enter');
    await parts.first().waitFor();
    const before = await parts.count();
    // A tap on the back neck adds it, a second tap takes it out.
    await press(page, [310, 17], true);
    assert.equal(await parts.count(), before + 1);
    await press(page, [310, 17], true);
    assert.equal(await parts.count(), before);
    await axe(page, 'Vietnamese, trace');
    await shot(page, 'v2t30-vi');
    await page.setViewportSize({ width: 820, height: 1100 });
    await page.waitForTimeout(500);
    await shot(page, 'v2t30-vi-narrow');
    await page.setViewportSize({ width: 1280, height: 820 });
    await apply(page, 'Áp dụng');
    await page.getByText('7 chi tiết').waitFor();
    assert.deepEqual(problems.filter((p) => !p.startsWith('console warning')), []);
    await context.close();
  });
}
