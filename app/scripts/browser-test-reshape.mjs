// Browser checks of v2 ticket 28, run by browser-test.mjs with its helpers: cut and join pieces,
// duplicate, mirror and rotate.
import assert from 'node:assert/strict';

const CANVAS_3D = 'canvas[aria-label="3D view canvas"]';
/** A 100 × 60 mm rectangle. */
const RECT = [[0, 0], [100, 0], [100, 60], [0, 60]];

export async function reshapeChecks(h) {
  const { check, openPlain, url, openDrawing, waitForSaved, drawPiece, waitForStatus, canvasInfo, pageXY, shot, axe, setField, undoLabel, afterFrames, pieceRows } = h;

  async function openRect(options) {
    const opened = await openDrawing(options);
    await drawPiece(opened.page, RECT);
    await waitForStatus(opened.page, '1 piece');
    await opened.page.keyboard.press('v');
    await opened.page.keyboard.press('Escape');
    return opened;
  }

  const inspectorButton = (page, name) => page.getByRole('button', { name, exact: true });
  const names = async (page) => (await pieceRows(page)).names;

  await check('v2 ticket 28: cut a piece (C), join it again, duplicate, mirror and rotate: each one undo step; a cut that does not cross says why; axe', async () => {
    const { context, page, problems } = await openRect();
    const info = await canvasInfo(page);

    // Along an internal line: drawn, selected, then the button in the inspector.
    await page.keyboard.press('i');
    await page.mouse.click(...pageXY(info, [0, 40]));
    await page.mouse.click(...pageXY(info, [100, 40]));
    await page.keyboard.press('Enter');
    await page.keyboard.press('v');
    await page.mouse.click(...pageXY(info, [30, 40]));
    await inspectorButton(page, 'Cut along this line').click();
    await waitForStatus(page, '2 pieces');
    for (let i = 0; i < 2; i++) await page.keyboard.press('ControlOrMeta+z');
    await waitForStatus(page, '1 piece');
    await page.keyboard.press('Escape');

    // A cut that ends inside the piece is refused.
    await page.keyboard.press('c');
    assert.equal(await page.evaluate(() => document.querySelector('canvas').dataset.tool), 'cut');
    await page.getByTestId('draw-hint').getByText(/start the cut/).waitFor();
    await page.mouse.click(...pageXY(info, [0, 20]));
    await page.mouse.click(...pageXY(info, [50, 20]));
    await page.keyboard.press('Enter');
    await page.getByText('The cut line must start and end on the outline of the piece.').first().waitFor();
    await page.keyboard.press('Escape');
    assert.deepEqual(await names(page), ['Piece 1']);

    // From one edge to the other.
    await page.mouse.click(...pageXY(info, [0, 20]));
    await page.mouse.click(...pageXY(info, [100, 20]));
    await shot(page, 'v2t28-cut-draft');
    await page.keyboard.press('Enter');
    await waitForStatus(page, '2 pieces');
    assert.equal(await undoLabel(page), 'Undo cut piece');
    assert.deepEqual(await names(page), ['Piece 1', 'Piece 2']);
    await page.getByTestId('seam-row').waitFor();
    await page.keyboard.press('v');
    await page.keyboard.press('Shift+1');
    await afterFrames(page);
    await shot(page, 'v2t28-cut');

    // Join them again from the seam.
    await page.getByTestId('seam-row').click();
    await page.getByText('The join removes this seam and the notches on its two edges.').waitFor();
    await axe(page, 'a seam with Join');
    await inspectorButton(page, 'Join the two pieces').click();
    await waitForStatus(page, '1 piece');
    assert.equal(await undoLabel(page), 'Undo join pieces');
    assert.equal(await page.getByTestId('piece-area').innerText(), '60.0 cm²');
    assert.equal(await page.getByText(/Toile removed/).count(), 0, 'a join does not say that a seam went');

    // Duplicate with the keyboard, mirror and rotate from the inspector and the Edit menu.
    await page.keyboard.press('ControlOrMeta+d');
    await waitForStatus(page, '2 pieces');
    assert.equal(await undoLabel(page), 'Undo duplicate piece');
    await inspectorButton(page, 'Mirror left to right').click();
    assert.equal(await undoLabel(page), 'Undo mirror piece');
    await setField(page, 'Rotate by', 30);
    await inspectorButton(page, 'Rotate').click();
    assert.equal(await undoLabel(page), 'Undo rotate piece');
    assert.equal(await page.getByRole('spinbutton', { name: 'Grain angle' }).inputValue(), '30.0');
    await page.keyboard.press('Shift+R');
    assert.equal(await page.getByRole('spinbutton', { name: 'Grain angle' }).inputValue(), '-60.0');
    await page.getByRole('button', { name: 'Edit', exact: true }).click();
    await shot(page, 'v2t28-edit-menu');
    await page.getByRole('menuitem', { name: /^Rotate 90° left/ }).click();
    await page.getByRole('menu').waitFor({ state: 'detached' });
    assert.equal(await page.getByRole('spinbutton', { name: 'Grain angle' }).inputValue(), '30.0');
    await axe(page, 'a selected piece with its actions');
    await shot(page, 'v2t28-actions');

    // The pieces list's context menu has the same commands.
    await page.getByRole('treeitem', { name: /Piece 2/ }).click({ button: 'right' });
    await page.getByRole('menuitem', { name: /^Mirror top to bottom/ }).click();
    assert.equal(await undoLabel(page), 'Undo mirror piece');
    // The engine store logs a refused command.
    assert.deepEqual(problems.filter((p) => !p.includes('error.cutNotAcross')), []);
    await context.close();
  });

  await check('v2 ticket 28, touch and Vietnamese: cut with taps and the button of the draft, then join; targets stay 44 px', async () => {
    const { context, page, problems } = await openRect({ viewport: { width: 1280, height: 820 }, deviceScaleFactor: 2, hasTouch: true });
    const info = await canvasInfo(page);
    await page.getByRole('radio', { name: 'Cut piece' }).tap();
    await page.touchscreen.tap(...pageXY(info, [0, 30]));
    await page.touchscreen.tap(...pageXY(info, [100, 30]));
    const cut = page.getByRole('toolbar').or(page.locator('.tl-pane-header')).getByRole('button', { name: 'Cut piece' }).first();
    const box = await cut.boundingBox();
    assert.ok(box.height >= 44, `the Cut button is ${box.height} px high`);
    await cut.tap();
    await waitForStatus(page, '2 pieces');
    // The seam, then Join in the inspector, in Vietnamese.
    await waitForSaved(page);
    await page.evaluate(() => localStorage.setItem('toile.locale', 'vi'));
    await page.reload();
    await page.getByTestId('seam-row').waitFor({ timeout: 30_000 });
    await page.getByTestId('seam-row').tap();
    const join = page.getByRole('button', { name: 'Ghép hai chi tiết', exact: true });
    await join.scrollIntoViewIfNeeded();
    await axe(page, 'Vietnamese, a seam with Join');
    await shot(page, 'v2t28-vi-join');
    assert.ok((await join.boundingBox()).height >= 44);
    await join.tap();
    await page.getByRole('treeitem', { name: /Piece 1|Chi tiết 1/ }).waitFor();
    assert.equal((await names(page).catch(() => [])).length || 1, 1);
    await page.waitForFunction(() => !document.querySelector('[data-testid="seam-row"]'));
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('v2 ticket 28: a yoke drawn with taps from armhole to armhole of the T-shirt back on the fold: both halves previewed, the question to leave the template, one undo step, and the garment rests with the new seam closed', async () => {
    // Without WebGPU: WebGL2 draws the panes (a screenshot shows them) and the cloth is on the CPU.
    const { context, page, problems } = await openPlain(undefined, { viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1, hasTouch: true });
    await page.goto(url);
    await page.waitForFunction(() => !document.querySelector('[data-testid="splash"]') && document.querySelector('[data-template="tshirt"]')?.disabled === false, null, { timeout: 30_000 });
    await page.locator('[data-template="tshirt"]').click();
    await page.getByTestId('studio').waitFor();
    const state = (value) => page.waitForFunction(([sel, v]) => document.querySelector(sel)?.dataset.simulation === v, [CANVAS_3D, value], { timeout: 900_000 });
    await state('rest');
    await page.getByRole('button', { name: 'Advanced', exact: true }).click();
    await page.getByRole('menuitem', { name: 'Edit pattern' }).click();
    await waitForStatus(page, '6 pieces');
    await page.waitForFunction(() => Number(document.querySelector('canvas[aria-label="2D pattern canvas"]')?.dataset.scale) > 0);

    async function rest() {
      // Pause and run: the drape starts by itself or with Shift+Space.
      const look = () => page.evaluate((sel) => ({ state: document.querySelector(sel)?.dataset.simulation, ...window.__toileSimulation.info() }), CANVAS_3D);
      let now = await look();
      console.log(`      cloth: ${JSON.stringify(now)}`);
      // A change of the pattern pauses the cloth of the advanced editor.
      if (now.state === 'paused') await page.getByRole('button', { name: 'Simulate', exact: true }).click();
      for (let i = 0; i < 40 && now.state !== 'rest'; i++) {
        await page.waitForTimeout(15_000);
        now = await look();
        if (i % 4 === 0) console.log(`      cloth: ${now.state}, ${now.frames} frames, ${now.vertices} vertices`);
      }
      assert.equal(now.state, 'rest');
    }
    async function looks(name) {
      for (const [key, side] of [['2', 'back'], ['3', 'side'], ['1', 'front']]) {
        await page.locator(CANVAS_3D).focus();
        await page.keyboard.press(key);
        await afterFrames(page);
        await page.locator(CANVAS_3D).screenshot({ path: process.env.SCREENSHOTS ? `${process.env.SCREENSHOTS}/${name}-${side}.png` : undefined });
      }
      await page.locator(CANVAS_3D).focus();
      await page.keyboard.press('2');
      const box = await page.locator(CANVAS_3D).boundingBox();
      await page.mouse.move(box.x + box.width / 2, box.y + box.height * 0.3);
      for (let i = 0; i < 40; i++) {
        if (Number(await page.locator(CANVAS_3D).getAttribute('data-distance')) < 1.2) break;
        await page.mouse.wheel(0, -60);
        await afterFrames(page);
      }
      await page.mouse.move(0, 0);
      await afterFrames(page);
      if (process.env.SCREENSHOTS) await page.locator(CANVAS_3D).screenshot({ path: `${process.env.SCREENSHOTS}/${name}-near.png` });
      await page.locator(CANVAS_3D).focus();
      await page.keyboard.press('0');
    }
    await rest();
    await looks('v2t28-before');

    // The back is stored as its half from the fold (x 265) to the armhole (x 471.5 at y 140); the
    // advanced editor shows both halves. The student draws from armhole to armhole.
    const left = [58.5, 140];
    const right = [471.5, 140];
    await page.keyboard.press('Escape');
    await page.keyboard.press('Shift+1');
    await page.keyboard.press('c');
    await afterFrames(page);
    let info = await canvasInfo(page);
    for (let i = 0; i < 40 && info.scale < 0.8; i++) {
      await page.mouse.move(...pageXY(info, [265, 140]));
      await page.keyboard.down('Control');
      await page.mouse.wheel(0, -40);
      await page.keyboard.up('Control');
      await afterFrames(page);
      info = await canvasInfo(page);
    }
    // Pan until the fold of the back is in the middle of the pane.
    const pane = await page.locator('canvas[aria-label="2D pattern canvas"]').boundingBox();
    const from = pageXY(info, [265, 140]);
    const to = [pane.x + pane.width / 2, pane.y + pane.height / 2];
    await page.mouse.move(...to);
    await page.mouse.down({ button: 'middle' });
    await page.mouse.move(to[0] + (to[0] - from[0]), to[1] + (to[1] - from[1]), { steps: 5 });
    await page.mouse.up({ button: 'middle' });
    await afterFrames(page);
    info = await canvasInfo(page);
    console.log(`      the 2D view: ${info.scale.toFixed(2)} px a mm; armholes at ${pageXY(info, left)} and ${pageXY(info, right)}`);
    // Two halves that are not mirror images: the hint says what will be cut.
    await page.touchscreen.tap(...pageXY(info, left));
    await page.touchscreen.tap(...pageXY(info, [right[0], 190]));
    await page.getByTestId('draw-hint').getByText(/two halves of the line differ/).waitFor();
    await shot(page, 'v2t28-yoke-uneven');
    await page.keyboard.press('Escape');
    await page.keyboard.press('c');
    await page.touchscreen.tap(...pageXY(info, left));
    await page.touchscreen.tap(...pageXY(info, right));
    assert.equal(await page.getByTestId('draw-hint').getByText(/differ|slant/).count(), 0);
    await shot(page, 'v2t28-yoke-draft');
    await page.keyboard.press('Enter');
    const dialog = page.getByRole('alertdialog');
    await dialog.waitFor();
    await dialog.getByRole('button', { name: 'Leave template', exact: true }).click();
    await waitForStatus(page, '7 pieces');
    assert.equal(await undoLabel(page), 'Undo cut piece');
    await rest();
    const seams = await page.evaluate(() => window.__toileSimulation.seams());
    console.log(`      with the yoke: ${seams.springs} sewn pairs, seam gap max ${(seams.maxGap * 1000).toFixed(2)} mm, mean ${(seams.meanGap * 1000).toFixed(2)} mm`);
    assert.ok(seams.maxGap < 1.5e-3, `a seam is ${seams.maxGap} m open`);
    await shot(page, 'v2t28-yoke-window');
    await looks('v2t28-yoke');
    assert.deepEqual(problems.filter((p) => !p.startsWith('console warning')), []);
    await context.close();
  });
}
