// Browser checks of v2 ticket 34 (wear one garment over another), run by browser-test.mjs with its
// helpers. A T-shirt and a skirt. Without WebGPU (much faster in a browser that draws in software):
// the outfit is chosen with the keyboard, the skirt drapes over the T-shirt, the glTF has both,
// after a reload the T-shirt drapes first on its own, Undo takes the outfit off. With WebGPU: the
// GPU gives the cloth of the CPU reference over the T-shirt (0 m).
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { parseGlb } from './browser-test-export.mjs';
import { targetProblems } from './browser-test-window.mjs';

const CANVAS_3D = '.view[data-view="3d"] canvas';
const DRAPE = 900_000;
const GLTF = 'Export 3D model (.glb)';

export async function outfitChecks(h) {
  const { check, browser, openPlain, url, axe, shot } = h;
  const validator = createRequire(import.meta.url)('gltf-validator');

  const ready = (page) =>
    page.waitForFunction(
      () => !document.querySelector('[data-testid="splash"]') && document.querySelector('[data-template="tshirt"]')?.disabled === false,
      null,
      { timeout: 30_000 },
    );
  /**
   * The cloth is at rest, and still the same cloth a second later: just after a change the canvas
   * shows the rest of the cloth before it for a moment, until the app builds the new one.
   */
  const rest = async (page) => {
    const until = Date.now() + DRAPE;
    for (;;) {
      await page.waitForFunction(
        (sel) => {
          const canvas = document.querySelector(sel);
          return canvas?.dataset.simulation === 'rest' && canvas.dataset.placed === '0';
        },
        CANVAS_3D,
        { timeout: Math.max(until - Date.now(), 1) },
      );
      const { builds } = await info(page);
      await page.waitForTimeout(1000);
      const same = await page.evaluate(
        ([sel, builds]) => document.querySelector(sel)?.dataset.simulation === 'rest' && window.__toileSimulation.info().builds === builds,
        [CANVAS_3D, builds],
      );
      if (same) return;
    }
  };
  const info = (page) => page.evaluate(() => window.__toileSimulation.info());
  const strip = (page) => page.locator('section.strip');
  const shownName = (page) => strip(page).locator('li.design[aria-current="true"] .name').innerText();

  async function gltf(page) {
    await page.getByRole('button', { name: 'Export', exact: true }).click();
    await page.getByRole('menu').waitFor();
    const [download] = await Promise.all([
      page.waitForEvent('download', { timeout: 60_000 }),
      page.getByRole('menuitem', { name: GLTF, exact: true }).click(),
    ]);
    const chunks = [];
    for await (const chunk of await download.createReadStream()) chunks.push(chunk);
    const bytes = new Uint8Array(Buffer.concat(chunks));
    const { issues } = await validator.validateBytes(bytes);
    assert.equal(issues.numErrors, 0, 'glTF errors');
    const { json } = parseGlb(bytes);
    const triangles = json.meshes.flatMap((mesh) => mesh.primitives).reduce((sum, p) => sum + json.accessors[p.indices].count / 3, 0);
    return { meshes: json.meshes.length, triangles };
  }

  /** Chooses the item `at` (0: No design) in a Select of the outfit with the keyboard. */
  async function choose(page, place, at) {
    const field = page.getByTestId(place).getByRole('combobox');
    await field.focus();
    await page.keyboard.press('Enter');
    await page.getByRole('listbox').waitFor();
    await page.keyboard.press('Home');
    for (let i = 0; i < at; i++) await page.keyboard.press('ArrowDown');
    await page.keyboard.press('Enter');
    await page.getByRole('listbox').waitFor({ state: 'detached' });
  }

  /** The home screen: the T-shirt at rest, then the skirt as the second design. */
  async function twoDesigns(page, took, skirtAtRest, atShirt = async () => {}) {
    await page.goto(url);
    await ready(page);
    await page.locator('[data-template="tshirt"]').click();
    await page.getByTestId('studio').waitFor();
    await rest(page);
    took('the T-shirt alone');
    await atShirt();
    await strip(page).getByRole('button', { name: 'Add design' }).click();
    await page.getByRole('menuitem', { name: 'A-line skirt', exact: true }).click();
    if (skirtAtRest) await rest(page);
  }

  /** The outfit: the T-shirt under the skirt, chosen in the collection, then shown. */
  async function wear(page, more = async () => {}) {
    await strip(page).getByRole('button', { name: 'All designs' }).click();
    const collection = page.getByTestId('collection');
    await collection.waitFor();
    await choose(page, 'outfit-inner', 1);
    await choose(page, 'outfit-outer', 2);
    await collection.getByText('worn underneath').waitFor();
    await more();
    await collection.getByRole('button', { name: 'Show the outfit' }).click();
    await collection.waitFor({ state: 'detached' });
  }

  function watch(page) {
    const problems = [];
    page.on('pageerror', (error) => problems.push(`page error: ${error.message}`));
    page.on('console', (message) => {
      if (message.type() === 'error') problems.push(`console: ${message.text()}`);
    });
    return problems;
  }

  /** Logs the time since the last call. */
  function timer() {
    let start = Date.now();
    return (what) => {
      console.log(`      ${what}: ${((Date.now() - start) / 1000).toFixed(0)} s`);
      start = Date.now();
    };
  }

  const facts = async (page, what) => {
    const found = await info(page);
    console.log(`      ${what}: ${found.vertices} vertices, rest after ${found.frames} frames, CPU ${found.cpuFrameMs?.toFixed(0)} ms a frame`);
  };

  await check('v2 ticket 34: an outfit chosen with the keyboard, on the CPU: the skirt drapes over the T-shirt; the glTF has both; after a reload the T-shirt drapes first; Undo takes the outfit off; touch targets; axe', async () => {
    const options = { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1, hasTouch: true };
    const { context, page } = await openPlain(() => delete Navigator.prototype.gpu, options);
    const problems = watch(page);
    try {
      const took = timer();
      let shirt;
      await twoDesigns(page, took, true, async () => (shirt = await gltf(page)));
      took('the skirt alone');
      await facts(page, 'the skirt alone');
      const alone = await gltf(page);
      const collection = page.getByTestId('collection');
      await wear(page, async () => {
        await axe(page, 'the collection with an outfit');
        assert.deepEqual(await targetProblems(page, '[data-testid="collection"]'), []);
        await shot(page, 'outfit-collection');
      });
      await rest(page);
      took('the skirt over the T-shirt, the T-shirt draped before');
      await facts(page, 'the outfit');
      await shot(page, 'outfit-view');
      const worn = await gltf(page);
      assert.ok(worn.meshes > alone.meshes, `${worn.meshes} meshes with the T-shirt, ${alone.meshes} without`);
      // Without the triangles of the T-shirt that the skirt hides.
      assert.ok(worn.triangles < alone.triangles + shirt.triangles, `${worn.triangles} of ${alone.triangles} + ${shirt.triangles} triangles`);

      // The choice is one undo step (showing a design is none).
      await page.keyboard.press('ControlOrMeta+z');
      await strip(page).getByRole('button', { name: 'All designs' }).click();
      await collection.waitFor();
      assert.equal(await collection.getByText('worn underneath').count(), 0);
      await page.keyboard.press('ControlOrMeta+Shift+z');
      await collection.getByText('worn underneath').waitFor();
      await collection.getByRole('button', { name: 'Close' }).click();

      // A change of the garment underneath: the skirt follows it.
      await rest(page);
      const before = await page.evaluate(() => window.__toileSimulation.positions());
      await strip(page).getByRole('button', { name: 'T-shirt', exact: true }).click();
      await rest(page);
      await page.getByRole('radio', { name: 'XL', exact: true }).first().click();
      await rest(page);
      await strip(page).getByRole('button', { name: 'A-line skirt', exact: true }).click();
      await rest(page);
      const after = await page.evaluate(() => window.__toileSimulation.positions());
      assert.ok(after.some((value, i) => Math.abs(value - before[i]) > 0.002), 'the skirt follows the T-shirt in XL');
      took('a new size underneath');

      // A reload keeps the outfit and no drape: the T-shirt drapes first, then the skirt again.
      await page.getByRole('button', { name: 'Home', exact: true }).click();
      await page.getByTestId('recent-project').first().waitFor();
      await page.waitForTimeout(2000);
      await page.reload();
      await ready(page);
      took('the reload');
      await page.getByTestId('recent-project').first().click();
      await page.getByTestId('studio').waitFor();
      await page.getByText('T-shirt drapes first').first().waitFor({ timeout: 120_000 });
      await page.waitForFunction(() => document.querySelector('section.strip li[aria-current="true"] .name')?.textContent === 'A-line skirt', null, { timeout: DRAPE });
      await rest(page);
      took('after a reload, both');
      assert.equal(await shownName(page), 'A-line skirt');
      assert.equal((await gltf(page)).meshes, worn.meshes);

      assert.deepEqual(problems, []);
    } finally {
      await context.close();
    }
  });

  await check('v2 ticket 34, WebGPU: over the T-shirt the GPU gives the cloth of the CPU reference (0 m)', async () => {
    const context = await browser.newContext({ deviceScaleFactor: 1, viewport: { width: 1280, height: 800 } });
    const page = await context.newPage();
    const problems = watch(page);
    try {
      const took = timer();
      await twoDesigns(page, took, false);
      await wear(page);
      await page.waitForFunction(
        (sel) => ['running', 'rest'].includes(document.querySelector(sel)?.dataset.simulation) && document.querySelector('section.strip li[aria-current="true"] .name')?.textContent === 'A-line skirt',
        CANVAS_3D,
        { timeout: DRAPE },
      );
      const result = await page.evaluate(() => window.__toileSimulation.compare(40));
      console.log(`      GPU vs CPU over the T-shirt, ${result.vertices} vertices: max difference ${result.maxDifference} m, max move ${result.maxMove} m`);
      assert.ok(result.maxMove > 0.005, `the cloth moved ${result.maxMove} m`);
      assert.equal(result.maxDifference, 0);
      took('the outfit and the comparison');
      assert.deepEqual(problems, []);
    } finally {
      await context.close();
    }
  });
}
