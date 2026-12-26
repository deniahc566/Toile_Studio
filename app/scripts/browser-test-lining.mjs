// Browser check of v2 ticket 27, run by browser-test.mjs with its helpers: the lining of the dress
// in the design editor, without WebGPU (the cloth on the CPU): the More menu says first that the
// simulation gets slower, Add lining makes the pieces, the cloth takes them, axe; the time of a
// frame with and without the lining is printed.
import assert from 'node:assert/strict';

const CANVAS_3D = 'canvas[aria-label="3D view canvas"]';

export async function liningChecks(h) {
  const { check, openPlain, url, axe, shot } = h;

  await check('v2 ticket 27: the lining of the dress: the More menu says that the simulation gets slower; Add lining; the CPU cloth takes the pieces; axe', async () => {
    const { context, page, problems } = await openPlain(null, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
    await page.goto(url);
    await page.locator('[data-template="shift-dress"]').click();
    await page.getByTestId('studio').waitFor();
    const info = () => page.evaluate(() => window.__toileSimulation.info());
    /** The worker's time of a frame once it has measured the cloth of `pieces` pieces. */
    const frameTime = async (pieces) => {
      await page.waitForFunction((n) => window.__toileSimulation?.info().pieces === n && window.__toileSimulation.info().cpuFrameMs !== null, pieces, { timeout: 600_000 });
      const { cpuFrameMs, vertices } = await info();
      return { cpuFrameMs, vertices };
    };
    const count = async () => {
      await page.waitForFunction((sel) => ['running', 'rest'].includes(document.querySelector(sel)?.dataset.simulation), CANVAS_3D, { timeout: 120_000 });
      return (await info()).pieces;
    };
    const plain = await count();
    const without = await frameTime(plain);

    await page.getByRole('button', { name: 'More', exact: true }).click();
    await page.getByText('A lining makes the simulation up to 3 times slower.').waitFor();
    await axe(page, 'the More menu with Add lining');
    await shot(page, 'lining-add');
    await page.getByRole('button', { name: 'Add lining' }).click();
    await page.getByRole('spinbutton', { name: 'Lining above the hem' }).waitFor();
    await axe(page, 'the More menu with the lining');
    await page.keyboard.press('Escape');
    await page.waitForFunction((n) => window.__toileSimulation.info().pieces > n, plain, { timeout: 120_000 });
    const lined = await count();
    const with_ = await frameTime(lined);
    console.log(`      a CPU frame: ${without.cpuFrameMs.toFixed(0)} ms for ${without.vertices} vertices, ${with_.cpuFrameMs.toFixed(0)} ms for ${with_.vertices} with the lining`);
    assert.ok(with_.vertices > 1.6 * without.vertices, 'the lining is in the cloth');
    assert.deepEqual(problems, []);
    await context.close();
  });
}
