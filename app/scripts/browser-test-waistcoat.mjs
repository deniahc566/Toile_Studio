// Browser check of v2 ticket 35, step 1 (the waistcoat), run by browser-test.mjs with its helpers.
// Without WebGPU (the cloth on the CPU): the card makes the design, the cloth comes to rest with
// every seam closed and nothing inside the body; a man's size takes the plain front; Add lining;
// the tech pack and the pattern PDF are made. With WebGPU: the GPU gives the cloth of the CPU
// reference (0 m).
import assert from 'node:assert/strict';
import { readFile, writeFile } from 'node:fs/promises';

const CANVAS_3D = '.view[data-view="3d"] canvas';
const LAPTOP = { width: 1366, height: 900 };

export async function waistcoatChecks(h) {
  const { check, openPlain, url, shot, axe } = h;
  const screenshots = process.env.SCREENSHOTS;

  const info = (page) => page.evaluate(() => window.__toileSimulation.info());
  const rest = async (page, pieces) => {
    await page.waitForFunction(([sel, n]) => window.__toileSimulation?.info().pieces === n && document.querySelector(sel)?.dataset.simulation === 'rest', [CANVAS_3D, pieces], { timeout: 900_000 });
  };
  /** Does `change`, then waits until the app has built the cloth again. */
  const rebuilt = async (page, change) => {
    const { builds } = await info(page);
    await change();
    await page.waitForFunction((n) => window.__toileSimulation.info().builds > n, builds, { timeout: 120_000 });
  };
  async function open(page) {
    await page.goto(url);
    await page.waitForFunction(() => !document.querySelector('[data-testid="splash"]') && document.querySelector('[data-template="waistcoat"]')?.disabled === false, null, { timeout: 60_000 });
    await page.locator('[data-template="waistcoat"]').click();
    await page.getByTestId('studio').waitFor();
  }
  async function closed(page, label) {
    const seams = await page.evaluate(() => window.__toileSimulation.seams());
    const contact = await page.evaluate(() => window.__toileSimulation.contact());
    const { frames, vertices } = await info(page);
    console.log(`      ${label}: ${vertices} vertices, rest after ${frames} frames; seam gap max ${(seams.maxGap * 1000).toFixed(2)} mm, nearest to the body ${(contact.body * 1000).toFixed(2)} mm`);
    assert.ok(seams.maxGap < 1e-3, `a seam is ${seams.maxGap} m open`);
    assert.ok(contact.body > 0, `a vertex is ${-contact.body} m inside the body`);
  }
  /** The items of a menu of the top bar, then the dialog's button: the bytes of the download. */
  async function pdf(page, menu, item, title) {
    await page.getByRole('button', { name: menu, exact: true }).click();
    await page.getByRole('menuitem', { name: item, exact: true }).click();
    const dialog = page.getByRole('dialog', { name: title, exact: true });
    await dialog.waitFor();
    const [download] = await Promise.all([page.waitForEvent('download', { timeout: 60_000 }), dialog.getByRole('button', { name: 'Make PDF' }).click()]);
    const bytes = await readFile(await download.path());
    await dialog.waitFor({ state: 'detached' });
    assert.equal(bytes.subarray(0, 5).toString(), '%PDF-');
    return bytes;
  }

  await check('v2 ticket 35, the waistcoat on the CPU: at rest with every seam closed, women and men; Add lining; tech pack and pattern PDF; axe', async () => {
    const { context, page, problems } = await openPlain(() => delete Navigator.prototype.gpu, { viewport: LAPTOP, deviceScaleFactor: 1 });
    try {
      await open(page);
      await rest(page, 8);
      await closed(page, 'women M');
      await axe(page, 'the waistcoat in the design editor');
      await shot(page, 'waistcoat-studio');

      // A man's body takes the plain front.
      await page.locator('.library-rail').getByText('Avatar', { exact: true }).click();
      await rebuilt(page, () => page.getByRole('radio', { name: 'Male', exact: true }).click());
      await rest(page, 6);
      await closed(page, 'men M');
      assert.equal(await page.getByRole('radio', { name: 'Plain front', exact: true }).getAttribute('aria-checked'), 'true');
      // A larger size starts from its placement (carried over, the shoulder stays caught).
      await rebuilt(page, () => page.getByRole('radio', { name: 'XL', exact: true }).first().click());
      await rest(page, 6);
      await closed(page, 'men XL');
      assert.equal((await info(page)).carried, null);
      await page.keyboard.press('ControlOrMeta+z');
      await page.keyboard.press('ControlOrMeta+z');
      await rest(page, 8);

      await page.getByRole('button', { name: 'More', exact: true }).click();
      await page.getByRole('button', { name: 'Add lining' }).click();
      await page.keyboard.press('Escape');
      await page.waitForFunction(() => window.__toileSimulation.info().pieces > 8, null, { timeout: 120_000 });
      const { pieces } = await info(page);
      await rest(page, pieces);
      await closed(page, 'women M, lined');
      await shot(page, 'waistcoat-lined');

      const tech = await pdf(page, 'Export', 'Export tech pack (PDF)', 'Export tech pack');
      const pattern = await pdf(page, 'Export', 'Export pattern (PDF)', 'Export pattern');
      if (screenshots) {
        await writeFile(`${screenshots}/waistcoat-tech-pack.pdf`, tech);
        await writeFile(`${screenshots}/waistcoat-pattern.pdf`, pattern);
      }
      assert.deepEqual(problems, []);
    } finally {
      await context.close();
    }
  });

  await check('v2 ticket 35, the waistcoat: the GPU gives the cloth of the CPU reference (0 m)', async () => {
    const { context, page, problems } = await openPlain(null, { viewport: LAPTOP, deviceScaleFactor: 1 });
    try {
      await open(page);
      await page.waitForFunction(() => window.__toileSimulation?.info().pieces === 8, null, { timeout: 120_000 });
      await page.evaluate(() => window.__toileSimulation.fromStart());
      const result = await page.evaluate(() => window.__toileSimulation.compare(30));
      console.log(`      GPU vs CPU: ${result.vertices} vertices, ${result.frames} frames: max difference ${result.maxDifference} m, max move ${(result.maxMove * 1000).toFixed(1)} mm`);
      assert.ok(result.maxMove > 0.02, `the cloth moved ${result.maxMove} m`);
      assert.equal(result.maxDifference, 0, `max difference ${result.maxDifference} m`);
      assert.deepEqual(problems, []);
    } finally {
      await context.close();
    }
  });
}
