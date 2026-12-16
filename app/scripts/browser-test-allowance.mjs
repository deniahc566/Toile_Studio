// Browser checks of ticket 07 (seam allowance), run by browser-test.mjs with its helpers.
//
// The piece is an 80 × 60 mm rectangle around the origin (the 2D pane shows about 120 mm across at
// 100 %): (-40, -30), (40, -30), (40, 30), (-40, 30). Its cutting line, 10 mm out by default, is the
// rectangle (-50, -40) to (50, 40), dashed 4 px on and 3 px off in the outline color at 60 %. The
// checks find the line in a band across one side: in each pixel column (or row), the pixel with the
// most outline color.
import assert from 'node:assert/strict';

const RECTANGLE = [[-40, -30], [40, -30], [40, 30], [-40, 30]];
/** Inside RECTANGLE, away from its grainline. */
const INSIDE = [-20, 10];
/** On its top segment. */
const ON_TOP = [-20, -30];

export async function allowanceChecks(h) {
  const { check, openDrawing, drawPiece, waitForStatus, canvasInfo, pageXY, grab, shot, axe, waitForSaved } = h;

  /** canvas-bg and canvas-outline of the theme (sRGB, from the CSS variables), as [r, g, b]. */
  async function colors(page) {
    const hex = await page.evaluate(() => {
      const style = getComputedStyle(document.documentElement);
      return ['canvas-bg', 'canvas-outline'].map((n) => style.getPropertyValue(`--${n}`).trim());
    });
    const [bg, outline] = hex.map((value) => {
      assert.match(value, /^#[0-9a-f]{6}$/i, `not a hex color: ${value}`);
      return [1, 3, 5].map((i) => parseInt(value.slice(i, i + 2), 16));
    });
    return { bg, outline };
  }

  /** How much of the outline color a pixel has, by luminance: 0 is canvas-bg, 1 canvas-outline. */
  function ink(pixel, color) {
    const luminance = ([r, g, b]) => 0.2126 * r + 0.7152 * g + 0.0722 * b;
    return (luminance(pixel) - luminance(color.bg)) / (luminance(color.outline) - luminance(color.bg));
  }

  /**
   * A line across a band of the canvas. `axis` 'x': a horizontal line, looked for in each device
   * pixel column from `along[0]` to `along[1]` mm, between y = `across[0]` and `across[1]` mm; 'y':
   * a vertical line, the other way round. Gives the share of columns with ink (more than 0.2), the
   * number of dashes (runs of such columns), the most ink, and the farthest place of a pixel with
   * ink from `at` (mm across), in mm.
   */
  function lineAcross(image, info, color, axis, along, across, at) {
    const i = axis === 'x' ? 0 : 1;
    const device = (a, b) => pageXY(info, axis === 'x' ? [a, b] : [b, a]).map((v) => v * info.ratio);
    const [from, to] = [Math.ceil(device(along[0], across[0])[i]), Math.floor(device(along[1], across[0])[i])];
    const [low, high] = [device(along[0], across[0])[1 - i], device(along[0], across[1])[1 - i]].sort((a, b) => a - b);
    const expected = device(along[0], at)[1 - i];
    const mmPerDevicePx = 1 / (info.scale * info.ratio);
    let on = 0;
    let runs = 0;
    let last = false;
    let most = 0;
    let off = 0;
    for (let a = from; a <= to; a++) {
      let best = null;
      let value = 0.2;
      for (let b = Math.ceil(low); b <= Math.floor(high); b++) {
        const v = ink(axis === 'x' ? image.at(a, b) : image.at(b, a), color);
        if (v > value) [best, value] = [b, v];
      }
      const hit = best !== null;
      if (hit) {
        on += 1;
        most = Math.max(most, value);
        off = Math.max(off, Math.abs(best + 0.5 - expected) * mmPerDevicePx);
      }
      if (hit && !last) runs += 1;
      last = hit;
    }
    return { share: on / (to - from + 1), runs, most, off };
  }

  /** The four sides of the cutting line of RECTANGLE, `out` mm out (top, right, bottom, left), away from the corners. */
  function sides(image, info, color, [top, right, bottom, left]) {
    return {
      top: lineAcross(image, info, color, 'x', [-30, 30], [-30 - top - 6, -32], -30 - top),
      right: lineAcross(image, info, color, 'y', [-20, 20], [42, 40 + right + 6], 40 + right),
      bottom: lineAcross(image, info, color, 'x', [-30, 30], [32, 30 + bottom + 6], 30 + bottom),
      left: lineAcross(image, info, color, 'y', [-20, 20], [-40 - left - 6, -42], -40 - left),
    };
  }

  /** Fails unless each side is a dashed line at its place (within `reach` mm). */
  function assertDashed(found, reach, label) {
    for (const [side, line] of Object.entries(found)) {
      // Dashes 4 px, gaps 3 px: 57 %, more with the pixels at the ends of the dashes in part.
      assert.ok(line.share > 0.4 && line.share < 0.85, `${label}, ${side}: the line covers ${(line.share * 100).toFixed(0)} %`);
      assert.ok(line.runs >= 6, `${label}, ${side}: ${line.runs} dashes`);
      assert.ok(line.off <= reach, `${label}, ${side}: a pixel of the line is ${line.off.toFixed(2)} mm from its place`);
    }
  }

  /** Fails if a side has a line. */
  function assertNone(found, label) {
    for (const [side, line] of Object.entries(found)) assert.equal(line.share, 0, `${label}: a line at the ${side}`);
  }

  const undoLabel = async (page) => {
    await page.getByRole('button', { name: 'Edit' }).click();
    const item = await page.getByRole('menuitem', { name: /^Undo/ }).innerText();
    await page.keyboard.press('Escape');
    return item.split('\n')[0].trim();
  };

  /** Types `value` in a number field, presses Enter and leaves the field. */
  async function enter(field, value) {
    await field.fill(value);
    await field.press('Enter');
    await field.blur();
  }

  /** A new project at 50 % with RECTANGLE, nothing selected, the Select tool. */
  async function openRectangle() {
    const opened = await openDrawing();
    const { page } = opened;
    await drawPiece(page, RECTANGLE);
    await waitForStatus(page, '1 piece');
    await page.keyboard.press('v');
    await page.keyboard.press('Escape');
    return { ...opened, info: await canvasInfo(page), color: await colors(page) };
  }

  await check('Seam allowance (ticket 07): a new piece has a dashed cutting line 10 mm out (at 100 %, in place within 0.3 mm) in the outline color at 60 %; 0 mm removes it', async () => {
    const { context, page, problems, color } = await openRectangle();
    await page.keyboard.press('+');
    await page.keyboard.press('+');
    await page.waitForFunction(() => Math.abs(Number(document.querySelector('canvas').dataset.zoom) - 1) < 1e-6, null, { timeout: 5_000 });
    const info = await canvasInfo(page);
    let image = await grab(page, info.ratio);
    await shot(page, 'allowance');
    const found = sides(image, info, color, [10, 10, 10, 10]);
    assertDashed(found, 0.3, 'at 100 %');
    for (const [side, line] of Object.entries(found)) {
      assert.ok(line.most > 0.4 && line.most < 0.8, `${side}: the line has ${line.most.toFixed(2)} of the outline color`);
    }
    // Nothing between the outline and the cutting line.
    assert.equal(lineAcross(image, info, color, 'x', [-30, 30], [-38, -32], -35).share, 0, 'nothing 2 to 8 mm out');

    // Seam allowance 0 in the Piece section: no cutting line.
    await page.mouse.click(...pageXY(info, INSIDE));
    const field = page.getByRole('spinbutton', { name: 'Seam allowance', exact: true });
    assert.equal(await field.inputValue(), '10.0');
    await enter(field, '0');
    await page.keyboard.press('Escape');
    image = await grab(page, info.ratio);
    assertNone(sides(image, info, color, [10, 10, 10, 10]), 'seam allowance 0');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Seam allowance: the inspector sets the piece width and a segment\'s own width; undo and redo; a reload keeps them', async () => {
    const { context, page, problems, info, color } = await openRectangle();
    // The piece: 20 mm, one undo step.
    await page.mouse.click(...pageXY(info, INSIDE));
    const field = page.getByRole('spinbutton', { name: 'Seam allowance', exact: true });
    await enter(field, '20');
    assert.equal(await undoLabel(page), 'Undo change seam allowance');
    await page.keyboard.press('Escape');
    let image = await grab(page, info.ratio);
    assertDashed(sides(image, info, color, [20, 20, 20, 20]), 0.6, 'piece 20 mm');

    // The top segment: the piece's value, then 5 mm of its own.
    await page.mouse.click(...pageXY(info, ON_TOP));
    const segment = page.getByRole('spinbutton', { name: 'Segment seam allowance' });
    assert.equal(await segment.inputValue(), '20.0');
    assert.ok(await page.getByText("The piece's value.").isVisible());
    await enter(segment, '5');
    assert.ok(await page.getByText("This segment's own value.").isVisible());
    assert.equal(await undoLabel(page), 'Undo change segment allowance');
    await axe(page, 'the seam allowance of a segment in the inspector');
    await page.keyboard.press('Escape');
    image = await grab(page, info.ratio);
    await shot(page, 'allowance-segment');
    assertDashed(sides(image, info, color, [5, 20, 20, 20]), 0.6, 'top segment 5 mm');

    // Undo, redo (Edit menu).
    await page.keyboard.press('ControlOrMeta+z');
    image = await grab(page, info.ratio);
    assertDashed(sides(image, info, color, [20, 20, 20, 20]), 0.6, 'after undo');
    await page.keyboard.press('ControlOrMeta+Shift+z');
    image = await grab(page, info.ratio);
    assertDashed(sides(image, info, color, [5, 20, 20, 20]), 0.6, 'after redo');

    // A reload keeps both widths.
    await waitForSaved(page);
    await page.reload();
    await waitForStatus(page, '1 piece');
    await page.waitForFunction(() => document.querySelector('canvas')?.dataset.zoom, null, { timeout: 10_000 });
    // The reload zooms to fit the outline: back to 50 % (Zoom to 100 %, Zoom out twice).
    await page.keyboard.press('Shift+0');
    await page.keyboard.press('-');
    await page.keyboard.press('-');
    await page.waitForFunction(() => Math.abs(Number(document.querySelector('canvas').dataset.zoom) - 0.5) < 1e-6, null, { timeout: 5_000 });
    const after = await canvasInfo(page);
    image = await grab(page, after.ratio);
    assertDashed(sides(image, after, color, [5, 20, 20, 20]), 0.6, 'after the reload');
    await page.keyboard.press('v');
    await page.mouse.click(...pageXY(after, ON_TOP));
    assert.equal(await segment.inputValue(), '5.0');
    // Use piece value: the segment has 20 mm again.
    await page.getByRole('button', { name: 'Use piece value' }).click();
    assert.equal(await segment.inputValue(), '20.0');
    assert.ok(await page.getByText("The piece's value.").isVisible());
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Seam allowance: the cutting line follows a dragged point while it moves; undo puts it back', async () => {
    const { context, page, problems, info, color } = await openRectangle();
    // Before: the bottom line ends at x = 50.
    const beyond = (image) => lineAcross(image, info, color, 'x', [55, 75], [32, 46], 40);
    let image = await grab(page, info.ratio);
    assert.equal(beyond(image).share, 0, 'no line beyond the corner before the drag');

    // (40, 30) to (70, 30): the bottom side, 110 mm long now, has its cutting line on to x = 86.
    await page.mouse.move(...pageXY(info, [40, 30]));
    await page.mouse.down();
    await page.mouse.move(...pageXY(info, [70, 30]), { steps: 8 });
    image = await grab(page, info.ratio);
    await shot(page, 'allowance-drag');
    const during = beyond(image);
    assert.ok(during.share > 0.4 && during.off <= 0.6, `the line during the drag: ${JSON.stringify(during)}`);
    await page.mouse.up();
    assert.equal(await undoLabel(page), 'Undo move point');

    await page.keyboard.press('Escape'); // no selection: no measures on the canvas
    await page.keyboard.press('ControlOrMeta+z');
    image = await grab(page, info.ratio);
    assert.equal(beyond(image).share, 0, 'no line beyond the corner after undo');
    assertDashed(sides(image, info, color, [10, 10, 10, 10]), 0.6, 'after undo');
    await page.keyboard.press('ControlOrMeta+Shift+z');
    image = await grab(page, info.ratio);
    assert.ok(beyond(image).share > 0.4, 'the line beyond the corner after redo');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Seam allowance (ticket 28): Zoom to fit shows the whole cutting line of a piece with a 100 mm allowance, also after a reload', async () => {
    const { context, page, problems, info } = await openRectangle();
    await page.mouse.click(...pageXY(info, INSIDE));
    const field = page.getByRole('spinbutton', { name: 'Seam allowance', exact: true });
    await enter(field, '100');
    await page.keyboard.press('Escape');
    // The cutting line is the rectangle (-140, -130) to (140, 130) mm; all of it is in the canvas.
    const inside = async (label) => {
      const now = await canvasInfo(page);
      const [left, top] = pageXY(now, [-140, -130]);
      const [right, bottom] = pageXY(now, [140, 130]);
      const box = await page.getByLabel('2D pattern canvas').boundingBox();
      assert.ok(left >= box.x && top >= box.y && right <= box.x + box.width && bottom <= box.y + box.height,
        `${label}: the cutting line is outside the canvas: ${[left, top, right, bottom]} in ${JSON.stringify(box)}`);
      // And it is the fit, not a small view: it fills at least half of the canvas in one direction.
      assert.ok(Math.max((right - left) / box.width, (bottom - top) / box.height) > 0.5, `${label}: too small`);
    };
    await page.keyboard.press('Shift+0');
    await page.keyboard.press('Shift+1');
    await page.waitForTimeout(300);
    await inside('Zoom to fit');
    await waitForSaved(page);
    await page.reload();
    await waitForStatus(page, '1 piece');
    await page.waitForFunction(() => document.querySelector('canvas')?.dataset.zoom, null, { timeout: 10_000 });
    await page.waitForTimeout(300);
    await inside('after the reload');
    assert.deepEqual(problems, []);
    await context.close();
  });
}
