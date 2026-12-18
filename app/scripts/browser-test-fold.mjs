// Browser checks of ticket 09 (symmetric piece, fold line), run by browser-test.mjs with its
// helpers.
//
// The piece is the right half of a bodice at 50 %: centre front neck (0, -50), neck side (40, -60),
// shoulder (90, -40), side hem (90, 70), centre front hem (0, 70). Its last segment, x = 0 from
// (0, 70) up to (0, -50), is the centre front: it becomes the fold line. Points snap to the grid.
// Ticket 36: an older file (version 9) with seams between folded pieces opens unchanged.
import assert from 'node:assert/strict';
import { openProjectFile, sampleFile } from './node-engine.mjs';

const HALF = [[0, -50], [40, -60], [90, -40], [90, 70], [0, 70]];
/** The area of HALF, cm² (the shoelace formula: 11 000 mm²). */
const HALF_AREA = 110;

export async function foldChecks(h) {
  const { check, openDrawing, drawPiece, waitForStatus, canvasInfo, pageXY, grab, near, shot, axe, waitForSaved } = h;

  /** The colors of the theme (sRGB, from the CSS variables), as [r, g, b]. */
  async function colors(page) {
    const names = ['canvas-bg', 'canvas-outline', 'canvas-internal', 'canvas-mesh', 'selection-line'];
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

  /** True if a device pixel within `reach` of the point (mm) is about `color` (thin lines cover part of a pixel). */
  function hasMark(image, info, point, color, reach = 2) {
    const [x, y] = pageXY(info, point);
    for (let dy = -reach; dy <= reach; dy++) {
      for (let dx = -reach; dx <= reach; dx++) {
        if (near(image.at(Math.floor(x * info.ratio) + dx, Math.floor(y * info.ratio) + dy), color, 24)) return true;
      }
    }
    return false;
  }

  /**
   * True if `pixel` is `color` over `background` at more than half (a 1 px line between two device
   * pixels covers each of them in part).
   */
  function covers(pixel, color, background) {
    const line = color.map((v, i) => v - background[i]);
    const seen = pixel.map((v, i) => v - background[i]);
    const t = line.reduce((sum, v, i) => sum + v * seen[i], 0) / line.reduce((sum, v) => sum + v * v, 0);
    const rest = Math.hypot(...seen.map((v, i) => v - t * line[i]));
    return t > 0.5 && rest < 20;
  }

  /**
   * The fold line along x = 0 from y0 to y1 mm: the share of device pixel rows with the color
   * (within a pixel of the line), and the number of dashes (runs of such rows).
   */
  function dashesAlong(image, info, color, background, [y0, y1]) {
    const x = Math.floor(pageXY(info, [0, 0])[0] * info.ratio);
    const top = Math.ceil(pageXY(info, [0, y0])[1] * info.ratio);
    const bottom = Math.floor(pageXY(info, [0, y1])[1] * info.ratio);
    let on = 0;
    let runs = 0;
    let last = false;
    for (let y = top; y < bottom; y++) {
      const hit = [-1, 0, 1].some((dx) => covers(image.at(x + dx, y), color, background));
      if (hit) on += 1;
      if (hit && !last) runs += 1;
      last = hit;
    }
    return { share: on / (bottom - top), runs };
  }

  /**
   * The share of device pixel rows along x = 0 from y0 to y1 mm with a pixel of about `color`
   * itself. A solid outline has such pixels; a dashed line in a lighter ink of the same hue does
   * not, although `covers` can count it (in Ecru, indigo 500 lies between the paper and indigo 900).
   */
  function solidAlong(image, info, color, [y0, y1]) {
    const x = Math.floor(pageXY(info, [0, 0])[0] * info.ratio);
    const top = Math.ceil(pageXY(info, [0, y0])[1] * info.ratio);
    const bottom = Math.floor(pageXY(info, [0, y1])[1] * info.ratio);
    let on = 0;
    for (let y = top; y < bottom; y++) {
      if ([-1, 0, 1].some((dx) => near(image.at(x + dx, y), color, 24))) on += 1;
    }
    return on / (bottom - top);
  }

  /** The share of device pixels with `color` in a rectangle (mm, [x0, y0, x1, y1]). */
  function share(image, info, color, [x0, y0, x1, y1]) {
    const [left, top] = pageXY(info, [x0, y0]).map((v) => Math.ceil(v * info.ratio));
    const [right, bottom] = pageXY(info, [x1, y1]).map((v) => Math.floor(v * info.ratio));
    let hits = 0;
    for (let y = top; y < bottom; y++) {
      for (let x = left; x < right; x++) if (near(image.at(x, y), color, 6)) hits += 1;
    }
    return hits / ((right - left) * (bottom - top));
  }

  const area = async (page) => parseFloat(await page.getByTestId('piece-area').innerText());
  const width = async (page) => parseFloat(await page.getByTestId('piece-width').innerText());
  const undoLabel = async (page) => {
    await page.getByRole('button', { name: 'Edit' }).click();
    const item = await page.getByRole('menuitem', { name: /^Undo/ }).innerText();
    await page.keyboard.press('Escape');
    return item.split('\n')[0].trim();
  };

  /** Presses the mouse at `from` (mm), moves it to `to` in steps and releases it. */
  async function drag(page, info, from, to) {
    await page.mouse.move(...pageXY(info, from));
    await page.mouse.down();
    await page.mouse.move(...pageXY(info, to), { steps: 8 });
    await page.mouse.up();
  }

  /** A new project with HALF, the Select tool; `fold`: its centre front made the fold line with the inspector switch. */
  async function openHalf({ fold = true } = {}) {
    const opened = await openDrawing();
    const { page } = opened;
    await drawPiece(page, HALF);
    await waitForStatus(page, '1 piece');
    await page.keyboard.press('v');
    await page.keyboard.press('Escape');
    const info = await canvasInfo(page);
    if (fold) {
      await page.mouse.click(...pageXY(info, [0, 10]));
      await page.getByRole('switch', { name: 'Fold line' }).click();
      await page.keyboard.press('Escape');
      // A next click at (0, 10) within 500 ms would be a double click (DOUBLE_CLICK_TIME): it adds a
      // point on the fold segment, which removes the fold.
      await page.waitForTimeout(600);
    }
    return { ...opened, info, color: await colors(page) };
  }

  await check('Fold line (ticket 09): a straight segment becomes the fold line; the mirrored half and the dash-dot fold line draw; the inspector shows the full piece; a reload keeps it', async () => {
    const { context, page, problems, info, color } = await openHalf({ fold: false });
    let image = await grab(page, info.ratio);
    assert.ok(!hasMark(image, info, [-90, 25], color['canvas-outline']), 'no mirrored half before the fold');

    // Select the centre front segment: the Segment section has the Fold line switch, off.
    await page.mouse.click(...pageXY(info, [0, 10]));
    const toggle = page.getByRole('switch', { name: 'Fold line' });
    assert.equal(await toggle.getAttribute('aria-checked'), 'false');
    assert.equal(await area(page), HALF_AREA);
    assert.equal(await width(page), 90);
    await toggle.click();
    assert.equal(await toggle.getAttribute('aria-checked'), 'true');
    assert.equal(await undoLabel(page), 'Undo set fold line');
    // The inspector measures the full piece: twice the area, twice the width.
    assert.equal(await area(page), 2 * HALF_AREA);
    assert.equal(await width(page), 180);
    assert.ok(await page.getByText('Mirrored on its fold line.').isVisible());
    await axe(page, 'the Fold line switch and the folded piece in the inspector');

    // The mirrored half in the outline color: its side (x = -90) and its shoulder. The fold line is
    // dashed (dash, gap, dot, gap) in the internal line color, and is not an outline any more.
    await page.keyboard.press('Escape');
    image = await grab(page, info.ratio);
    await shot(page, 'fold-line');
    assert.ok(hasMark(image, info, [-90, 25], color['canvas-outline']), 'the mirrored side');
    assert.ok(hasMark(image, info, [-65, -50], color['canvas-outline']), 'the mirrored shoulder');
    const fold = dashesAlong(image, info, color['canvas-internal'], color['canvas-bg'], [-40, 60]);
    assert.ok(fold.share > 0.25 && fold.share < 0.95, `the fold line covers ${(fold.share * 100).toFixed(0)} % of its length`);
    assert.ok(fold.runs >= 4, `the fold line has ${fold.runs} dashes`);
    assert.equal(solidAlong(image, info, color['canvas-outline'], [-40, 60]), 0, 'no outline on the fold line');

    // A click on the mirrored half selects the piece; a reload keeps the fold.
    await waitForSaved(page);
    await page.reload();
    await waitForStatus(page, '1 piece');
    await page.waitForFunction(() => document.querySelector('canvas')?.dataset.zoom, null, { timeout: 10_000 });
    const after = await canvasInfo(page);
    image = await grab(page, after.ratio);
    assert.ok(hasMark(image, after, [-90, 25], color['canvas-outline']), 'the mirrored side after the reload');
    assert.ok(dashesAlong(image, after, color['canvas-internal'], color['canvas-bg'], [-40, 60]).runs >= 4, 'the fold line after the reload');
    await page.mouse.click(...pageXY(after, [-45, 10]));
    assert.equal(await area(page), 2 * HALF_AREA);
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Fold line: a dragged point moves its mirror; a dragged mirrored point moves its real point; undo and redo', async () => {
    const { context, page, problems, info, color } = await openHalf();
    // The shoulder (90, -40) to (100, -40): its mirror goes to (-100, -40), the piece is 200 mm wide.
    await drag(page, info, [90, -40], [100, -40]);
    assert.equal(await width(page), 200);
    let image = await grab(page, info.ratio);
    // The mirrored side from (-100, -40) to (-90, 70), at y = -30.
    assert.ok(hasMark(image, info, [-100 + 10 / 11, -30], color['canvas-outline']), 'the mirrored side moved');
    assert.ok(!hasMark(image, info, [-90, -30], color['canvas-outline']), 'not at its old place');

    // The mirror of the neck side, (-40, -60), to (-50, -60): the real point goes to (50, -60).
    await drag(page, info, [-40, -60], [-50, -60]);
    const x = page.getByRole('spinbutton', { name: 'X', exact: true });
    assert.equal(await x.inputValue(), '50.0', 'the real point is selected and moved');
    image = await grab(page, info.ratio);
    await shot(page, 'fold-drag');
    assert.ok(hasMark(image, info, [-50, -60], color['selection-line'], 3), 'the mirrored point handle at the pointer');

    await page.keyboard.press('ControlOrMeta+z');
    assert.equal(await x.inputValue(), '40.0');
    await page.keyboard.press('ControlOrMeta+Shift+z');
    assert.equal(await x.inputValue(), '50.0');
    await page.keyboard.press('ControlOrMeta+z');
    await page.keyboard.press('ControlOrMeta+z');
    await page.mouse.click(...pageXY(info, [-45, 10]));
    assert.equal(await width(page), 180, 'both drags undone');
    assert.equal(await undoLabel(page), 'Undo set fold line');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Fold line: the context menu has Fold line and Unfold; Unfold is one undo step; the mesh covers the full piece', async () => {
    const { context, page, problems, info, color } = await openHalf();
    // Fold line in the context menu of the selected fold segment: on; off removes the fold.
    await page.mouse.click(...pageXY(info, [0, 10]));
    // The segment is selected (its Fold line switch shows) before the right click: a right click on
    // a piece that has nothing selected selects the whole piece, and its menu has no Fold line.
    await page.getByRole('switch', { name: 'Fold line' }).waitFor();
    await page.mouse.click(...pageXY(info, [0, 10]), { button: 'right' });
    await page.getByRole('menu').waitFor();
    await shot(page, 'fold-menu');
    const item = page.getByRole('menuitemcheckbox', { name: 'Fold line' });
    assert.equal(await item.getAttribute('aria-checked'), 'true');
    await item.click();
    await page.getByRole('menu').waitFor({ state: 'detached' });
    assert.equal(await area(page), HALF_AREA);
    await page.keyboard.press('ControlOrMeta+z');
    assert.equal(await area(page), 2 * HALF_AREA);

    // Unfold: a normal piece with the same shape; the fold line goes.
    await page.mouse.click(...pageXY(info, [45, 10]), { button: 'right' });
    await page.getByRole('menu').waitFor();
    await page.getByRole('menuitem', { name: 'Unfold' }).click();
    await page.getByRole('menu').waitFor({ state: 'detached' });
    assert.equal(await undoLabel(page), 'Undo unfold');
    assert.equal(await area(page), 2 * HALF_AREA);
    assert.equal(await page.getByRole('button', { name: 'Unfold' }).count(), 0);
    await page.keyboard.press('Escape');
    let image = await grab(page, info.ratio);
    assert.ok(hasMark(image, info, [-90, 25], color['canvas-outline']), 'the left half is a real outline now');
    assert.ok(dashesAlong(image, info, color['canvas-internal'], color['canvas-bg'], [-40, 60]).share < 0.05, 'no fold line');
    await page.keyboard.press('ControlOrMeta+z');
    image = await grab(page, info.ratio);
    assert.ok(dashesAlong(image, info, color['canvas-internal'], color['canvas-bg'], [-40, 60]).runs >= 4, 'the fold line is back after undo');

    // Show mesh: the mesh fills both halves (one mesh of the full piece).
    await page.keyboard.press('m');
    await page.waitForFunction(
      () => {
        const text = document.querySelector('[data-testid="mesh-status"]')?.textContent ?? '';
        return /\d+ vertices/.test(text) && !text.includes('not ready');
      },
      null,
      { timeout: 20_000 },
    );
    image = await grab(page, info.ratio);
    await shot(page, 'fold-mesh');
    const left = share(image, info, color['canvas-mesh'], [-80, -30, -10, 60]);
    const right = share(image, info, color['canvas-mesh'], [10, -30, 80, 60]);
    assert.ok(left > 0.01 && right > 0.01, `mesh lines: ${(left * 100).toFixed(1)} % left, ${(right * 100).toFixed(1)} % right`);
    assert.ok(left / right > 0.5 && left / right < 2, `the two halves have about the same mesh: ${left} / ${right}`);
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Fold line (ticket 36): an older file (version 9) with seams between folded pieces opens; its seams stay on the drawn halves and their mirrors are sewn too', async () => {
    const { context, page, problems } = await openDrawing();
    // The folded bodice as version 9 had it: no side on a mirrored half (that came with version 10),
    // so its two seams sew the drawn halves of the front and the back.
    const file = JSON.parse((await sampleFile('folded-bodice')).toString('utf8'));
    file.version = 9;
    for (const seam of file.project.seams) for (const side of [seam.a, seam.b]) delete side.mirrored;
    await openProjectFile(page, Buffer.from(JSON.stringify(file)), 'folded-bodice-v9.toile');
    await waitForStatus(page, '2 pieces');
    await page.getByTestId('seam-row').first().waitFor();
    assert.equal(await page.getByTestId('seam-row').count(), 2);
    await page.getByTestId('seam-row').first().click();
    assert.match(await page.getByTestId('seam-side-a').innerText(), /^Front, \d/);
    assert.match(await page.getByTestId('seam-side-b').innerText(), /^Back, \d/);
    assert.equal(await page.getByTestId('seam-mirror').innerText(), 'Toile also sews this seam on the other half of each folded piece.');
    // A tag on each side of each seam and of each mirror.
    await page.waitForFunction(() => document.querySelectorAll('[data-testid="seam-tag"]').length === 8, null, { timeout: 10_000 });
    assert.equal(await page.locator('[data-testid="seam-tag"][data-mirror="true"]').count(), 4);
    await shot(page, 'fold-old-file');
    assert.deepEqual(problems, []);
    await context.close();
  });
}
