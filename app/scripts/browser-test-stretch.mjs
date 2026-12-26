// Browser checks of v2 ticket 37 (stretch garments), run by browser-test.mjs with its helpers: the
// leggings card makes the design; the cloth sews on the avatar and comes to rest with every seam
// closed (under 1 mm) and no vertex inside the body; the GPU against the CPU reference (the knit's
// stretch limit and the waist's elastic are in it); the fit map; the three final pictures on the
// mannequin.
import assert from 'node:assert/strict';
import { readFile, writeFile } from 'node:fs/promises';
import { unzip } from './browser-test-mockup.mjs';
import { openFile } from './browser-test-window.mjs';

const CANVAS_3D = '.view[data-view="3d"] canvas';
const LAPTOP = { width: 1366, height: 1024 };
// The plain mannequin in every picture, never the person.
const mannequin = () => localStorage.setItem('toile.view-settings', JSON.stringify({ model: 'mannequin' }));

export async function stretchChecks(h) {
  const { check, browser, openPlain, url, shot, axe } = h;
  const screenshots = process.env.SCREENSHOTS;

  const waitForState = (page, value, timeout) => page.waitForFunction(([sel, v]) => document.querySelector(sel)?.dataset.simulation === v, [CANVAS_3D, value], { timeout });

  /** The design editor's leggings, until the cloth rests. */
  async function openLeggings(page) {
    await page.getByTestId('studio').waitFor();
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.avatar === 'ready', CANVAS_3D, { timeout: 60_000 });
    await page.waitForFunction(() => window.__toileSimulation?.info().pieces === 4, null, { timeout: 120_000 });
    await waitForState(page, 'rest', 900_000);
  }

  await check('v2 ticket 37, leggings: the card makes the design; the cloth rests with every seam closed and nothing inside the body; the GPU matches the CPU (0 m); axe', async () => {
    const context = await browser.newContext({ deviceScaleFactor: 1, viewport: LAPTOP });
    await context.addInitScript(mannequin);
    const page = await context.newPage();
    const problems = [];
    page.on('pageerror', (error) => problems.push(`page error: ${error.message}`));
    await page.goto(url);
    await page.waitForFunction(() => !document.querySelector('[data-testid="splash"]') && document.querySelector('[data-template="leggings"]')?.disabled === false, null, { timeout: 60_000 });
    await page.locator('[data-template="leggings"]').click();
    await openLeggings(page);
    const rest = await page.evaluate(() => window.__toileSimulation.seams());
    const against = await page.evaluate(() => window.__toileSimulation.contact());
    console.log(`      at rest: seam gap max ${(rest.maxGap * 1000).toFixed(2)} mm, nearest to the body ${(against.body * 1000).toFixed(2)} mm`);
    assert.ok(rest.maxGap < 1e-3, `a seam is ${rest.maxGap} m open`);
    assert.ok(against.body > 0, `a vertex is ${-against.body} m inside the body`);
    await shot(page, 'leggings-studio');
    await axe(page, 'the leggings in the design editor');

    // The fit map (part of the ticket): a knit is judged by its share of the stretch limit, on
    // the GPU as on the CPU reference, and a well fitting legging is not "too tight".
    await page.getByRole('button', { name: 'Fit map', exact: true }).click();
    await page.getByTestId('fit-legend').getByText('Share of the stretch limit').waitFor();
    const fit = await page.evaluate(async () => {
      await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
      return window.__toileFitMap.cloth();
    });
    const worst = fit.gpu.reduce((most, v, i) => Math.max(most, Math.abs(v - fit.cpu[i])), 0);
    const shares = fit.gpu.map((v) => v - 1000).sort((a, b) => a - b);
    const at = (q) => shares[Math.floor(q * (shares.length - 1))];
    const part = (low, high) => shares.filter((s) => s >= low && s < high).length / shares.length;
    console.log(`      fit map: GPU vs CPU ${worst.toExponential(1)}; share of the limit: 5 % of the cloth under ${at(0.05).toFixed(0)}, half under ${at(0.5).toFixed(0)}, 95 % under ${at(0.95).toFixed(0)}, most ${at(1).toFixed(0)}; fits ${(100 * part(-500, 50)).toFixed(0)} %, tight ${(100 * part(50, 80)).toFixed(0)} %, too tight ${(100 * part(80, 1e9)).toFixed(1)} %`);
    assert.ok(worst < 0.05, `the GPU and the CPU differ by ${worst}`);
    assert.ok(shares[0] > -500, 'every slot is a knit');
    assert.ok(part(80, 1e9) < 0.02, 'too tight');

    await page.evaluate(() => window.__toileSimulation.fromStart());
    const result = await page.evaluate(() => window.__toileSimulation.compare(40));
    console.log(`      GPU vs CPU: ${result.vertices} vertices, ${result.frames} frames: max difference ${result.maxDifference} m, max move ${(result.maxMove * 1000).toFixed(1)} mm`);
    assert.ok(result.maxMove > 0.02, `the cloth moved ${result.maxMove} m`);
    assert.equal(result.maxDifference, 0, `max difference ${result.maxDifference} m`);

    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('v2 ticket 37, leggings: the final pictures from the front, the back and the side, on the mannequin, with WebGL2; the fit map', async () => {
    const { context, page, problems } = await openPlain(mannequin, { viewport: LAPTOP, deviceScaleFactor: 1 });
    await page.waitForFunction(() => document.querySelector('canvas[aria-label="3D view canvas"]')?.dataset.avatar === 'ready', null, { timeout: 60_000 });
    await page.getByRole('button', { name: 'File' }).click();
    await page.getByRole('menuitem', { name: 'New from template' }).click();
    await page.getByRole('menuitem', { name: 'Leggings' }).click();
    // A dark blue cloth shows the shape in the pictures: the project's file with that color.
    await page.getByRole('button', { name: 'File' }).click();
    const [saved] = await Promise.all([page.waitForEvent('download', { timeout: 60_000 }), page.getByRole('menuitem', { name: 'Export project', exact: true }).click()]);
    const project = JSON.parse(await readFile(await saved.path(), 'utf8'));
    assert.equal(project.project.fabrics.length, 1);
    project.project.fabrics[0].color = '#33486b';
    await openFile(page, { name: 'leggings.toile', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(project)) });
    await page.evaluate(() => (location.hash = '#/design'));
    await openLeggings(page);
    await openLeggings(page);
    await waitForState(page, 'rest', 900_000);
    await page.getByRole('button', { name: 'Fit map', exact: true }).click();
    await page.locator(CANVAS_3D).focus();
    await page.keyboard.press('1');
    await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))));
    // Without the message about a slow simulation (this machine draws in software).
    await page.evaluate(() => document.querySelectorAll('.tl-toaster').forEach((t) => t.remove()));
        await shot(page, 'leggings-fit-map');
    await page.getByRole('button', { name: 'Fit map', exact: true }).click();
    await page.getByRole('button', { name: 'Export', exact: true }).click();
    await page.getByRole('menuitem', { name: 'Export mockup images' }).click();
    const dialog = page.getByRole('dialog', { name: 'Export mockup images' });
    await dialog.waitFor();
    // No finer cloth for a stretch knit: it bunches.
    assert.equal(await dialog.getByText('Finer cloth (takes longer)').count(), 0);
    await dialog.getByText(/No finer cloth for a stretch knit/).waitFor();
    await dialog.getByRole('radio', { name: '1024 px' }).click();
    await dialog.getByRole('button', { name: 'Make images' }).click();
    await dialog.getByText('3 images are ready.').waitFor({ timeout: 900_000 });
    const [download] = await Promise.all([page.waitForEvent('download', { timeout: 60_000 }), dialog.getByRole('button', { name: 'Download zip', exact: true }).click()]);
    const files = unzip(await readFile(await download.path()));
    assert.equal(files.length, 3);
    if (screenshots) for (const file of files) await writeFile(`${screenshots}/leggings-${file.name}`, file.bytes);
    assert.deepEqual(problems, []);
    await context.close();
  });
}
