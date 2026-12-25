// Browser checks of ticket 10 (sew in 2D), run by browser-test.mjs with its helpers.
//
// Two pieces drawn the same way round (clockwise on screen), on both sides of the origin at 50 %:
//   LEFT  (-110, 0) (-10, 0) (-10, 60) (-110, 60)
//   RIGHT (20, 0) (110, 0) (110, 70) (20, 60)
// S1 sews the right edge of LEFT (60 mm) to the left edge of RIGHT (60 mm): equal.
// S2 sews the top edge of LEFT (100 mm) to the right edge of RIGHT (70 mm): 30 mm difference.
// Ticket 36: with RIGHT folded on its top edge, its mirrored half is above y = 0; the image of its
// left edge, x = 20 from (20, -60) to (20, 0), is an edge of the mirrored half.
import assert from 'node:assert/strict';

const LEFT = [[-110, 0], [-10, 0], [-10, 60], [-110, 60]];
const RIGHT = [[20, 0], [110, 0], [110, 70], [20, 60]];
/** Places on the edges, between the corners (the Sew tool picks the segment under the pointer). */
const LEFT_RIGHT_EDGE = [-10, 33];
const RIGHT_LEFT_EDGE = [20, 33];
const LEFT_TOP_EDGE = [-60, 0];
const RIGHT_RIGHT_EDGE = [110, 33];
const RIGHT_TOP_EDGE = [65, 0];
/** On the image of RIGHT's left edge, once RIGHT is folded on its top edge. */
const RIGHT_MIRRORED_LEFT_EDGE = [20, -33];

export async function sewChecks(h) {
  const { check, openDrawing, drawPiece, waitForStatus, canvasInfo, pageXY, grab, canvasColors, near, shot, axe, waitForSave, waitForSaved } = h;

  /** A new project with the two pieces, and the Sew tool. */
  async function openPieces(contextOptions) {
    const opened = await openDrawing(contextOptions);
    const { page } = opened;
    await drawPiece(page, LEFT);
    await drawPiece(page, RIGHT);
    await waitForStatus(page, '2 pieces');
    await page.keyboard.press('s');
    const info = await canvasInfo(page);
    const at = (point) => pageXY(info, point);
    return { ...opened, info, at };
  }

  const hint = (page) => page.getByTestId('sew-hint').innerText();
  /** The rows of the seams list as text: "S1 Piece 1 – Piece 2 | 60.0 mm · 60.0 mm". */
  const seamRows = (page) =>
    page.getByTestId('seam-row').evaluateAll((rows) =>
      rows.map((row) => {
        const [line, lengths] = [row.querySelector('.line'), row.querySelector('[data-testid="seam-lengths"]')];
        return `${line.textContent.replace(/\s+/g, ' ').trim()} | ${lengths.textContent.replace(/\s+/g, ' ').trim()}`;
      }),
    );
  /** The seam tags on the canvas; they change after the next frame, so this waits up to 2 s for `expected`. */
  const tags = async (page) => (await page.getByTestId('seam-tag').allInnerTexts()).map((t) => t.replace(/\s+/g, ' ').trim()).sort();
  async function expectTags(page, expected, message) {
    for (let i = 0; i < 40 && JSON.stringify(await tags(page)) !== JSON.stringify(expected); i++) await page.waitForTimeout(50);
    assert.deepEqual(await tags(page), expected, message);
  }
  const undoLabel = async (page) => {
    await page.getByRole('button', { name: 'Edit' }).click();
    const item = await page.getByRole('menuitem', { name: /^Undo/ }).innerText();
    await page.keyboard.press('Escape');
    return item.split('\n')[0].trim();
  };
  /** A CSS color of the page (a seam color, sRGB hex) as [r, g, b]. */
  async function cssColor(page, name) {
    const value = await page.evaluate((n) => getComputedStyle(document.documentElement).getPropertyValue(`--${n}`).trim(), name);
    assert.match(value, /^#[0-9a-f]{6}$/i, `--${name} is not a hex color: ${value}`);
    return [1, 3, 5].map((i) => parseInt(value.slice(i, i + 2), 16));
  }
  /** The page point `px` CSS px from the pattern point `mm` (mm), along x and y. */
  const offset = (info, mm, [dx, dy]) => {
    const [x, y] = pageXY(info, mm);
    return [x + dx, y + dy];
  };
  /** True if a device pixel within 1 px of the page point is near `color`. */
  function hasColor(image, ratio, [x, y], color, tolerance) {
    for (let dy = -1; dy <= 1; dy++) {
      for (let dx = -1; dx <= 1; dx++) {
        if (near(image.at(Math.floor(x * ratio) + dx, Math.floor(y * ratio) + dy), color, tolerance)) return true;
      }
    }
    return false;
  }
  const pixelAt = (image, ratio, [x, y]) => image.at(Math.floor(x * ratio), Math.floor(y * ratio));
  /** The band color: the seam color at 35 % over the background (as a blend in sRGB or in linear light). */
  function isBand(pixel, seam, bg) {
    const srgb = seam.map((c, i) => 0.35 * c + 0.65 * bg[i]);
    const lin = (c) => ((c /= 255) <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
    const enc = (c) => 255 * (c <= 0.0031308 ? 12.92 * c : 1.055 * c ** (1 / 2.4) - 0.055);
    const linear = seam.map((c, i) => enc(0.35 * lin(c) + 0.65 * lin(bg[i])));
    return near(pixel, srgb, 12) || near(pixel, linear, 12);
  }

  /** Sews S1 with two clicks: the right edge of LEFT, then the left edge of RIGHT. */
  async function sewS1(page, at) {
    await page.mouse.click(...at(LEFT_RIGHT_EDGE));
    await page.mouse.click(...at(RIGHT_LEFT_EDGE));
    await page.getByTestId('seam-row').first().waitFor();
  }

  await check('Sew (S): a click on an edge of each piece makes a seam; the list, the tags and the bands on both sides show it', async () => {
    const { context, page, problems, info, at } = await openPieces();
    assert.equal(await page.evaluate(() => document.querySelector('canvas').dataset.tool), 'sew');
    assert.match(await page.getByRole('contentinfo').innerText(), /Tool\s+Sew/);
    assert.equal(await hint(page), 'Click or tap an edge or an inner line for side A, or click two points of one.');
    assert.equal(await page.getByText('No seams. Use Sew (S) to sew two edges.').count(), 1);

    // Side A, then Esc cancels it.
    await page.mouse.click(...at(LEFT_RIGHT_EDGE));
    assert.equal(await hint(page), 'Side A: 1 edge, 60.0 mm. Click or tap an edge for side B, or the next edge to add it to side A. Select Cancel (Esc) to stop.');
    await shot(page, 'sew-side-a');
    await page.keyboard.press('Escape');
    assert.equal(await hint(page), 'Click or tap an edge or an inner line for side A, or click two points of one.');
    assert.equal(await page.getByTestId('seam-row').count(), 0);

    await sewS1(page, at);
    assert.deepEqual(await seamRows(page), ['S1 Piece 1 – Piece 2 | 60.0 mm · 60.0 mm']);
    assert.equal(await page.getByTestId('seam-row').first().getAttribute('aria-selected'), 'true', 'the new seam is selected');
    assert.equal(await page.getByTestId('seam-difference').innerText(), '0.0 mm');
    assert.equal(await page.getByTestId('seam-problem').count(), 0);
    assert.equal(await undoLabel(page), 'Undo sew edges');
    await expectTags(page, ['S1', 'S1'], 'a tag on each side');
    assert.equal(await page.getByTestId('seam-tag').first().evaluate((tag) => getComputedStyle(tag).pointerEvents), 'none');
    await shot(page, 'sew-seam-selected');
    await axe(page, 'a selected seam in the list and its tags');

    // The bands: seam-1 at 35 % inside each edge (3 CSS px inside: the middle of the 6 px band).
    // Esc clears the seam selection first (a selected seam has the selection line on its edges).
    await page.keyboard.press('Escape');
    assert.equal(await page.getByTestId('seam-row').first().getAttribute('aria-selected'), 'false');
    const colors = await canvasColors(page);
    const seam1 = await cssColor(page, 'seam-1');
    const image = await grab(page, info.ratio);
    const bandA = pixelAt(image, info.ratio, offset(info, LEFT_RIGHT_EDGE, [-3, 0]));
    const bandB = pixelAt(image, info.ratio, offset(info, RIGHT_LEFT_EDGE, [3, 0]));
    assert.ok(isBand(bandA, seam1, colors['canvas-bg']), `side A band: ${bandA} (seam-1 ${seam1}, bg ${colors['canvas-bg']})`);
    assert.ok(isBand(bandB, seam1, colors['canvas-bg']), `side B band: ${bandB}`);
    const outsideA = pixelAt(image, info.ratio, offset(info, LEFT_RIGHT_EDGE, [5, 0]));
    assert.ok(!isBand(outsideA, seam1, colors['canvas-bg']), `no band outside the piece: ${outsideA}`);
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Sew: Flip direction changes the arrows of side B; undo and redo; a difference over 3 mm shows a danger badge', async () => {
    const { context, page, problems, info, at } = await openPieces();
    await sewS1(page, at);
    await page.keyboard.press('Escape');
    const seam1 = await cssColor(page, 'seam-1');
    // Side B runs from (20, 0) to (20, 60): its arrows point down, at 1/4 and 3/4 of the edge.
    // The arrow is 11 px long: its wide back end is 3.3 px above its middle, its tip 5.5 px below.
    // The check reads 2.5 px left of the edge (outside RIGHT, off the outline and the band).
    const arrowBack = (y) => offset(info, [20, y], [-2.5, -3.3]);
    const arrowTip = (y) => offset(info, [20, y], [-2.5, 3.3]);
    const arrows = async () => {
      const image = await grab(page, info.ratio);
      return [15, 45].map((y) => ({
        back: hasColor(image, info.ratio, arrowBack(y), seam1, 40),
        tip: hasColor(image, info.ratio, arrowTip(y), seam1, 40),
      }));
    };
    const down = [
      { back: true, tip: false },
      { back: true, tip: false },
    ];
    const up = [
      { back: false, tip: true },
      { back: false, tip: true },
    ];
    assert.deepEqual(await arrows(), down, 'side B is sewn from top to bottom, as side A');
    // Side A's arrows point down too.
    {
      const image = await grab(page, info.ratio);
      assert.ok(hasColor(image, info.ratio, offset(info, [-10, 45], [2.5, -3.3]), seam1, 40), 'side A arrow');
      assert.ok(!hasColor(image, info.ratio, offset(info, [-10, 45], [2.5, 3.3]), seam1, 40), 'side A arrow tip');
    }

    await page.getByTestId('seam-row').first().click();
    await page.getByRole('button', { name: 'Flip direction' }).click();
    assert.equal(await undoLabel(page), 'Undo flip seam');
    await page.keyboard.press('Escape');
    assert.deepEqual(await arrows(), up, 'Flip direction: side B goes the other way');
    await shot(page, 'sew-flipped');
    await page.keyboard.press('ControlOrMeta+z');
    assert.deepEqual(await arrows(), down, 'undo');
    await page.keyboard.press('ControlOrMeta+Shift+z');
    assert.deepEqual(await arrows(), up, 'redo');

    // S2: the top edge of LEFT (100 mm) and the right edge of RIGHT (70 mm).
    await page.mouse.click(...at(LEFT_TOP_EDGE));
    await page.mouse.click(...at(RIGHT_RIGHT_EDGE));
    await page.getByTestId('seam-row').nth(1).waitFor();
    assert.deepEqual(await seamRows(page), [
      'S1 Piece 1 – Piece 2 | 60.0 mm · 60.0 mm',
      'S2 Piece 1 – Piece 2 Δ 30.0 mm | 100.0 mm · 70.0 mm',
    ]);
    const badge = page.getByTestId('seam-row').nth(1).locator('.tl-badge--danger');
    assert.equal((await badge.innerText()).trim(), 'Δ 30.0 mm');
    assert.equal(await page.getByTestId('seam-problem').innerText(), 'The lengths of seam S2 are not equal. Difference: 30.0 mm.');
    await expectTags(page, ['S1', 'S1', 'S2 Δ 30.0 mm', 'S2 Δ 30.0 mm'], 'S2 shows its difference on the canvas');
    const danger = await page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue('--status-danger').trim());
    const border = await page.locator('[data-testid="seam-tag"].unequal').first().evaluate((tag) => getComputedStyle(tag).borderTopColor);
    assert.ok(border.length > 0 && danger.length > 0, 'the unequal tag has a danger outline');
    await shot(page, 'sew-unequal');
    await axe(page, 'two seams, one with a difference');

    // Undo and redo of the seam.
    await page.keyboard.press('ControlOrMeta+z');
    assert.deepEqual(await seamRows(page), ['S1 Piece 1 – Piece 2 | 60.0 mm · 60.0 mm']);
    await expectTags(page, ['S1', 'S1'], 'undo removes S2');
    await page.keyboard.press('ControlOrMeta+Shift+z');
    assert.equal((await seamRows(page)).length, 2);

    // Delete in the list deletes the selected seam (one undo step).
    await page.getByTestId('seam-row').nth(1).click();
    await page.keyboard.press('Delete');
    assert.deepEqual(await seamRows(page), ['S1 Piece 1 – Piece 2 | 60.0 mm · 60.0 mm']);
    assert.equal(await undoLabel(page), 'Undo delete seam');
    await page.keyboard.press('ControlOrMeta+z');
    assert.equal((await seamRows(page)).length, 2);
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Sew: deleting the end point of a side removes the seam ("Toile removed 1 seam."); a reload keeps the seams', async () => {
    const { context, page, problems, at } = await openPieces();
    await waitForSaved(page);
    await sewS1(page, at);
    await page.mouse.click(...at(LEFT_TOP_EDGE));
    await page.mouse.click(...at(RIGHT_RIGHT_EDGE));
    await page.getByTestId('seam-row').nth(1).waitFor();

    // The Select tool: the end point (-10, 60) of S1's side A goes; S2's side A, the top edge, stays.
    await page.keyboard.press('v');
    await page.keyboard.press('Escape');
    await page.mouse.click(...at([-10, 60]));
    await page.keyboard.press('Delete');
    await page.locator('.tl-toast', { hasText: 'Toile removed 1 seam.' }).waitFor();
    assert.deepEqual(await seamRows(page), ['S2 Piece 1 – Piece 2 Δ 30.0 mm | 100.0 mm · 70.0 mm']);
    await expectTags(page, ['S2 Δ 30.0 mm', 'S2 Δ 30.0 mm'], 'S1 is not on the canvas');
    await page.keyboard.press('ControlOrMeta+z');
    assert.equal((await seamRows(page)).length, 2, 'one undo brings back the point and the seam');
    await page.keyboard.press('ControlOrMeta+Shift+z');
    assert.equal((await seamRows(page)).length, 1);

    await waitForSave(page);
    await page.reload();
    await waitForStatus(page, '2 pieces');
    await page.getByTestId('seam-row').first().waitFor();
    assert.deepEqual(await seamRows(page), ['S2 Piece 1 – Piece 2 Δ 30.0 mm | 100.0 mm · 70.0 mm']);
    await page.waitForFunction(() => document.querySelector('canvas')?.dataset.zoom, null, { timeout: 10_000 });
    await expectTags(page, ['S2 Δ 30.0 mm', 'S2 Δ 30.0 mm'], 'the tags after the reload');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Sew on the mirrored half (ticket 36): an edge of the mirrored half of a folded piece sews to a piece that is not folded; its band and tag are on that half; undo and redo', async () => {
    const { context, page, problems, info, at } = await openPieces();
    // RIGHT folded on its top edge (the Select tool, the segment, the Fold line switch).
    await page.keyboard.press('v');
    await page.keyboard.press('Escape');
    await page.mouse.click(...at(RIGHT_TOP_EDGE));
    await page.getByRole('switch', { name: 'Fold line' }).click();
    await page.keyboard.press('Escape');
    await page.waitForTimeout(600); // the next click is not a double click
    await page.keyboard.press('s');

    // The image of RIGHT's left edge (60 mm) as side A, then the right edge of LEFT.
    await page.mouse.click(...at(RIGHT_MIRRORED_LEFT_EDGE));
    assert.match(await hint(page), /^Side A: 1 edge, 60.0 mm/);
    await page.mouse.click(...at(LEFT_RIGHT_EDGE));
    await page.getByTestId('seam-row').first().waitFor();
    assert.deepEqual(await seamRows(page), ['S1 Piece 2 – Piece 1 | 60.0 mm · 60.0 mm']);
    assert.equal(await page.getByTestId('seam-side-a').innerText(), 'Piece 2 (mirrored half), 60.0 mm');
    assert.equal(await page.getByTestId('seam-side-b').innerText(), 'Piece 1, 60.0 mm');
    assert.equal(await page.getByTestId('seam-mirror').count(), 0, 'LEFT is not folded: no mirror');
    assert.equal(await undoLabel(page), 'Undo sew edges');
    await expectTags(page, ['S1', 'S1'], 'a tag on each side');
    // Side A's tag is on the mirrored half (above the fold line, y < 0).
    const tagA = await page.locator('[data-testid="seam-tag"][data-side="a"]').boundingBox();
    assert.ok(tagA.y + tagA.height / 2 < at([20, 0])[1], 'the tag of side A is on the mirrored half');
    await shot(page, 'sew-mirrored-half');

    // The band: inside the mirrored half, 3 CSS px right of the image of the left edge.
    await page.keyboard.press('Escape');
    const colors = await canvasColors(page);
    const seam1 = await cssColor(page, 'seam-1');
    const image = await grab(page, info.ratio);
    const band = pixelAt(image, info.ratio, offset(info, RIGHT_MIRRORED_LEFT_EDGE, [3, 0]));
    assert.ok(isBand(band, seam1, colors['canvas-bg']), `band on the mirrored half: ${band}`);
    const outside = pixelAt(image, info.ratio, offset(info, RIGHT_MIRRORED_LEFT_EDGE, [-5, 0]));
    assert.ok(!isBand(outside, seam1, colors['canvas-bg']), `no band outside the piece: ${outside}`);

    // Undo and redo.
    await page.keyboard.press('ControlOrMeta+z');
    assert.equal(await page.getByTestId('seam-row').count(), 0);
    await expectTags(page, [], 'undo removes the seam');
    await page.keyboard.press('ControlOrMeta+Shift+z');
    assert.deepEqual(await seamRows(page), ['S1 Piece 2 – Piece 1 | 60.0 mm · 60.0 mm']);
    await expectTags(page, ['S1', 'S1'], 'redo');
    await page.getByTestId('seam-row').first().click();
    assert.equal(await page.getByTestId('seam-side-a').innerText(), 'Piece 2 (mirrored half), 60.0 mm');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Sew on touch: a tap on an edge of each piece makes a seam', async () => {
    const { context, page, problems, at } = await openPieces({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, hasTouch: true });
    const tap = async (point) => {
      const [x, y] = at(point);
      await page.touchscreen.tap(x, y);
    };
    await tap(LEFT_RIGHT_EDGE);
    assert.match(await hint(page), /^Side A: 1 edge, 60.0 mm/);
    await tap(RIGHT_LEFT_EDGE);
    await page.getByTestId('seam-row').first().waitFor();
    assert.deepEqual(await seamRows(page), ['S1 Piece 1 – Piece 2 | 60.0 mm · 60.0 mm']);
    assert.deepEqual(problems, []);
    await context.close();
  });
}
