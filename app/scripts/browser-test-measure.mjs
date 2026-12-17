// Browser checks of ticket 26 (measure your own fabric), run by browser-test.mjs with its helpers:
// the Measure a fabric dialog in a real browser (the selects open), its printable 41.5° guide at
// true scale, the new fabric on a piece (its color in 3D), and a reload that keeps the measurements.
import assert from 'node:assert/strict';

/** 300 × 400 mm, the top edge at y = −200 (pattern y is down). */
const RECT = [[-150, -200], [150, -200], [150, 200], [-150, 200]];
const CANVAS = 'canvas[aria-label="3D view canvas"]';
/** CSS px per mm (96 px per inch). */
const PX_PER_MM = 96 / 25.4;

export async function measureChecks(h) {
  const { check, openDrawing, drawPiece, waitForStatus, afterFrames, decodePng, shot, axe, waitForSaved } = h;

  /** Selects an item of a select (bits-ui): opens it, clicks the option. */
  async function choose(page, select, option) {
    await page.getByRole('combobox', { name: select, exact: true }).click();
    await page.getByRole('option', { name: option, exact: true }).click();
    await page.getByRole('listbox').waitFor({ state: 'detached' });
  }

  /** Types a value into a NumberField and applies it. */
  async function enter(field, value) {
    await field.fill(value);
    await field.press('Enter');
  }

  /** Waits until no animation runs (axe reads the colors of the dialog). */
  const settled = (page) => page.waitForFunction(() => document.getAnimations().every((animation) => animation.playState !== 'running'));

  /** The share of the 3D canvas's top 3/4 (every 2 CSS px) that is blue: indigo cloth (the avatar and the ground are gray). */
  async function bluePixels(page) {
    await afterFrames(page);
    const box = await page.evaluate((sel) => {
      const r = document.querySelector(sel).getBoundingClientRect();
      return { left: r.left, top: r.top, width: r.width, height: r.height };
    }, CANVAS);
    const image = decodePng(await page.screenshot());
    let n = 0;
    for (let y = 2; y < box.height * 0.75; y += 2) {
      for (let x = 2; x < box.width - 2; x += 2) {
        const [r, , b] = image.at(Math.floor(box.left + x), Math.floor(box.top + y));
        if (b - r >= 15) n++;
      }
    }
    return n;
  }

  await check('Measure a fabric (ticket 26): type the measurements, see the values, print the 41.5° guide, add the fabric to a piece; a reload keeps the measurements', async () => {
    const { context, page, problems } = await openDrawing({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.avatar === 'ready', CANVAS, { timeout: 15_000 });
    for (let i = 0; i < 2; i++) await page.keyboard.press('-');
    await drawPiece(page, RECT);
    await waitForStatus(page, '1 piece');
    await page.keyboard.press('v');
    const point = await page.locator('[data-point="torso-front"]').boundingBox({ timeout: 10_000 });
    await page.mouse.click(point.x + point.width / 2, point.y + point.height / 2);
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.placed === '1', CANVAS, { timeout: 20_000 });
    await page.getByRole('treeitem', { name: 'Piece 1' }).click();

    // The dialog, from the Fabric section.
    await page.getByRole('button', { name: 'Measure a fabric' }).click();
    const dialog = page.getByRole('dialog', { name: 'Measure a fabric' });
    await dialog.waitFor();
    for (const heading of ['1. Weight', '2. Bending', '3. Stretch', '4. Bias']) {
      await dialog.getByRole('heading', { name: heading }).waitFor();
    }
    assert.equal(await dialog.getByRole('img').count(), 4, 'a picture for each test');

    // A heavy woven: the typical thickness, friction and color of the denim preset.
    await choose(page, 'Fabric type', 'Heavy woven: denim, canvas, twill');
    assert.equal(await dialog.getByRole('spinbutton', { name: 'Thickness', exact: true }).inputValue(), '0.90');
    assert.equal(await dialog.getByRole('spinbutton', { name: 'Friction', exact: true }).inputValue(), '0.40');
    const name = dialog.getByRole('textbox', { name: 'Name' });
    await name.fill('Canvas');

    // The worked example's measurements (toile_engine::measure, crates/sim/tests/lab.rs).
    const field = (label) => dialog.getByRole('spinbutton', { name: label, exact: true });
    await enter(field('Weight of the square'), '1.85');
    await enter(field('Overhang, warp'), '50');
    await enter(field('Overhang, weft'), '4.4cm');
    await enter(field('Distance, warp'), '102.5');
    await enter(field('Distance, weft'), '104');
    await enter(field('Distance'), '99');
    // Not stretched: the engine's message at the field.
    const message = 'The distance on the bias strip must be more than 100 mm. Make sure the marks are 100 mm apart without the weight.';
    await dialog.getByText(message).waitFor();
    assert.equal(await field('Distance').getAttribute('aria-invalid'), 'true');
    await enter(field('Distance'), '102');
    await dialog.getByText(message).waitFor({ state: 'detached' });
    const text = (await dialog.innerText()).replace(/\s+/g, ' ');
    for (const value of ['185.0 g/m²', '25.0 mm (warp)', '22.0 mm (weft)', '28.35 µN·m (warp)', '19.32 µN·m (weft)', '2.50 % (warp)', '4.00 % (weft)', '100 gf/cm', '3780 N/m (warp)', '2311 N/m (weft)', '2.00 % at 5 gf/cm', '61.3 N/m']) {
      assert.ok(text.includes(value), `${value} in: ${text}`);
    }
    await settled(page);
    await axe(page, 'the Measure a fabric dialog');
    await shot(page, 'measure-dialog');

    // The printable guide: print at 100 %, at true scale.
    await page.evaluate(() => {
      window.print = () => {
        window.__printed = (window.__printed ?? 0) + 1;
      };
    });
    await dialog.getByRole('button', { name: 'Print the guide' }).click();
    assert.equal(await page.evaluate(() => window.__printed), 1);
    await page.emulateMedia({ media: 'print' });
    const guide = await page.evaluate(() => {
      const sheet = document.querySelector('[data-testid="bending-guide"]');
      const visible = (el) => getComputedStyle(el).display !== 'none';
      const ticks = [...document.querySelectorAll('[data-testid="guide-scale"] line')].map((line) => line.getBoundingClientRect());
      const angle = document.querySelector('[data-testid="angle-line"]').getBoundingClientRect();
      return {
        parent: sheet.parentElement === document.body,
        sheet: visible(sheet),
        app: visible(document.getElementById('app')),
        dialog: document.querySelector('[role="dialog"]')?.checkVisibility() ?? false,
        text: sheet.innerText,
        // ticks[0] is the scale's base line; then one tick per mm from 0.
        tenCm: ticks[101].left - ticks[1].left,
        angle: (Math.atan2(angle.height, angle.width) * 180) / Math.PI,
        line: Math.hypot(angle.width, angle.height),
      };
    });
    console.log(`      guide: 10 cm = ${guide.tenCm.toFixed(2)} px (${(100 * PX_PER_MM).toFixed(2)} at 100 %), line ${guide.angle.toFixed(2)}°, ${(guide.line / PX_PER_MM).toFixed(1)} mm`);
    assert.ok(guide.parent && guide.sheet, 'the guide prints');
    assert.ok(!guide.app && !guide.dialog, 'only the guide prints');
    assert.match(guide.text, /Print this page at 100 %/);
    assert.ok(Math.abs(guide.tenCm - 100 * PX_PER_MM) < 0.5, `10 cm is ${guide.tenCm} px`);
    assert.ok(Math.abs(guide.angle - 41.5) < 0.05, `the line is at ${guide.angle}°`);
    await shot(page, 'measure-guide-print');
    await page.emulateMedia({ media: 'screen' });
    assert.equal(await page.evaluate(() => getComputedStyle(document.querySelector('[data-testid="bending-guide"]')).display), 'none');

    // Add fabric: on the piece, under In this project, in its color in 3D.
    await dialog.getByRole('button', { name: 'Add fabric' }).click();
    await dialog.waitFor({ state: 'detached' });
    assert.equal(await page.locator('[data-testid="bending-guide"]').count(), 0);
    const fabricSelect = page.getByRole('combobox', { name: 'Fabric', exact: true });
    assert.match(await fabricSelect.innerText(), /Canvas/);
    await fabricSelect.click();
    const listbox = page.getByRole('listbox');
    await listbox.getByText('In this project').waitFor();
    assert.equal(await listbox.getByRole('option', { name: 'Canvas' }).count(), 1);
    await page.keyboard.press('Escape');
    await listbox.waitFor({ state: 'detached' });
    assert.equal(await page.getByRole('spinbutton', { name: 'Weight', exact: true }).inputValue(), '185.0');
    assert.equal(await page.getByRole('spinbutton', { name: 'Thickness', exact: true }).inputValue(), '0.90');
    const measurements = page.getByTestId('measurements');
    await measurements.getByText('Measurements').click();
    assert.match(await measurements.innerText(), /Fabric type: Heavy woven: denim, canvas, twill\./);
    await axe(page, 'a measured fabric in the inspector');
    await page.evaluate(() => document.activeElement?.blur());
    await page.keyboard.press('Escape');
    await page.getByTestId('measurements').waitFor({ state: 'detached' });
    const blue = await bluePixels(page);
    console.log(`      measured canvas on the placed piece: ${blue} blue px`);
    assert.ok(blue > 400, `the piece shows in the fabric type's color (${blue} px)`);

    // Saved with the project: after a reload the piece has the fabric and its measurements.
    await waitForSaved(page);
    await page.reload();
    await waitForStatus(page, '1 piece');
    await page.getByRole('treeitem', { name: 'Piece 1' }).click();
    assert.match(await page.getByRole('combobox', { name: 'Fabric', exact: true }).innerText(), /Canvas/);
    const after = page.getByTestId('measurements');
    await after.getByText('Measurements').click();
    const kept = (await after.innerText()).replace(/\s+/g, ' ');
    for (const value of ['1.85 g', '50 mm (warp), 44 mm (weft)', '102.5 mm with 500 g', '104 mm with 500 g', '102 mm with 25 g']) {
      assert.ok(kept.includes(value), `${value} in: ${kept}`);
    }
    const today = await page.evaluate(() => new Intl.DateTimeFormat(undefined, { dateStyle: 'medium' }).format(new Date()));
    assert.ok(kept.includes(`Measured on ${today}.`), kept);
    await shot(page, 'measure-inspector');
    assert.deepEqual(problems, []);
    await context.close();
  });
}
