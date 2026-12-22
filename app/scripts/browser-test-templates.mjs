// Browser checks of the garment templates of v2 ticket 06 (the A-line skirt and the shift dress),
// run by browser-test.mjs with its helpers: the template's card on the home screen makes the design
// in the design editor; its options are in the toolbar; the cloth sews on the avatar and comes to
// rest with every seam closed (under 1 mm) and no vertex inside the body; the GPU against the CPU
// reference.
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { assertNoEnglish, clipped, englishFragments } from './browser-test-i18n.mjs';
import { pdfReader } from './browser-test-pattern.mjs';

const CANVAS_3D = '.view[data-view="3d"] canvas';
const LAPTOP = { width: 1366, height: 1024 };

export async function templateChecks(h) {
  const { check, browser, url, shot, axe } = h;
  const fragments = await englishFragments();

  /** Opens the app (the home screen) in a new context and waits until the template cards can be used. */
  async function openHome(options = {}) {
    const context = await browser.newContext({ deviceScaleFactor: 1, viewport: LAPTOP, ...options });
    const page = await context.newPage();
    const problems = [];
    page.on('pageerror', (error) => problems.push(`page error: ${error.message}`));
    page.on('console', (message) => {
      if (message.type() === 'error' || message.type() === 'warning') problems.push(`console ${message.type()}: ${message.text()}`);
    });
    await page.goto(url);
    await page.getByTestId('home').waitFor();
    await page.waitForFunction(
      () => !document.querySelector('[data-testid="splash"]') && document.querySelector('[data-template="sample-bodice"]')?.disabled === false,
      null,
      { timeout: 30_000 },
    );
    return { context, page, problems };
  }

  /** Starts the design of the card `template` and waits for its pieces on the avatar. */
  async function openDesign(page, template, pieces) {
    await page.locator(`[data-template="${template}"]`).click();
    await page.getByTestId('studio').waitFor();
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.avatar === 'ready', CANVAS_3D, { timeout: 30_000 });
    await waitForPlaced(page, pieces);
  }

  const waitForPlaced = (page, pieces) =>
    page.waitForFunction(([sel, n]) => document.querySelector(sel)?.dataset.placed === String(n), [CANVAS_3D, pieces], { timeout: 30_000 });

  /** Waits until the cloth is built again, from the pieces of a change. */
  const waitForNewCloth = (page, before) => page.waitForFunction((n) => window.__toileSimulation.info().vertices !== n, before, { timeout: 30_000 });

  const sim = (page, name) => page.evaluate((n) => window.__toileSimulation[n](), name);
  const state = (page) => page.evaluate((sel) => document.querySelector(sel)?.dataset.simulation, CANVAS_3D);
  const waitForState = (page, value, timeout) => page.waitForFunction(([sel, v]) => document.querySelector(sel)?.dataset.simulation === v, [CANVAS_3D, value], { timeout });
  const mm = (m) => `${(m * 1000).toFixed(2)} mm`;

  /** The mean height (m) of the vertices of the cloth pieces whose index is in `pieces`. */
  const height = (page, pieces) =>
    page.evaluate(async (pieces) => {
      const { positions, pattern } = await window.__toileSimulation.slots();
      let sum = 0;
      let count = 0;
      for (let slot = 0; slot < positions.length / 3; slot++) {
        if (!pieces.includes(pattern[3 * slot + 2])) continue;
        sum += positions[3 * slot + 1];
        count++;
      }
      return sum / count;
    }, pieces);

  /**
   * Starts the cloth and waits for rest, then checks it: every seam closed and no vertex inside the
   * body. One place for how the cloth is started (ticket v2 04 makes it live: no button then).
   */
  async function toRest(page, problems, label) {
    if ((await state(page)) !== 'running') await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    await waitForState(page, 'running', 60_000).catch(async (error) => {
      throw new Error(`${label}: the simulation is ${await state(page)}: ${error.message}; ${problems.join('; ')}`);
    });
    const open = await sim(page, 'seams');
    await waitForState(page, 'rest', 600_000);
    const info = await sim(page, 'info');
    const rest = await sim(page, 'seams');
    const against = await sim(page, 'contact');
    console.log(
      `      ${label}: ${open.springs} sewn pairs; at rest after ${info.frames} frames, ${info.vertices} vertices; seam gap max ${mm(rest.maxGap)}, mean ${mm(rest.meanGap)}; nearest to the body ${mm(against.body)}, ${against.touching} vertices touch`,
    );
    assert.ok(open.maxGap > 0.05, `the pieces start apart (${mm(open.maxGap)})`);
    assert.ok(rest.maxGap < 1e-3, `a seam is ${mm(rest.maxGap)} open`);
    assert.ok(against.touching >= 10, `${against.touching} vertices touch the body`);
    assert.ok(against.body > 0, `a vertex is ${mm(-against.body)} inside the body`);
    return info;
  }

  async function gpuAgainstCpu(page) {
    const result = await page.evaluate(() => window.__toileSimulation.compare(40));
    console.log(`      GPU vs CPU: ${result.vertices} vertices, ${result.frames} frames: max difference ${result.maxDifference.toExponential(2)} m, max move ${(result.maxMove * 1000).toFixed(1)} mm`);
    assert.ok(result.maxMove > 0.02, `the cloth moved ${result.maxMove} m`);
    assert.ok(result.maxDifference < 1e-4, `max difference ${result.maxDifference} m`);
  }

  /** The front and left views (the keys 1 and 3 of the 3D view). */
  async function views(page, name) {
    for (const [key, side] of [['1', 'front'], ['3', 'left']]) {
      await page.locator(CANVAS_3D).focus();
      await page.keyboard.press(key);
      await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))));
      await shot(page, `${name}-${side}`);
    }
  }

  await check('Skirt template (v2 ticket 06): the A-line skirt card makes the design with its waist and length in the toolbar; the skirt sews, rests at the waist without pins with its darts and seams closed, the GPU matches the CPU; an elastic waist is one undo step and rests too', async () => {
    const { context, page, problems } = await openHome();
    await shot(page, 'skirt-home');
    await openDesign(page, 'a-line-skirt', 6);
    const toolbar = page.locator('.toolbar');
    await toolbar.locator('h2').filter({ hasText: 'Design' }).waitFor();
    await toolbar.getByRole('radio', { name: 'Zip', exact: true }).waitFor();
    await toolbar.getByRole('spinbutton', { name: 'Skirt length' }).waitFor();
    await shot(page, 'skirt-placed');
    // The waistband is the fourth, fifth and sixth piece of the cloth.
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    await waitForState(page, 'running', 60_000);
    const start = await height(page, [3, 4, 5]);
    await toRest(page, problems, 'A-line skirt M with a zip');
    const end = await height(page, [3, 4, 5]);
    console.log(`      the waistband: from ${(start * 1000).toFixed(0)} mm up to ${(end * 1000).toFixed(0)} mm up at rest (slid ${((start - end) * 1000).toFixed(1)} mm from its first frames)`);
    // Held by the body: it does not slide down the hips (the waist line of body M is at 1063 mm).
    assert.ok(end > 1.063 - 0.04 && end < 1.063 + 0.04, `the waistband rests at ${end} m`);
    await views(page, 'skirt-zip');
    await gpuAgainstCpu(page);
    // The elastic waist: other pieces, one undo step, and the skirt rests again.
    const zipVertices = (await sim(page, 'info')).vertices;
    await toolbar.getByRole('radio', { name: 'Elastic', exact: true }).click();
    await waitForNewCloth(page, zipVertices);
    await toRest(page, problems, 'A-line skirt M with an elastic waist');
    const elastic = await height(page, [2, 3]);
    console.log(`      the elastic waistband rests at ${(elastic * 1000).toFixed(0)} mm up`);
    assert.ok(elastic > 1.063 - 0.05 && elastic < 1.063 + 0.04, `the elastic rests at ${elastic} m`);
    await views(page, 'skirt-elastic');
    const elasticVertices = (await sim(page, 'info')).vertices;
    await page.getByRole('button', { name: 'Undo', exact: true }).click();
    await waitForNewCloth(page, elasticVertices);
    await toolbar.getByRole('radio', { name: 'Zip', exact: true }).and(page.locator('[aria-checked="true"]')).waitFor();
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Dress template (v2 ticket 06): the shift dress card makes the design with a boat neck and no sleeves; it sews and rests on the avatar with its darts and seams closed, and the GPU matches the CPU; a round neck and long sleeves from the Details tab sew and rest too', async () => {
    const { context, page, problems } = await openHome();
    await openDesign(page, 'shift-dress', 6);
    const toolbar = page.locator('.toolbar');
    await toolbar.getByRole('radio', { name: 'Regular', exact: true }).waitFor();
    await toolbar.getByRole('spinbutton', { name: 'Skirt length' }).waitFor();
    await shot(page, 'dress-placed');
    await toRest(page, problems, 'shift dress M, boat neck, no sleeves');
    await views(page, 'dress-boat');
    await gpuAgainstCpu(page);
    const panel = page.locator('.library .panel');
    await page.getByRole('toolbar', { name: 'Library' }).getByRole('radio', { name: 'Details' }).click();
    for (const [detail, name] of [['neckline-round', 'Round neck'], ['sleeve-long', 'Long sleeve']]) {
      const before = (await sim(page, 'info')).vertices;
      await panel.getByRole('button', { name, exact: true }).click();
      await page.waitForFunction((d) => document.querySelector(`.library .panel [data-detail="${d}"]`)?.getAttribute('aria-pressed') === 'true', detail);
      await waitForNewCloth(page, before);
    }
    await toRest(page, problems, 'shift dress M, round neck, long sleeves');
    await views(page, 'dress-long');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Skirt template (v2 ticket 06) in Vietnamese, and the dress: the cards and the Templates panel have their names and pictures; the toolbar has the options; no English text; Details says the skirt has none and lists those of the dress; axe', async () => {
    const { context, page, problems } = await openHome({ locale: 'vi-VN', firstStart: true });
    const card = page.locator('[data-template="a-line-skirt"]');
    assert.match(await card.innerText(), /Chân váy chữ A/);
    assert.equal(await card.locator('svg path.outline').count(), 1);
    assert.match(await page.locator('[data-template="shift-dress"]').innerText(), /Đầm suông/);
    assert.equal(await page.locator('[data-template="shift-dress"] svg path.outline').count(), 1);
    await assertNoEnglish(page, fragments, 'the home screen');
    await shot(page, 'skirt-home-vi');
    await openDesign(page, 'a-line-skirt', 6);
    // The Templates panel (open in a wide window) has the same cards.
    assert.match(await page.locator('.library .panel [data-template="a-line-skirt"]').innerText(), /Chân váy chữ A/);
    const toolbar = page.locator('.toolbar');
    for (const name of ['Khoá kéo', 'Lưng thun']) await toolbar.getByRole('radio', { name, exact: true }).waitFor();
    await toolbar.getByRole('spinbutton', { name: 'Dài váy' }).waitFor();
    await assertNoEnglish(page, fragments, 'the design editor with the skirt');
    assert.deepEqual(await clipped(page), []);
    await axe(page, 'the skirt design, Vietnamese');
    await shot(page, 'skirt-design-vi');
    await page.locator('.library').getByRole('radio', { name: 'Bộ phận' }).click();
    await page.getByText('Trang phục này chưa có bộ phận.').waitFor();
    // The shift dress from the Templates panel: its texts, and its details.
    await page.locator('.library').getByRole('radio', { name: 'Mẫu thiết kế' }).click();
    await page.locator('.library .panel [data-template="shift-dress"]').click();
    await page.getByRole('heading', { name: 'Đầm suông', level: 1 }).waitFor();
    await waitForPlaced(page, 6);
    await page.locator('.toolbar').getByRole('radio', { name: 'Vừa', exact: true }).waitFor();
    await page.locator('.library').getByRole('radio', { name: 'Bộ phận' }).click();
    await page.locator('.library .panel [data-detail="neckline-boat"]').waitFor();
    await assertNoEnglish(page, fragments, 'the design editor with the shift dress');
    assert.deepEqual(await clipped(page), []);
    await axe(page, 'the shift dress design, Vietnamese');
    await shot(page, 'dress-design-vi');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Skirt template (v2 ticket 06): the pattern PDF of the skirt (ticket 09) has no error in pdf.js, with S–XL on A0 sheets and the names of the pieces', async () => {
    const reader = await pdfReader(browser);
    const { context, page, problems } = await openHome();
    await openDesign(page, 'a-line-skirt', 6);
    await page.getByRole('button', { name: 'Export', exact: true }).click();
    await page.getByRole('menuitem', { name: 'Export pattern (PDF)' }).click();
    const dialog = page.getByRole('dialog', { name: 'Export pattern' });
    await dialog.waitFor();
    await dialog.getByRole('radio', { name: 'One A0 sheet' }).click();
    await dialog.getByRole('radio', { name: 'All sizes (S · M · L · XL)' }).click();
    const [download] = await Promise.all([page.waitForEvent('download', { timeout: 60_000 }), dialog.getByRole('button', { name: 'Make PDF' }).click()]);
    const info = await reader.open(await readFile(await download.path()));
    assert.deepEqual(info.warnings, []);
    for (const [x0, y0, x1, y1] of info.sizes) assert.deepEqual([Math.round(((x1 - x0) * 25.4) / 72), Math.round(((y1 - y0) * 25.4) / 72)], [841, 1189]);
    const words = [];
    for (let n = 1; n <= info.pages; n++) words.push(...(await reader.words(n)).map((w) => w.text));
    const text = words.join(' ');
    console.log(`      ${info.pages} A0 sheets; ${[...new Set(words.filter((w) => /skirt|waistband|Cut /i.test(w)))].join(' | ')}`);
    for (const name of ['Skirt front', 'Front waistband', 'Cutting line, size XL']) assert.ok(text.includes(name), `"${name}" is on the sheet: ${text.slice(0, 600)}`);
    for (const size of ['S', 'M', 'L', 'XL']) assert.ok(words.includes(size), `the tag of size ${size}`);
    await reader.close();
    assert.deepEqual(problems, []);
    await context.close();
  });
}
