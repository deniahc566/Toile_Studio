// Browser check of v2 ticket 35, step 2 (the blazer: notched lapel and tailored collar), run by
// browser-test.mjs with its helpers. Without WebGPU (the cloth on the CPU): the card makes the design, the cloth comes to
// rest with every seam closed and nothing inside the body; the largest size's final picture holds
// together; a man's size takes the plain front; no lining, and why; the tech pack and the pattern
// PDF are made. With WebGPU: the GPU gives the cloth of the CPU reference (0 m).
import assert from 'node:assert/strict';
import { readFile, writeFile } from 'node:fs/promises';
import { unzip } from './browser-test-mockup.mjs';

const CANVAS_3D = '.view[data-view="3d"] canvas';
const LAPTOP = { width: 1366, height: 900 };

export async function jacketChecks(h) {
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
    await page.waitForFunction(() => !document.querySelector('[data-testid="splash"]') && document.querySelector('[data-template="jacket"]')?.disabled === false, null, { timeout: 60_000 });
    await page.locator('[data-template="jacket"]').click();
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

  /** The leftmost column of the front mockup picture (1024 px, finer cloth) with the dark cloth. */
  async function clothLeft(page) {
    await page.getByRole('button', { name: 'Export', exact: true }).click();
    await page.getByRole('menuitem', { name: 'Export mockup images' }).click();
    const dialog = page.getByRole('dialog', { name: 'Export mockup images' });
    await dialog.getByRole('radio', { name: '1024 px' }).click();
    await page.evaluate(() => (window.__toileFinalSamples = 4));
    await dialog.getByRole('button', { name: 'Make images' }).click();
    await dialog.getByText('3 images are ready.').waitFor({ timeout: 900_000 });
    // A finer cloth that fails is not an error: the pictures then show the coarse cloth.
    assert.equal(await dialog.getByText('Toile could not make the cloth finer', { exact: false }).count(), 0, 'the pictures show the coarse cloth');
    const [download] = await Promise.all([page.waitForEvent('download'), dialog.getByRole('button', { name: 'Download zip', exact: true }).click()]);
    const front = unzip(await readFile(await download.path())).find((file) => /Front/.test(file.name.split(' - ').pop()));
    await page.keyboard.press('Escape');
    await dialog.waitFor({ state: 'detached' });
    return page.evaluate(async (base64) => {
      const image = new Image();
      image.src = `data:image/png;base64,${base64}`;
      await image.decode();
      const canvas = Object.assign(document.createElement('canvas'), { width: image.width, height: image.height });
      const context = canvas.getContext('2d');
      context.drawImage(image, 0, 0);
      const { data } = context.getImageData(0, 0, image.width, image.height);
      for (let x = 0; x < image.width; x++)
        for (let y = 0; y < image.height; y++) {
          const i = 4 * (y * image.width + x);
          // The wool is a dark blue grey; the background and the mannequin are light.
          if (data[i + 3] > 200 && data[i] < 120 && data[i + 1] < 120 && data[i + 2] < 130) return x;
        }
      return image.width;
    }, Buffer.from(front.bytes).toString('base64'));
  }

  await check('v2 ticket 35, the blazer on the CPU: at rest with every seam closed, women M and XL, men; the XL final picture; no lining, and why; tech pack and pattern PDF; axe', async () => {
    const { context, page, problems } = await openPlain(() => delete Navigator.prototype.gpu, { viewport: LAPTOP, deviceScaleFactor: 1 });
    try {
      await open(page);
      await rest(page, 13);
      await closed(page, 'women M');
      await axe(page, 'the jacket in the design editor');
      await shot(page, 'jacket-studio');

      // The largest size: its final picture, whose finer cloth once flew apart.
      await rebuilt(page, () => page.getByRole('radio', { name: 'XL', exact: true }).first().click());
      await rest(page, 13);
      await closed(page, 'women XL');
      const left = await clothLeft(page);
      console.log(`      women XL, final picture: the cloth begins at column ${left} of 1024`);
      // The sleeve ends at the hand, at about column 220; flown apart, the cloth reached 110.
      assert.ok(left > 170, `cloth at column ${left} of the picture: the finer cloth flew apart`);

      // Without a collar (the option), and back.
      await rebuilt(page, () => page.getByRole('radio', { name: 'V neck without collar', exact: true }).click());
      await rest(page, 12);
      await closed(page, 'women XL without a collar');
      await rebuilt(page, () => page.getByRole('radio', { name: 'Notched lapel', exact: true }).click());
      await rest(page, 13);

      // A man's body takes the plain front.
      await page.locator('.library-rail').getByText('Avatar', { exact: true }).click();
      await rebuilt(page, () => page.getByRole('radio', { name: 'Male', exact: true }).click());
      await rest(page, 11);
      await closed(page, 'men XL');
      assert.equal(await page.getByRole('radio', { name: 'Plain front', exact: true }).getAttribute('aria-checked'), 'true');

      // No lining for this jacket yet: the More menu says why.
      await page.getByRole('button', { name: 'More', exact: true }).click();
      assert.ok(await page.getByRole('button', { name: 'Add lining' }).isDisabled());
      await page.getByText('No lining for this jacket yet', { exact: false }).waitFor();
      await page.keyboard.press('Escape');

      const tech = await pdf(page, 'Export', 'Export tech pack (PDF)', 'Export tech pack');
      const pattern = await pdf(page, 'Export', 'Export pattern (PDF)', 'Export pattern');
      if (screenshots) {
        await writeFile(`${screenshots}/jacket-tech-pack.pdf`, tech);
        await writeFile(`${screenshots}/jacket-pattern.pdf`, pattern);
      }
      assert.deepEqual(problems, []);
    } finally {
      await context.close();
    }
  });

  await check('v2 ticket 35, the blazer: the GPU gives the cloth of the CPU reference (0 m)', async () => {
    const { context, page, problems } = await openPlain(null, { viewport: LAPTOP, deviceScaleFactor: 1 });
    try {
      await open(page);
      await page.waitForFunction(() => window.__toileSimulation?.info().pieces === 13, null, { timeout: 120_000 });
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
