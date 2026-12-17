// Browser checks of ticket 05 (edit points and curves), run by browser-test.mjs with its helpers.
//
// The piece is the QUAD of the ticket 03 checks at 50 %: A(0, 0) B(100, 0) C(100, 60) D(30, 60).
// Its edges are on grid lines, so the pixel checks use places between grid lines.
import assert from 'node:assert/strict';

const QUAD = [[0, 0], [100, 0], [100, 60], [30, 60]];
const REFUSED = 'A piece needs 3 or more points. Delete fewer points, or delete the piece.';

export async function editChecks(h) {
  const { check, openDrawing, drawPiece, waitForStatus, canvasInfo, pageXY, grab, canvasColors, assertColorNear, near, pieceValues, shot, axe } = h;

  /** A new project with the QUAD, the Select tool and nothing selected. */
  async function openQuad() {
    const opened = await openDrawing();
    const { page } = opened;
    await drawPiece(page, QUAD);
    await waitForStatus(page, '1 piece');
    await page.keyboard.press('v');
    await page.keyboard.press('Escape');
    const info = await canvasInfo(page);
    const at = (point) => pageXY(info, point);
    return { ...opened, info, at, colors: await canvasColors(page) };
  }

  /** Presses the mouse at `from` (mm), moves it to `to` in steps, and gives the release. */
  async function drag(page, at, from, to) {
    await page.mouse.move(...at(from));
    await page.mouse.down();
    await page.mouse.move(...at(to), { steps: 6 });
    return () => page.mouse.up();
  }

  const labels = async (page) => (await page.getByTestId('length-label').allInnerTexts()).map((t) => t.trim()).sort();
  /** The labels change after the next frame: waits up to 2 s for `expected` (sorted texts). */
  async function expectLabels(page, expected, message) {
    for (let i = 0; i < 40 && JSON.stringify(await labels(page)) !== JSON.stringify(expected); i++) await page.waitForTimeout(50);
    assert.deepEqual(await labels(page), expected, message);
  }
  /**
   * As assertColorNear, but for a thin line that covers part of a device pixel: a pixel is the line
   * if it is `color` over `ground` with a coverage of 0.75 or more. The canvas blends in linear
   * light, so the coverage is found there; the same check works on a light and a dark ground.
   */
  function assertColorClose(image, ratio, [x, y], color, ground, label, reach = 2) {
    const seen = [];
    for (let dy = -reach; dy <= reach; dy++) {
      for (let dx = -reach; dx <= reach; dx++) {
        const pixel = image.at(Math.floor(x * ratio) + dx, Math.floor(y * ratio) + dy);
        if (near(pixel, color, 24) || isCovered(pixel, color, ground, 0.75)) return;
        seen.push(pixel.join(','));
      }
    }
    assert.fail(`${label}: no pixel near (${x.toFixed(1)}, ${y.toFixed(1)}) is about ${color.join(',')}; seen ${[...new Set(seen)].join(' ')}`);
  }
  /** True if `pixel` is a blend of `color` over `ground` in linear light, with `min` of `color` or more. */
  function isCovered(pixel, color, ground, min) {
    const linear = (v) => ((v /= 255) <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
    const srgb = (v) => 255 * (v <= 0.0031308 ? v * 12.92 : 1.055 * v ** (1 / 2.4) - 0.055);
    const [p, c, g] = [pixel, color, ground].map((rgb) => rgb.map(linear));
    let dot = 0;
    let length = 0;
    for (let i = 0; i < 3; i++) {
      dot += (p[i] - g[i]) * (c[i] - g[i]);
      length += (c[i] - g[i]) ** 2;
    }
    const t = dot / length;
    // The blend with that coverage must be the pixel (within 12 of 255 in each channel): the same hue.
    return t >= min && g.every((gi, i) => Math.abs(srgb(gi + t * (c[i] - gi)) - pixel[i]) <= 12);
  }
  const value = (page, name) => page.getByRole('spinbutton', { name, exact: true }).inputValue();
  const undoLabel = async (page) => {
    await page.getByRole('button', { name: 'Edit' }).click();
    const item = await page.getByRole('menuitem', { name: /^Undo/ }).innerText();
    await page.keyboard.press('Escape');
    return item.split('\n')[0].trim();
  };
  const isBg = (image, info, point, colors) => near(image.css(...pageXY(info, point)), colors['canvas-bg'], 1);

  await check('Edit points: a drag moves a point live and is one undo step; Esc during a drag cancels it; labels show the lengths', async () => {
    const { context, page, problems, info, at, colors } = await openQuad();
    // A point on the edge B -> C after C moves to (70, 90), between grid lines.
    const onNewEdge = [91, 27];
    assert.ok(isBg(await grab(page, info.ratio), info, onNewEdge, colors), 'nothing there before the drag');

    await page.mouse.click(...at([100, 60]));
    assert.equal(await value(page, 'X'), '100.0');
    assert.equal(await value(page, 'Y'), '60.0');
    await expectLabels(page, ['60.0 mm', '70.0 mm'], 'the lengths of the two segments of C');
    assert.equal(
      await page.getByTestId('length-label').first().evaluate((label) => getComputedStyle(label).pointerEvents),
      'none',
      'the labels do not take the pointer',
    );
    await shot(page, 'edit-point-selected');
    await axe(page, 'a selected point, its inspector and its length labels');

    // The drag: the inspector follows while the button is down (a live edit); snap puts C on the grid.
    const release = await drag(page, at, [100, 60], [71, 89]);
    assert.equal(await value(page, 'X'), '70.0');
    assert.equal(await value(page, 'Y'), '90.0');
    await release();
    assertColorNear(await grab(page, info.ratio), info.ratio, at(onNewEdge), colors['canvas-outline'], 'the moved edge B -> C');
    await expectLabels(page, ['50.0 mm', '94.9 mm']);
    await shot(page, 'edit-point-dragged');
    assert.equal(await undoLabel(page), 'Undo move point');

    // One undo step for the whole drag.
    await page.keyboard.press('ControlOrMeta+z');
    assert.equal(await value(page, 'X'), '100.0');
    assert.ok(isBg(await grab(page, info.ratio), info, onNewEdge, colors), 'the edge is back after one undo');
    assert.equal(await undoLabel(page), 'Undo add piece');

    // Esc during a drag: the point goes back, and there is no undo step.
    const cancel = await drag(page, at, [100, 60], [40, 100]);
    assert.equal(await value(page, 'X'), '40.0');
    await page.keyboard.press('Escape');
    await cancel();
    assert.equal(await value(page, 'X'), '100.0');
    assert.ok(isBg(await grab(page, info.ratio), info, onNewEdge, colors), 'nothing moved');
    assert.equal(await undoLabel(page), 'Undo add piece');

    // A drag that ends outside the canvas (over the 3D view) also ends: the canvas keeps the pointer.
    const outside = await drag(page, at, [100, 60], [400, 60]);
    await outside();
    assert.equal(await value(page, 'X'), '400.0');
    assert.equal(await undoLabel(page), 'Undo move point');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Edit points: a marquee selects points; Delete removes them, but keeps 3; a double click on a segment adds a point', async () => {
    const { context, page, problems, info, at, colors } = await openQuad();
    // The marquee around B and C, drawn while the button is down.
    const release = await drag(page, at, [92, -15], [113, 73]);
    assertColorClose(await grab(page, info.ratio), info.ratio, at([92, 25]), colors['selection-line'], colors['canvas-bg'], 'the marquee');
    await release();
    await page.getByText('2 points are selected.').waitFor();
    await expectLabels(page, ['100.0 mm', '60.0 mm', '70.0 mm']);
    assert.ok(isBg(await grab(page, info.ratio), info, [92, 25], colors), 'the marquee goes on release');

    // Delete B and C: a piece needs 3 points, so nothing changes and a message shows.
    await page.keyboard.press('Delete');
    await page.getByText(REFUSED).first().waitFor();
    assert.deepEqual(await pieceValues(page), { width: '100.0 mm', height: '60.0 mm', area: '51.0 cm²', perimeter: '297.1 mm' });
    assert.equal(problems.length, 1, 'the refusal is in the console');
    assert.match(problems.shift(), /error\.tooFewPointsLeft/, 'the refusal in the console is its key (ticket 39)');

    // Shift + click removes B from the selection; Delete removes C.
    await page.keyboard.down('Shift');
    await page.mouse.click(...at([100, 0]));
    await page.keyboard.up('Shift');
    await page.getByRole('spinbutton', { name: 'X', exact: true }).waitFor();
    await page.keyboard.press('Delete');
    assert.deepEqual(await pieceValues(page), { width: '100.0 mm', height: '60.0 mm', area: '30.0 cm²', perimeter: '259.3 mm' });
    assert.equal(await undoLabel(page), 'Undo delete point');
    await page.keyboard.press('ControlOrMeta+z');
    assert.deepEqual(await pieceValues(page), { width: '100.0 mm', height: '60.0 mm', area: '51.0 cm²', perimeter: '297.1 mm' });

    // A double click on A -> B adds a point there and selects it.
    await page.mouse.dblclick(...at([50, 0]));
    await page.getByRole('spinbutton', { name: 'X', exact: true }).waitFor();
    assert.ok(Math.abs(parseFloat(await value(page, 'X')) - 50) <= 1, `the new point is at the click: ${await value(page, 'X')}`);
    assert.equal(await value(page, 'Y'), '0.0');
    await page.getByTestId('length-label').nth(1).waitFor();
    const halves = (await labels(page)).map(parseFloat);
    assert.equal(halves.length, 2);
    assert.ok(Math.abs(halves[0] + halves[1] - 100) < 0.11, `the two halves of A -> B: ${halves}`);
    assert.equal(await undoLabel(page), 'Undo add point');
    await shot(page, 'edit-point-added');
    // Delete removes it again; the outline is the same as before.
    await page.keyboard.press('Delete');
    assert.equal(await undoLabel(page), 'Undo delete point');
    await expectLabels(page, []);
    assert.deepEqual(await pieceValues(page), { width: '100.0 mm', height: '60.0 mm', area: '51.0 cm²', perimeter: '297.1 mm' });
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Edit curves: the inspector changes a segment to a curve, a handle drag bends it; typed X, Y and length move points', async () => {
    const { context, page, problems, info, at, colors } = await openQuad();
    // A point on the curve after the drag of the start handle to (100 / 3, -30): t = 0.25.
    const onCurve = [25, -12.66];
    assert.ok(isBg(await grab(page, info.ratio), info, onCurve, colors), 'nothing there before');

    await page.mouse.click(...at([55, 0]));
    assert.equal(await value(page, 'Length'), '100.0');
    assert.equal(await page.getByRole('radio', { name: 'Line', exact: true }).getAttribute('aria-checked'), 'true');
    await page.getByRole('radio', { name: 'Curve' }).click();
    assert.equal(await value(page, 'Start handle X'), '33.3');
    assert.equal(await undoLabel(page), 'Undo change to curve');

    const release = await drag(page, at, [100 / 3, 0], [100 / 3, -30]);
    await release();
    assert.ok(Math.abs(parseFloat(await value(page, 'Start handle Y')) + 30) <= 1, 'the handle follows the pointer (no snap)');
    assertColorNear(await grab(page, info.ratio), info.ratio, at(onCurve), colors['selection-line'], 'the bent segment');
    assert.ok(parseFloat(await value(page, 'Length')) > 100, 'the curve is longer than the line');
    assert.equal(await undoLabel(page), 'Undo move handle');
    await shot(page, 'edit-curve');
    await page.keyboard.press('ControlOrMeta+z');
    assert.ok(isBg(await grab(page, info.ratio), info, onCurve, colors), 'the handle is back after one undo');

    // A typed length moves the end point along the segment: B -> C from 60 to 80 mm.
    await page.mouse.click(...at([100, 25]));
    assert.equal(await value(page, 'Length'), '60.0');
    await page.getByRole('spinbutton', { name: 'Length', exact: true }).fill('80');
    await page.keyboard.press('Enter');
    assert.equal(await value(page, 'Length'), '80.0');
    await expectLabels(page, ['80.0 mm']);
    assert.equal((await pieceValues(page)).height, '80.0 mm');

    // Typed X and Y move one point: D from (30, 60) to (0, 80).
    await page.mouse.click(...at([30, 60]));
    assert.deepEqual([await value(page, 'X'), await value(page, 'Y')], ['30.0', '60.0']);
    await page.getByRole('spinbutton', { name: 'X', exact: true }).fill('0');
    await page.keyboard.press('Enter');
    await page.getByRole('spinbutton', { name: 'Y', exact: true }).fill('80');
    await page.keyboard.press('Enter');
    assert.deepEqual([await value(page, 'X'), await value(page, 'Y')], ['0.0', '80.0']);
    await expectLabels(page, ['100.0 mm', '80.0 mm']);
    assert.deepEqual(await pieceValues(page), { width: '100.0 mm', height: '80.0 mm', area: '80.0 cm²', perimeter: '360.0 mm' });
    assert.deepEqual(problems, []);
    await context.close();
  });
}
