// Browser checks of ticket 23 (a finger drag edits points without a pen), run by browser-test.mjs
// with its helpers. Synthetic touch and pen PointerEvents on the canvas, as the ticket 06 checks.
//
// The piece is the QUAD of the ticket 03 checks, 60 mm to the left (the 2D pane is narrow at this
// size), at 50 %: A(-60, 0) B(40, 0) C(40, 60) D(-30, 60). It is drawn with finger taps.
import assert from 'node:assert/strict';
import { showInspector } from './browser-test-settings.mjs';

const QUAD = [[-60, 0], [40, 0], [40, 60], [-30, 60]];
const C = QUAD[2];
/** C after the drag: on the grid, so snap gives it exactly. */
const MOVED = [10, 90];
/** A place on the edge B -> C after the drag, between grid lines (empty before the drag). */
const ON_NEW_EDGE = [31, 27];
/** Empty canvas above the piece. */
const EMPTY = [-30, -40];
const TOUCH_CONTEXT = { viewport: { width: 1180, height: 820 }, deviceScaleFactor: 2, hasTouch: true };
const QUAD_VALUES = { width: '100.0 mm', height: '60.0 mm', area: '51.0 cm²', perimeter: '297.1 mm' };

export async function fingerChecks(h) {
  const { check, openDrawing, waitForStatus, canvasInfo, pageXY, grab, canvasColors, assertColorNear, near, pieceValues, shot, axe } = h;

  /** Sends a synthetic PointerEvent to the 2D canvas at a page CSS position. */
  async function sendPointer(page, type, pointerType, pointerId, [x, y], extra = {}) {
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
          ...extra,
        },
      },
    );
  }

  /** A finger (or the pen) goes down at `from` and moves to `to` in 6 steps (page CSS px); it stays down. */
  async function pressAndMove(page, pointerType, pointerId, from, to, extra = {}) {
    await sendPointer(page, 'pointerdown', pointerType, pointerId, from, extra);
    for (let i = 1; i <= 6; i++) {
      const at = [from[0] + ((to[0] - from[0]) * i) / 6, from[1] + ((to[1] - from[1]) * i) / 6];
      await sendPointer(page, 'pointermove', pointerType, pointerId, at, extra);
    }
  }

  async function dragWith(page, pointerType, pointerId, from, to) {
    await pressAndMove(page, pointerType, pointerId, from, to);
    await sendPointer(page, 'pointerup', pointerType, pointerId, to);
  }

  /** A new project with the QUAD drawn with finger taps, the Select tool and nothing selected. No pen yet. */
  async function openTouchQuad() {
    const opened = await openDrawing(TOUCH_CONTEXT);
    const { page } = opened;
    // Under 1200 px wide the inspector is a sheet over the 3D pane, closed at the start (ticket 62).
    await showInspector(page);
    await page.keyboard.press('p');
    const info = await canvasInfo(page);
    for (const point of [...QUAD, QUAD[0]]) {
      await sendPointer(page, 'pointerdown', 'touch', 60, pageXY(info, point));
      await sendPointer(page, 'pointerup', 'touch', 60, pageXY(info, point));
    }
    await waitForStatus(page, '1 piece');
    assert.deepEqual(await pieceValues(page), QUAD_VALUES);
    await page.keyboard.press('v');
    await page.keyboard.press('Escape');
    assert.equal(await page.getByTestId('pen-mode').count(), 0, 'no pen mode');
    return { ...opened, info, at: (point) => pageXY(info, point), colors: await canvasColors(page) };
  }

  const value = (page, name) => page.getByRole('spinbutton', { name, exact: true }).inputValue();
  const position = async (page) => [await value(page, 'X'), await value(page, 'Y')];
  const undoLabel = async (page) => {
    await page.getByRole('button', { name: 'Edit' }).click();
    const item = await page.getByRole('menuitem', { name: /^Undo/ }).innerText();
    await page.keyboard.press('Escape');
    return item.split('\n')[0].trim();
  };
  const isBg = (image, info, point, colors) => near(image.css(...pageXY(info, point)), colors['canvas-bg'], 1);
  const sameView = (a, b) => a.originX === b.originX && a.originY === b.originY && a.zoom === b.zoom;

  await check('Finger edit (ticket 23): one finger drags a point live, as one undo step; one finger on empty canvas pans', async () => {
    const { context, page, problems, info, at, colors } = await openTouchQuad();
    assert.ok(isBg(await grab(page, info.ratio), info, ON_NEW_EDGE, colors), 'nothing there before the drag');

    // The finger goes down on C (not selected) and drags it: the inspector follows while it is down.
    await pressAndMove(page, 'touch', 61, at(C), at(MOVED));
    assert.deepEqual(await position(page), ['10.0', '90.0'], 'a live edit');
    await sendPointer(page, 'pointerup', 'touch', 61, at(MOVED));
    assert.ok(sameView(await canvasInfo(page), info), 'the drag did not pan');
    assertColorNear(await grab(page, info.ratio), info.ratio, at(ON_NEW_EDGE), colors['canvas-outline'], 'the moved edge B -> C');
    assert.notDeepEqual(await pieceValues(page), QUAD_VALUES);
    await shot(page, 'finger-edit-point');
    assert.equal(await undoLabel(page), 'Undo move point');

    // One undo step for the whole drag.
    await page.keyboard.press('ControlOrMeta+z');
    assert.deepEqual(await position(page), ['40.0', '60.0']);
    assert.deepEqual(await pieceValues(page), QUAD_VALUES);
    assert.ok(isBg(await grab(page, info.ratio), info, ON_NEW_EDGE, colors), 'the edge is back after one undo');
    assert.equal(await undoLabel(page), 'Undo add piece');

    // One finger on empty canvas pans, and moves no point.
    await dragWith(page, 'touch', 62, at(EMPTY), [at(EMPTY)[0] + 30, at(EMPTY)[1]]);
    const panned = await canvasInfo(page);
    assert.ok(Math.abs(panned.originX - info.originX - 30) < 0.5 && Math.abs(panned.originY - info.originY) < 0.5, 'one-finger pan');
    assert.deepEqual(await pieceValues(page), QUAD_VALUES);
    assert.deepEqual(await position(page), ['40.0', '60.0'], 'the selection stays');
    assert.equal(await undoLabel(page), 'Undo add piece');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Finger edit (ticket 23): a second finger cancels the edit and pinches; in pen mode a finger drag on a point pans', async () => {
    const { context, page, problems, info, at } = await openTouchQuad();
    await pressAndMove(page, 'touch', 71, at(C), at(MOVED));
    assert.deepEqual(await position(page), ['10.0', '90.0'], 'the edit started');
    // The second finger lands 100 px to the right: the point goes back, the two fingers pinch.
    const [fx, fy] = at(MOVED);
    await sendPointer(page, 'pointerdown', 'touch', 72, [fx + 100, fy], { isPrimary: false });
    assert.deepEqual(await position(page), ['40.0', '60.0'], 'the edit is cancelled');
    for (const d of [20, 50, 100]) {
      await sendPointer(page, 'pointermove', 'touch', 71, [fx - d / 2, fy]);
      await sendPointer(page, 'pointermove', 'touch', 72, [fx + 100 + d / 2, fy], { isPrimary: false });
    }
    await sendPointer(page, 'pointerup', 'touch', 71, [fx - 50, fy]);
    await sendPointer(page, 'pointerup', 'touch', 72, [fx + 150, fy], { isPrimary: false });
    const pinched = await canvasInfo(page);
    assert.ok(Math.abs(pinched.zoom / info.zoom - 2) < 0.01, `pinch: ${info.zoom} -> ${pinched.zoom}`);
    assert.deepEqual(await pieceValues(page), QUAD_VALUES);
    assert.deepEqual(await position(page), ['40.0', '60.0']);
    assert.equal(await undoLabel(page), 'Undo add piece', 'no undo step');

    // Pen mode (a pen tap on empty canvas): a finger drag that starts on C pans and moves nothing.
    await page.getByRole('button', { name: 'Zoom to fit' }).click();
    const fitted = await canvasInfo(page);
    const [px, py] = pageXY(fitted, EMPTY);
    await sendPointer(page, 'pointerdown', 'pen', 21, [px, py]);
    await sendPointer(page, 'pointerup', 'pen', 21, [px, py]);
    await page.getByTestId('pen-mode').waitFor();
    await page.waitForTimeout(600); // the palm time of the pen
    const [cx, cy] = pageXY(fitted, C);
    await dragWith(page, 'touch', 73, [cx, cy], [cx + 30, cy]);
    const panned = await canvasInfo(page);
    assert.ok(Math.abs(panned.originX - fitted.originX - 30) < 0.5 && Math.abs(panned.originY - fitted.originY) < 0.5, 'a pan in pen mode');
    assert.equal(await page.getByRole('spinbutton', { name: 'X', exact: true }).count(), 0, 'the finger selected no point');
    assert.equal(await undoLabel(page), 'Undo add piece', 'the finger moved no point');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Finger marquee (ticket 23): long press on empty canvas, Select area, then one finger drags the area', async () => {
    const { context, page, problems, info, at } = await openTouchQuad();
    assert.equal(await page.getByTestId('area-hint').count(), 0);
    // A long press opens the context menu; Select area. The finger stays down until the menu shows,
    // as a person's does: on a busy software renderer the 500 ms timer can run late, and a fixed
    // hold then lifts the finger first.
    await sendPointer(page, 'pointerdown', 'touch', 81, at(EMPTY));
    await page.getByRole('menuitem', { name: 'Select area' }).waitFor();
    await sendPointer(page, 'pointerup', 'touch', 81, at(EMPTY));
    await page.getByRole('menuitem', { name: 'Select area' }).tap();
    await page.getByRole('menu').waitFor({ state: 'detached' });
    assert.equal(
      (await page.getByTestId('area-hint').innerText()).trim(),
      'Drag to select the points in an area. A tap or Esc cancels.',
    );
    await shot(page, 'finger-select-area');
    await axe(page, 'the Select area hint');

    // The drag starts on the edge D -> A (not selected: without Select area it pans) and goes around
    // C and D: a marquee.
    await dragWith(page, 'touch', 82, at([-45, 30]), at([53, 73]));
    await page.getByText('2 points are selected.').waitFor();
    assert.ok(sameView(await canvasInfo(page), info), 'the marquee did not pan');
    assert.deepEqual(await pieceValues(page), QUAD_VALUES);
    assert.equal(await page.getByTestId('area-hint').count(), 0, 'one marquee');

    // The next one-finger drag on empty canvas pans again. Esc stops Select area.
    await dragWith(page, 'touch', 83, at(EMPTY), [at(EMPTY)[0], at(EMPTY)[1] + 30]);
    const panned = await canvasInfo(page);
    assert.ok(Math.abs(panned.originY - info.originY - 30) < 0.5, 'one-finger pan');
    await sendPointer(page, 'pointerdown', 'touch', 84, at(EMPTY));
    await page.waitForTimeout(700);
    await sendPointer(page, 'pointerup', 'touch', 84, at(EMPTY));
    await page.getByRole('menuitem', { name: 'Select area' }).tap();
    await page.getByTestId('area-hint').waitFor();
    await page.keyboard.press('Escape');
    await page.getByTestId('area-hint').waitFor({ state: 'detached' });
    assert.deepEqual(problems, []);
    await context.close();
  });
}
