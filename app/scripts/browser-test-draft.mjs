// Browser checks of ticket 43 (cancel, undo a point and close a draft without a keyboard), run by
// browser-test.mjs with its helpers. Synthetic touch and pen PointerEvents on the 2D canvas, as the
// ticket 06 and 23 checks. The touch checks use no key until their last step: the app shows the
// hints for a person without a keyboard until a key goes down (input/keyboard.svelte.ts).
import assert from 'node:assert/strict';

const TOUCH_CONTEXT = { viewport: { width: 1180, height: 820 }, deviceScaleFactor: 2, hasTouch: true };
const PEN = 51;
/** A triangle A B C (mm, on the grid) and a fourth point X. */
const A = [-30, -20];
const B = [30, -20];
const C = [30, 30];
const X = [-30, 30];
const TRIANGLE = { width: '60.0 mm', height: '50.0 mm', area: '15.0 cm²', perimeter: '188.1 mm' };
/** Two rectangles for the Sew tool: the right edge of the left one is at x = -10 mm. */
const LEFT = [[-40, -30], [-10, -30], [-10, 20], [-40, 20]];
const RIGHT = [[10, -30], [40, -30], [40, 20], [10, 20]];

export async function draftChecks(h) {
  const { check, openCanvas, waitForStatus, canvasInfo, pageXY, pieceValues, shot, axe, afterFrames } = h;

  /** Sends a synthetic PointerEvent to the 2D canvas at a page CSS position. */
  async function sendPointer(page, type, pointerType, pointerId, [x, y]) {
    const pressed = type !== 'pointerup';
    await page.evaluate(
      ({ type, init }) => document.querySelector('canvas').dispatchEvent(new PointerEvent(type, { bubbles: true, cancelable: true, composed: true, ...init })),
      {
        type,
        init: {
          pointerType,
          pointerId,
          isPrimary: true,
          clientX: x,
          clientY: y,
          button: type === 'pointermove' ? -1 : 0,
          buttons: pressed ? 1 : 0,
          pressure: pressed ? 0.5 : 0,
        },
      },
    );
  }

  async function tapAt(page, pointerType, pointerId, point) {
    await sendPointer(page, 'pointerdown', pointerType, pointerId, point);
    await sendPointer(page, 'pointerup', pointerType, pointerId, point);
    await afterFrames(page);
  }

  /** A new project with no key: File > New project and the Draw piece tool, with finger taps. */
  async function openTouchDrawing() {
    const opened = await openCanvas(TOUCH_CONTEXT);
    const { page } = opened;
    assert.equal(await page.evaluate(() => document.documentElement.dataset.density), 'touch');
    await page.getByRole('button', { name: 'File' }).tap();
    await page.getByRole('menuitem', { name: /New project/ }).tap();
    await waitForStatus(page, '0 pieces');
    await page.getByRole('radio', { name: 'Draw piece' }).tap();
    const info = await canvasInfo(page);
    for (const point of [A, B, C, X, ...LEFT, ...RIGHT]) {
      const [x, y] = pageXY(info, point);
      assert.ok(x > info.left + 20 && x < info.left + info.width - 20 && y > info.top + 80 && y < info.top + info.height - 60, `${point} is on the canvas`);
    }
    return { ...opened, info, at: (point) => pageXY(info, point) };
  }

  const overlay = (page) => page.getByTestId('draft-actions');
  const button = (page, name) => overlay(page).getByRole('button', { name, exact: true });
  /** The hint's text, without the snap step at its end ("Snap 10 mm"). */
  const hint = (page, id = 'draw-hint') =>
    page.getByTestId(id).evaluate((p) =>
      [...p.childNodes]
        .filter((node) => node.nodeType === Node.TEXT_NODE)
        .map((node) => node.textContent)
        .join(' ')
        .replace(/\s+/g, ' ')
        .trim(),
    );
  async function buttons(page) {
    return (await overlay(page).getByRole('button').allInnerTexts()).map((text) => text.trim());
  }
  /** Taps Edit and gives the texts of Undo and Redo (the menu stays open). */
  async function historyTexts(page) {
    await page.getByRole('button', { name: 'Edit' }).tap();
    const items = page.getByRole('menuitem');
    await items.first().waitFor();
    const texts = (await items.allInnerTexts()).map((text) => text.split('\n')[0].trim());
    return texts.slice(0, 2);
  }

  await check('Draft without a keyboard (ticket 43): finger taps, Remove last point, Undo, Edit > Redo point, Close piece; the hints name the buttons', async () => {
    const { context, page, problems, info, at } = await openTouchDrawing();
    assert.equal(await overlay(page).count(), 0, 'no draft: no overlay');
    assert.equal(await hint(page), 'Click or tap to add the first point of a piece.');

    await tapAt(page, 'touch', 60, at(A));
    await overlay(page).waitFor();
    assert.deepEqual(await buttons(page), ['Remove last point', 'Cancel']);
    assert.equal(await hint(page), 'Tap to add points. A piece needs 3 or more points. Select Cancel to stop.');
    for (const point of [B, C]) await tapAt(page, 'touch', 60, at(point));
    assert.deepEqual(await buttons(page), ['Remove last point', 'Cancel', 'Close piece']);
    assert.equal(await hint(page), 'Tap the first point or select Close piece. Select Cancel to stop.');
    assert.doesNotMatch(await hint(page), /Esc|Enter|Backspace|press/i);

    // Touch targets of 44 px, at the top of the pane, in the middle, away from the draft.
    const box = await overlay(page).boundingBox();
    const tops = new Set();
    for (const name of ['Remove last point', 'Cancel', 'Close piece']) {
      const b = await button(page, name).boundingBox();
      assert.ok(b.width >= 44 && b.height >= 44, `${name}: ${b.width}x${b.height}`);
      tops.add(Math.round(b.y));
    }
    assert.equal(tops.size, 1, 'one row in the 2D pane of an 11-inch iPad');
    assert.ok(box.y >= info.top && box.y - info.top <= 16, `at the top of the canvas: ${box.y} (canvas ${info.top})`);
    assert.ok(Math.abs(box.x + box.width / 2 - (info.left + info.width / 2)) <= 1, 'in the middle');
    const middle = at([(A[0] + B[0] + C[0]) / 3, (A[1] + B[1] + C[1]) / 3]);
    for (const [x, y] of [at(A), at(B), at(C), middle]) {
      assert.ok(!(x >= box.x && x <= box.x + box.width && y >= box.y && y <= box.y + box.height), 'the overlay covers no point of the draft');
    }
    await shot(page, 'draft-touch-3-points');

    await tapAt(page, 'touch', 60, at(X));
    await button(page, 'Remove last point').tap();
    assert.deepEqual(await buttons(page), ['Remove last point', 'Cancel', 'Close piece'], 'X is gone: 3 points');
    // The header Undo removes the last point (C).
    await page.getByRole('button', { name: 'Undo', exact: true }).tap();
    assert.deepEqual(await buttons(page), ['Remove last point', 'Cancel'], 'Undo: 2 points');
    assert.match(await hint(page), /A piece needs 3 or more points/);
    // Edit > Redo point puts C back.
    assert.deepEqual(await historyTexts(page), ['Undo point', 'Redo point']);
    await page.getByRole('menuitem', { name: /^Redo point/ }).tap();
    await page.getByRole('menu').waitFor({ state: 'detached' });
    assert.deepEqual(await buttons(page), ['Remove last point', 'Cancel', 'Close piece'], 'Redo: 3 points');

    await button(page, 'Close piece').tap();
    await waitForStatus(page, '1 piece');
    assert.deepEqual(await pieceValues(page), TRIANGLE, 'the piece is A B C');
    assert.equal(await overlay(page).count(), 0);

    // With a keyboard the hints keep the keys.
    await tapAt(page, 'touch', 60, at(X));
    assert.match(await hint(page), /Select Cancel to stop\.$/);
    await page.keyboard.press('Shift');
    await page.waitForFunction(() => /Esc cancels\./.test(document.querySelector('[data-testid="draw-hint"]')?.textContent ?? ''));
    assert.equal(await hint(page), 'Click to add points. A piece needs 3 or more points. Esc cancels.');
    await page.keyboard.press('Escape');
    assert.equal(await overlay(page).count(), 0, 'Esc cancels the draft');
    assert.deepEqual(await historyTexts(page), ['Undo add piece', 'Redo'], 'no draft: Undo is for the commands');
    await page.keyboard.press('Escape');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Draft without a keyboard (ticket 43): the canvas around the overlay draws, a long press opens the menu, the pen cancels with Cancel, a palm adds nothing', async () => {
    const { context, page, problems, at } = await openTouchDrawing();
    await tapAt(page, 'touch', 61, at(A));
    const box = await overlay(page).boundingBox();
    // A tap just under the overlay and one just left of it go to the canvas.
    await tapAt(page, 'touch', 61, [box.x + box.width / 2, box.y + box.height + 12]);
    await tapAt(page, 'touch', 61, [box.x - 12, box.y + box.height / 2]);
    assert.deepEqual(await buttons(page), ['Remove last point', 'Cancel', 'Close piece'], 'both taps added a point');

    // A real (CDP) finger long press: the context menu, no point.
    const cdp = await context.newCDPSession(page);
    const [lx, ly] = at([0, 10]);
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: lx, y: ly, id: 0 }] });
    await page.waitForTimeout(800);
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    await page.getByRole('menu').waitFor();
    await page.getByRole('menuitem', { name: 'Zoom to fit' }).tap();
    await page.getByRole('menu').waitFor({ state: 'detached' });
    await button(page, 'Cancel').tap();
    assert.equal(await overlay(page).count(), 0, 'Cancel: no draft');
    assert.equal(await hint(page), 'Click or tap to add the first point of a piece.');

    // The pen draws (pen mode), a finger tap on the canvas is a palm, the finger taps the buttons.
    const info = await canvasInfo(page);
    const pen = (point) => pageXY(info, point);
    await tapAt(page, 'pen', PEN, pen(A));
    await tapAt(page, 'pen', PEN, pen(B));
    await page.getByTestId('pen-mode').waitFor();
    await page.waitForTimeout(600);
    await tapAt(page, 'touch', 62, pen(C));
    await tapAt(page, 'pen', PEN, pen(X));
    assert.deepEqual(await buttons(page), ['Remove last point', 'Cancel', 'Close piece']);
    await button(page, 'Remove last point').tap();
    assert.deepEqual(await buttons(page), ['Remove last point', 'Cancel'], 'the finger tap on the canvas added no point');
    await button(page, 'Cancel').tap();
    assert.equal(await overlay(page).count(), 0);
    await waitForStatus(page, '0 pieces');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Draft without a keyboard (ticket 43): the Sew tool\'s side A with Undo, Redo and its Cancel button; the internal line\'s Add internal line', async () => {
    const { context, page, problems, at } = await openTouchDrawing();
    for (const [n, piece] of [[1, LEFT], [2, RIGHT]]) {
      for (const point of [...piece, piece[0]]) await tapAt(page, 'touch', 63, at(point));
      await waitForStatus(page, n === 1 ? '1 piece' : '2 pieces');
    }

    await page.getByRole('radio', { name: 'Sew' }).tap();
    assert.equal(await overlay(page).count(), 0);
    const edge = at([-10, 0]);
    await tapAt(page, 'touch', 64, edge);
    await overlay(page).waitFor();
    assert.deepEqual(await buttons(page), ['Cancel'], 'the Sew tool has Cancel only');
    assert.equal(await overlay(page).getAttribute('aria-label'), 'Sew');
    assert.equal(
      await hint(page, 'sew-hint'),
      'Side A: 1 edge, 50.0 mm. Tap an edge for side B, or the next edge to add it to side A. Select Cancel to stop.',
    );
    // Undo steps back side A (not the last piece), Redo picks it again.
    assert.deepEqual(await historyTexts(page), ['Undo edge', 'Redo']);
    await page.getByRole('menuitem', { name: /^Undo edge/ }).tap();
    await page.getByRole('menu').waitFor({ state: 'detached' });
    assert.equal(await overlay(page).count(), 0);
    assert.match(await hint(page, 'sew-hint'), /^Click or tap an edge for side A/);
    assert.match(await page.getByRole('contentinfo').innerText(), /2 pieces/);
    await page.getByRole('button', { name: 'Redo', exact: true }).tap();
    await overlay(page).waitFor();
    await shot(page, 'draft-touch-sew');
    await button(page, 'Cancel').tap();
    assert.equal(await overlay(page).count(), 0);
    assert.match(await hint(page, 'sew-hint'), /^Click or tap an edge for side A/);
    assert.equal(await page.getByTestId('seam-tag').count(), 0, 'no seam');

    await page.getByRole('radio', { name: 'Internal line' }).tap();
    await tapAt(page, 'touch', 65, at([-30, -20]));
    await tapAt(page, 'touch', 65, at([-20, 10]));
    assert.deepEqual(await buttons(page), ['Remove last point', 'Cancel', 'Add internal line']);
    assert.equal(await hint(page), 'Tap the last point or select Add internal line. Select Cancel to stop.');
    await button(page, 'Add internal line').tap();
    assert.equal(await overlay(page).count(), 0);
    assert.deepEqual(await historyTexts(page), ['Undo add internal line', 'Redo']);
    await page.keyboard.press('Escape');
    assert.deepEqual(problems, []);
    await context.close();
  });

  for (const [density, touch] of [['compact', false], ['touch', true]]) {
    await check(`Draft overlay (ticket 43), ${density} density: both themes, axe finds no problem${touch ? '' : '; the tooltips give the keys; Ctrl+Z and Ctrl+Shift+Z undo and redo a point; Enter presses the focused button'}`, async () => {
      let opened;
      if (touch) {
        opened = await openTouchDrawing();
        for (const point of [A, B, C]) await tapAt(opened.page, 'touch', 66, opened.at(point));
      } else {
        opened = await openCanvas();
        await opened.page.keyboard.press('ControlOrMeta+n');
        await waitForStatus(opened.page, '0 pieces');
        await opened.page.keyboard.press('p');
        const info = await canvasInfo(opened.page);
        for (const point of [A, B, C]) await opened.page.mouse.click(...pageXY(info, point));
      }
      const { context, page, problems } = opened;
      assert.equal(await page.evaluate(() => document.documentElement.dataset.density), density);
      assert.deepEqual(await buttons(page), ['Remove last point', 'Cancel', 'Close piece']);
      const height = (await button(page, 'Cancel').boundingBox()).height;
      assert.equal(Math.round(height), touch ? 44 : 28, 'the control height of the density');
      if (!touch) {
        assert.match(await hint(page), /use Enter to close the piece\. Esc cancels\.$/, 'with a keyboard the hint names the keys');
        await page.keyboard.press('ControlOrMeta+z');
        assert.deepEqual(await buttons(page), ['Remove last point', 'Cancel'], 'Ctrl+Z removes a point');
        await page.keyboard.press('ControlOrMeta+Shift+z');
        assert.deepEqual(await buttons(page), ['Remove last point', 'Cancel', 'Close piece'], 'Ctrl+Shift+Z puts it back');
        // The tooltips give the keys (a mouse hover).
        for (const [name, key] of [['Remove last point', 'Del'], ['Cancel', 'Esc'], ['Close piece', 'Enter']]) {
          await button(page, name).hover();
          const tooltip = page.locator('.tl-tooltip', { hasText: name });
          await tooltip.waitFor();
          assert.equal((await tooltip.locator('kbd').innerText()).trim(), key, `${name} tooltip`);
          await page.mouse.move(0, 0);
          await tooltip.waitFor({ state: 'detached' });
        }
      }
      for (const theme of ['Light', 'Dark']) {
        await page.getByRole('radio', { name: theme }).click();
        await page.waitForFunction((t) => document.documentElement.dataset.theme === t, theme.toLowerCase());
        await axe(page, `draft overlay, ${theme.toLowerCase()}, ${density}`);
        await shot(page, `draft-actions-${theme.toLowerCase()}-${density}`);
      }
      if (!touch) {
        // Enter on the focused Cancel button presses Cancel (not Close piece).
        await button(page, 'Cancel').focus();
        await page.keyboard.press('Enter');
        assert.equal(await overlay(page).count(), 0);
        await waitForStatus(page, '0 pieces');
      }
      assert.deepEqual(problems, []);
      await context.close();
    });
  }
}
