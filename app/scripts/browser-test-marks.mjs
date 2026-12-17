// Browser checks of ticket 08 (internal lines, notches and grainline), run by browser-test.mjs with
// its helpers.
//
// The piece is a 100 × 60 mm rectangle at 50 %: A(0, 0) B(100, 0) C(100, 60) D(0, 60). Points snap
// to the 10 mm grid; pixel checks use places away from the other marks.
import assert from 'node:assert/strict';

const RECT = [[0, 0], [100, 0], [100, 60], [0, 60]];
const H = Math.SQRT1_2;

export async function marksChecks(h) {
  const { check, openDrawing, drawPiece, waitForStatus, canvasInfo, pageXY, grab, near, shot, axe, waitForSaved } = h;

  /** A new project with the rectangle and nothing selected. */
  async function openRect() {
    const opened = await openDrawing();
    const { page } = opened;
    await drawPiece(page, RECT);
    await waitForStatus(page, '1 piece');
    await page.keyboard.press('v');
    await page.keyboard.press('Escape');
    return opened;
  }

  /** The colors of the marks (sRGB, from the CSS variables), as [r, g, b]. */
  async function markColors(page) {
    const names = ['canvas-bg', 'canvas-internal', 'canvas-notch', 'axis-warp', 'axis-weft', 'selection-line'];
    const hex = await page.evaluate(
      (list) => Object.fromEntries(list.map((n) => [n, getComputedStyle(document.documentElement).getPropertyValue(`--${n}`).trim()])),
      names,
    );
    return Object.fromEntries(
      Object.entries(hex).map(([name, value]) => {
        assert.match(value, /^#[0-9a-f]{6}$/i, `--${name} is not a hex color: ${value}`);
        return [name, [1, 3, 5].map((i) => parseInt(value.slice(i, i + 2), 16))];
      }),
    );
  }

  /** Asserts that a device pixel within `reach` of the point (mm) is about `color` (thin lines cover part of a pixel). */
  function assertMark(image, info, point, color, label, reach = 2) {
    const [x, y] = pageXY(info, point);
    const seen = [];
    for (let dy = -reach; dy <= reach; dy++) {
      for (let dx = -reach; dx <= reach; dx++) {
        const pixel = image.at(Math.floor(x * info.ratio) + dx, Math.floor(y * info.ratio) + dy);
        if (near(pixel, color, 24)) return;
        seen.push(pixel.join(','));
      }
    }
    assert.fail(`${label}: no pixel near ${point.join(', ')} mm is about ${color.join(',')}; seen ${[...new Set(seen)].join(' ')}`);
  }

  function assertNoMark(image, info, point, color, label, reach = 2) {
    const [x, y] = pageXY(info, point);
    for (let dy = -reach; dy <= reach; dy++) {
      for (let dx = -reach; dx <= reach; dx++) {
        const pixel = image.at(Math.floor(x * info.ratio) + dx, Math.floor(y * info.ratio) + dy);
        assert.ok(!near(pixel, color, 24), `${label}: a pixel near ${point.join(', ')} mm is ${pixel.join(',')}`);
      }
    }
  }

  const undoLabel = async (page) => {
    await page.getByRole('button', { name: 'Edit' }).click();
    const item = await page.getByRole('menuitem', { name: /^Undo/ }).innerText();
    await page.keyboard.press('Escape');
    return item.split('\n')[0].trim();
  };
  const text = (page, id) => page.getByTestId(id).innerText();
  const grainAngle = (page) => page.getByRole('spinbutton', { name: 'Grain angle' }).inputValue();
  /** The automatic grainline at 45° of a piece with this bounding box: its center and its warp direction. */
  const at45 = (center, along) => [center[0] - H * along, center[1] + H * along];

  /** Presses the mouse at `from` (mm), moves it to `to` in steps and releases it. */
  async function drag(page, info, from, to) {
    await page.mouse.move(...pageXY(info, from));
    await page.mouse.down();
    await page.mouse.move(...pageXY(info, to), { steps: 8 });
    await page.mouse.up();
  }

  await check('Internal line (I), Notch (N), Grainline (G): add each, see it on the canvas, drag a notch, undo, redo and reload', async () => {
    const { context, page, problems } = await openRect();
    let info = await canvasInfo(page);
    const colors = await markColors(page);
    // The default grainline: vertical at the center, 60 % of the height (y 12 to 48 mm).
    let image = await grab(page, info.ratio);
    assertMark(image, info, [50, 40], colors['axis-warp'], 'the default grainline');
    assertMark(image, info, [52, 30], colors['axis-weft'], 'its cross mark');

    // Internal line: two clicks, then a double click on the last point finishes.
    await page.getByRole('radio', { name: 'Internal line' }).hover();
    await page.locator('.tl-tooltip', { hasText: 'Internal line' }).waitFor();
    assert.equal((await page.locator('.tl-tooltip kbd').innerText()).trim(), 'I');
    await page.mouse.move(0, 0);
    await page.keyboard.press('i');
    assert.equal(await page.evaluate(() => document.querySelector('canvas').dataset.tool), 'line');
    await page.getByTestId('draw-hint').getByText(/start an internal line/).waitFor();
    await page.mouse.click(...pageXY(info, [21, 11]));
    await page.getByTestId('draw-hint').getByText(/A line needs 2 or more points/).waitFor();
    await page.mouse.dblclick(...pageXY(info, [19, 49]));
    await page.getByTestId('line-count').getByText('1').waitFor();
    assert.equal(await undoLabel(page), 'Undo add internal line');

    // Notch: a click near the right edge.
    await page.keyboard.press('n');
    await page.mouse.click(...pageXY(info, [101, 30]));
    await page.getByTestId('notch-count').getByText('1').waitFor();
    assert.equal(await undoLabel(page), 'Undo add notch');

    // Grainline: a drag from (60, 10) to (90, 41) snaps to -45° ("\"), then Center and Bias 45°.
    await page.keyboard.press('g');
    await drag(page, info, [60, 10], [90, 41]);
    assert.equal(await grainAngle(page), '-45.0');
    assert.equal(await undoLabel(page), 'Undo draw grainline');
    image = await grab(page, info.ratio);
    assertMark(image, info, [75 + 10 * H, 25 + 10 * H], colors['axis-warp'], 'the drawn grainline');
    await page.getByRole('button', { name: 'Center grainline' }).click();
    await page.getByRole('button', { name: 'Bias 45°' }).click();
    assert.equal(await grainAngle(page), '45.0');
    assert.equal(await page.getByRole('button', { name: 'Bias 45°' }).getAttribute('aria-pressed'), 'true');
    assert.equal(await undoLabel(page), 'Undo change grain angle');
    await axe(page, 'marks in the inspector');

    // Each mark in its color: the internal line (x = 20 mm), the notch (into the piece from
    // (100, 30)), the grainline at 45° ("/") through the center (50, 30) and its cross mark.
    await page.keyboard.press('v');
    await page.keyboard.press('Escape');
    image = await grab(page, info.ratio);
    await shot(page, 'marks');
    assertMark(image, info, [20, 35], colors['canvas-internal'], 'the internal line');
    assertMark(image, info, [97, 30], colors['canvas-notch'], 'the notch');
    assertNoMark(image, info, [90, 30], colors['canvas-notch'], 'the notch is short');
    assertMark(image, info, at45([50, 30], 15), colors['axis-warp'], 'the grainline at 45°');
    assertMark(image, info, [50 + 3 * H, 30 + 3 * H], colors['axis-weft'], 'its cross mark');
    assertNoMark(image, info, [50, 40], colors['axis-warp'], 'no vertical grainline');

    // Select: drag the notch along the outline to y = 45 mm (it is selected: the selection color).
    await drag(page, info, [97, 30], [104, 45]);
    assert.equal(await page.getByRole('spinbutton', { name: 'Distance from the segment start' }).inputValue(), '45.0');
    assert.equal(await undoLabel(page), 'Undo move notch');
    image = await grab(page, info.ratio);
    assertMark(image, info, [97, 45], colors['selection-line'], 'the dragged notch');
    assertNoMark(image, info, [97, 30], colors['canvas-notch'], 'not at its old place');

    // Move C down to (100, 80): the notch keeps its place on B -> C (3/4: y = 60).
    await drag(page, info, [100, 60], [100, 80]);
    await page.keyboard.press('Escape');
    image = await grab(page, info.ratio);
    assertMark(image, info, [97, 60], colors['canvas-notch'], 'the notch after the point moved');
    await page.keyboard.press('ControlOrMeta+z');
    image = await grab(page, info.ratio);
    assertMark(image, info, [97, 45], colors['canvas-notch'], 'the notch after undo');
    await page.keyboard.press('ControlOrMeta+Shift+z');
    image = await grab(page, info.ratio);
    assertMark(image, info, [97, 60], colors['canvas-notch'], 'the notch after redo');

    // A reload keeps the marks. (The last change is in storage: "Saving" shows from the change until the write ends.)
    await waitForSaved(page);
    await page.reload();
    await waitForStatus(page, '1 piece');
    await page.waitForFunction(() => document.querySelector('canvas')?.dataset.zoom, null, { timeout: 10_000 });
    info = await canvasInfo(page);
    image = await grab(page, info.ratio);
    assertMark(image, info, [20, 35], colors['canvas-internal'], 'the internal line after the reload');
    assertMark(image, info, [97, 60], colors['canvas-notch'], 'the notch after the reload');
    // The piece is now 100 × 80 mm: the grainline is at its center (50, 40).
    assertMark(image, info, at45([50, 40], 15), colors['axis-warp'], 'the grainline after the reload');
    await page.mouse.click(...pageXY(info, [70, 20]));
    assert.equal(await grainAngle(page), '45.0');
    assert.equal(await text(page, 'line-count'), '1');
    assert.equal(await text(page, 'notch-count'), '1');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Internal line: a click outside the piece adds nothing and says why; Esc cancels; Select edits its points; Delete deletes it', async () => {
    const { context, page, problems } = await openRect();
    const info = await canvasInfo(page);
    const colors = await markColors(page);
    await page.keyboard.press('i');
    await page.mouse.click(...pageXY(info, [-40, 30]));
    await page.locator('.tl-toast__text', { hasText: 'Click inside a piece to start an internal line.' }).waitFor();
    await page.mouse.click(...pageXY(info, [30, 30]));
    await page.mouse.click(...pageXY(info, [-40, 30]));
    await page.locator('.tl-toast__text', { hasText: 'An internal line must stay inside its piece' }).waitFor();
    await page.keyboard.press('Escape');
    await page.getByTestId('draw-hint').getByText(/start an internal line/).waitFor();
    // A line from (30, 30) to (70, 30) with Enter.
    await page.mouse.click(...pageXY(info, [30, 30]));
    await page.mouse.click(...pageXY(info, [70, 30]));
    await page.keyboard.press('Enter');
    await page.getByTestId('line-count').getByText('1').waitFor();
    // Select: drag its end point to (70, 50); a drag out of the piece stops on the outline (y = 60).
    await page.keyboard.press('v');
    await drag(page, info, [70, 30], [70, 50]);
    assert.equal(await page.getByRole('spinbutton', { name: 'Y', exact: true }).inputValue(), '50.0');
    await drag(page, info, [70, 50], [70, 90]);
    assert.equal(await page.getByRole('spinbutton', { name: 'Y', exact: true }).inputValue(), '60.0', 'the line stays in the piece');
    let image = await grab(page, info.ratio);
    assertMark(image, info, [50, 45], colors['canvas-internal'], 'the slanted line');
    // Click on the line: its segment is selected; Delete deletes the line.
    await page.keyboard.press('Escape');
    await page.mouse.click(...pageXY(info, [40, 37.5]));
    await page.getByRole('button', { name: 'Delete internal line' }).waitFor();
    await page.keyboard.press('Delete');
    await page.getByTestId('line-count').getByText('0').waitFor();
    image = await grab(page, info.ratio);
    assertNoMark(image, info, [40, 37.5], colors['canvas-internal'], 'the line is deleted');
    assert.equal(await undoLabel(page), 'Undo delete internal line');
    assert.deepEqual(
      problems.filter((p) => !p.includes('error.outsidePiece')),
      [],
    );
    await context.close();
  });
}
