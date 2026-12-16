// Browser checks of ticket 14 (arrangement: pieces on the avatar), run by browser-test.mjs with its
// helpers. The piece is a 160 × 120 mm rectangle. The 3D canvas shows the placement points as
// HTML markers (data-point) at the positions that Rust projects with the camera, so a tap at a
// marker is a tap at the point. The checks read the canvas pixels from page screenshots: the
// placed piece is the cloth color (brand-ecru, a near white, with a gilt tint and outline where
// selected), the avatar is neutral gray.
import assert from 'node:assert/strict';

const RECT = [[-80, -60], [80, -60], [80, 60], [-80, 60]];
const CANVAS_3D = 'canvas[aria-label="3D view canvas"]';

export async function arrangeChecks(h) {
  const { check, openDrawing, drawPiece, waitForStatus, afterFrames, decodePng, shot, axe, waitForSaved } = h;

  /** A new project with RECT (selected, Select tool) and the avatar in the 3D view. */
  async function openRect() {
    const opened = await openDrawing();
    const { page } = opened;
    await drawPiece(page, RECT);
    await waitForStatus(page, '1 piece');
    await page.keyboard.press('v');
    await waitForAvatar(page);
    return opened;
  }

  async function waitForAvatar(page) {
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.avatar === 'ready', CANVAS_3D, { timeout: 15_000 });
  }

  /** Waits until the 3D canvas has drawn `count` placed pieces (they need a mesh first). */
  async function waitForPlaced(page, count) {
    await page.waitForFunction(
      ([sel, n]) => document.querySelector(sel)?.dataset.placed === String(n),
      [CANVAS_3D, count],
      { timeout: 20_000 },
    );
    await afterFrames(page);
  }

  /** The page position of a placement point (the center of its marker), or null if it does not show. */
  async function marker(page, key) {
    const box = await page.locator(`[data-point="${key}"]`).boundingBox();
    return box && { x: box.x + box.width / 2, y: box.y + box.height / 2 };
  }

  /** A screenshot; `at(x, y)` takes page CSS px. */
  async function picture(page) {
    await afterFrames(page);
    const ratio = await page.evaluate(() => devicePixelRatio);
    const image = decodePng(await page.screenshot());
    return { at: (x, y) => image.at(Math.floor(x * ratio), Math.floor(y * ratio)) };
  }

  /** Mean absolute difference (0–255) of two pictures in a square of ±`half` px around `c`. */
  function difference(a, b, c, half = 60) {
    let sum = 0;
    let count = 0;
    for (let dy = -half; dy <= half; dy += 4) {
      for (let dx = -half; dx <= half; dx += 4) {
        const p = a.at(c.x + dx, c.y + dy);
        const q = b.at(c.x + dx, c.y + dy);
        sum += (Math.abs(p[0] - q[0]) + Math.abs(p[1] - q[1]) + Math.abs(p[2] - q[2])) / 3;
        count++;
      }
    }
    return sum / count;
  }

  /** True for the selected cloth (the gilt tint makes it warm, not the neutral gray of the avatar and the ground). */
  const isCloth = ([r, , b]) => r - b >= 10 && r > 90;
  /** True for a neutral gray. */
  const isGray = ([r, g, b]) => Math.max(r, g, b) - Math.min(r, g, b) <= 8;

  /** The cloth pixels in a square of ±`half` CSS px around `c`: how many, their bounds and their middle. */
  function cloth(picture, c, half = 110) {
    let count = 0;
    let [minX, minY, maxX, maxY, sumX, sumY] = [Infinity, Infinity, -Infinity, -Infinity, 0, 0];
    for (let y = c.y - half; y <= c.y + half; y++) {
      for (let x = c.x - half; x <= c.x + half; x++) {
        if (!isCloth(picture.at(x, y))) continue;
        count++;
        sumX += x;
        sumY += y;
        [minX, minY, maxX, maxY] = [Math.min(minX, x), Math.min(minY, y), Math.max(maxX, x), Math.max(maxY, y)];
      }
    }
    return { count, width: maxX - minX + 1, height: maxY - minY + 1, x: sumX / count, y: sumY / count };
  }
  const describe = (c) => `${c.count} px, ${c.width} × ${c.height}, middle (${c.x.toFixed(1)}, ${c.y.toFixed(1)})`;

  const undoLabel = async (page) => {
    await page.getByRole('button', { name: 'Edit' }).click();
    const item = await page.getByRole('menuitem', { name: /^Undo/ }).innerText();
    await page.keyboard.press('Escape');
    // The open menu blocks pointer events on the page: the next tap must wait until it is closed.
    await page.getByRole('menu').waitFor({ state: 'detached' });
    await page.waitForFunction(() => getComputedStyle(document.body).pointerEvents !== 'none');
    return item.split('\n')[0].trim();
  };
  const pane3d = (page) => page.getByRole('region', { name: '3D view' });

  /** Types a value in an inspector field (Enter applies it). */
  async function setField(page, name, value) {
    const field = page.getByRole('spinbutton', { name, exact: true });
    await field.fill(String(value));
    await field.press('Enter');
  }

  await check('Placement (ticket 14): tap Front torso, the selected piece shows on the avatar; offset, rotation and a drag change it; undo, redo, remove, reload', async () => {
    const { context, page, problems } = await openRect();
    const canvas = page.locator(CANVAS_3D);
    assert.equal(await canvas.getAttribute('data-placed'), '0');

    // The selected piece is not on the avatar: the placement points show. From the front the back points are hidden.
    await page.locator('[data-point="torso-front"]').waitFor({ timeout: 10_000 });
    assert.equal(await pane3d(page).getByTestId('placement-hint').innerText(), 'Tap a placement point to put the selected piece on the avatar.');
    assert.equal(await page.locator('[data-point="torso-back"]').count(), 0, 'the back point faces away');
    assert.ok((await page.locator('[data-point]').count()) >= 4);
    await axe(page, 'placement points');
    await shot(page, 'arrange-points');
    const point = await marker(page, 'torso-front');
    assert.ok(point);

    // Tap the point: the piece goes there (one undo step), and the points hide (the selection is on the avatar).
    await page.mouse.click(point.x, point.y);
    await waitForPlaced(page, 1);
    assert.equal(await page.locator('[data-point]').count(), 0);
    assert.equal(await undoLabel(page), 'Undo place piece');
    const placed = await picture(page);
    const first = cloth(placed, point);
    // A 160 × 120 mm piece: wider than high, around the point.
    assert.ok(first.count > 400 && first.width > first.height, `the placed piece: ${describe(first)}`);
    assert.ok(Math.hypot(first.x - point.x, first.y - point.y) < 12, `the piece is at the point: ${describe(first)}`);
    await shot(page, 'arrange-placed');

    // The inspector shows the placement.
    const inspector = page.getByRole('complementary');
    await inspector.getByText('Front torso').waitFor();
    const offsetValue = () => page.getByRole('spinbutton', { name: 'Offset from the body', exact: true }).inputValue();
    assert.equal(await offsetValue(), '30.0');

    // A drag on the selected piece moves it on the avatar (one undo step); undo puts it back.
    await page.mouse.move(point.x, point.y);
    await page.mouse.down();
    for (let i = 1; i <= 6; i++) await page.mouse.move(point.x + 6 * i, point.y - 3 * i);
    await page.mouse.up();
    const dragged = cloth(await picture(page), point);
    assert.ok(dragged.x - first.x > 20 && first.y - dragged.y > 8, `the drag moved the piece: ${describe(first)} -> ${describe(dragged)}`);
    assert.equal(await undoLabel(page), 'Undo change placement');
    const undo = page.getByRole('button', { name: 'Undo', exact: true });
    await undo.click();
    assert.ok(difference(placed, await picture(page), point) < 1.5, 'undo puts the piece back');

    // Offset and rotation in the inspector change the piece: farther from the body it is larger; turned by 90° it is higher than wide.
    await setField(page, 'Offset from the body', 300);
    const farPicture = await picture(page);
    const far = cloth(farPicture, point);
    assert.ok(far.count > first.count * 1.1, `offset 300 mm: ${describe(first)} -> ${describe(far)}`);
    assert.equal(await undoLabel(page), 'Undo change placement');
    await setField(page, 'Rotation on the avatar', 90);
    const turned = cloth(await picture(page), point);
    assert.ok(turned.height > turned.width, `rotation 90°: ${describe(turned)}`);

    // Undo twice: as placed; redo: the offset again.
    await undo.click();
    await undo.click();
    assert.ok(difference(placed, await picture(page), point) < 1.5, 'undo gives the first placement');
    assert.equal(await offsetValue(), '30.0');
    await page.getByRole('button', { name: 'Redo', exact: true }).click();
    assert.ok(difference(farPicture, await picture(page), point) < 1.5, 'redo gives the offset again');
    assert.equal(await offsetValue(), '300.0');

    // Remove from avatar: the 3D view shows no piece; undo puts it back.
    await inspector.getByRole('button', { name: 'Remove from avatar' }).click();
    await waitForPlaced(page, 0);
    assert.equal(await undoLabel(page), 'Undo remove from avatar');
    // The selected piece is not on the avatar again: the points show again. Next to the marker, the avatar is gray.
    await page.locator('[data-point="torso-front"]').waitFor();
    const removed = await picture(page);
    const beside = { x: point.x - 15, y: point.y + 10 };
    assert.ok(isGray(removed.at(beside.x, beside.y)), `no cloth after Remove: ${removed.at(beside.x, beside.y)}`);
    await undo.click();
    await waitForPlaced(page, 1);
    assert.equal(await offsetValue(), '300.0');

    // A reload keeps the placement (the file has it), and the 3D view meshes and draws the piece again.
    await waitForSaved(page);
    await page.reload();
    await waitForStatus(page, '1 piece');
    await waitForAvatar(page);
    await waitForPlaced(page, 1);
    // Nothing is selected now (no highlight): the cloth is brand-ecru, much lighter than the gray avatar.
    const unselected = await picture(page);
    assert.ok(difference(removed, unselected, point) > 10, 'the reloaded piece shows on the avatar');
    // Selected again, it has the same place and size as before the reload.
    await page.getByRole('treeitem', { name: 'Piece 1' }).click();
    const reloaded = cloth(await picture(page), point);
    assert.ok(Math.abs(reloaded.count - far.count) < far.count * 0.2, `the reloaded placement: ${describe(far)} -> ${describe(reloaded)}`);
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Show placement points (3D pane): the markers show and hide; a tap without a selection tells what to do; a tap on the piece selects it', async () => {
    const { context, page, problems } = await openRect();
    // Place the selected piece with the inspector (the point for its name), then clear the selection.
    await page.getByRole('complementary').getByRole('button', { name: 'Place on avatar' }).click();
    await waitForPlaced(page, 1);
    await page.keyboard.press('Escape');
    assert.equal(await page.locator('[data-point]').count(), 0);

    const toggle = pane3d(page).getByRole('button', { name: 'Show placement points' });
    await toggle.click();
    assert.equal(await toggle.getAttribute('aria-pressed'), 'true');
    await page.locator('[data-point="torso-front"]').waitFor();
    assert.equal(await pane3d(page).getByTestId('placement-hint').innerText(), 'Select a piece. Then tap a placement point.');
    const front = await marker(page, 'torso-front');
    const arm = await marker(page, 'arm-left');
    assert.ok(arm, 'the left arm point shows from the front');
    // Without a selection, a tap on a point does nothing but say why.
    await page.mouse.click(arm.x, arm.y);
    await afterFrames(page);
    assert.equal(await undoLabel(page), 'Undo place piece');
    // A tap on the placed piece (not on a point) selects it; a tap on a point then moves it there.
    await page.mouse.click(front.x - 12, front.y + 8);
    await page.getByRole('complementary').getByText('Front torso').waitFor();
    await page.mouse.click(arm.x, arm.y);
    await page.getByRole('complementary').getByText('Left arm').waitFor();
    assert.equal(await undoLabel(page), 'Undo place piece');
    await toggle.click();
    assert.equal(await page.locator('[data-point]').count(), 0);
    assert.deepEqual(problems, []);
    await context.close();
  });
}
