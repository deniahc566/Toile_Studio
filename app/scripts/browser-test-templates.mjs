// Browser checks of the garment templates of v2 tickets 06 (the A-line skirt and the shift dress)
// and 07 (the shirt and its collars), run by browser-test.mjs with its helpers: the template's card on the home screen makes the design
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
  const { check, browser, openPlain, url, shot, axe } = h;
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

  /**
   * The live cloth (v2 ticket 04) has `pieces` pieces: one place for how the cloth is started (it
   * starts by itself in the design editor).
   */
  const waitForPlaced = (page, pieces) =>
    page.waitForFunction(
      ([sel, n]) => {
        const canvas = document.querySelector(sel);
        return ['running', 'rest'].includes(canvas?.dataset.simulation) && canvas.dataset.placed === '0' && window.__toileSimulation.info().pieces === n;
      },
      [CANVAS_3D, pieces],
      { timeout: 120_000 },
    );

  const sim = (page, name) => page.evaluate((n) => window.__toileSimulation[n](), name);
  const waitForState = (page, value, timeout) => page.waitForFunction(([sel, v]) => document.querySelector(sel)?.dataset.simulation === v, [CANVAS_3D, value], { timeout });
  const mm = (m) => `${(m * 1000).toFixed(2)} mm`;

  /**
   * A change (`make` does it): the cloth is built again. `carried`: true if it must go on from its
   * drape, false if it must start from its placement, null for either (it says which).
   */
  async function change(page, label, make, carried) {
    const builds = (await sim(page, 'info')).builds;
    await make();
    await page.waitForFunction((n) => window.__toileSimulation.info().builds > n, builds, { timeout: 120_000 });
    const info = await sim(page, 'info');
    console.log(`      ${label}: ${info.carried === null ? 'starts from its placement' : 'goes on from the drape'}`);
    if (carried !== null) assert.equal(info.carried !== null, carried, `${label}: ${carried ? 'goes on from the drape' : 'starts from its placement'}`);
  }

  /**
   * The mean height (m) of the vertices of the cloth pieces whose index is in `pieces`;
   * `fromStart`: at the cloth's first position, from which it then runs again.
   */
  const height = (page, pieces, fromStart = false) =>
    page.evaluate(async ([pieces, fromStart]) => {
      // The reading is asked for in the task of the reset: before a frame steps the cloth.
      if (fromStart) window.__toileSimulation.fromStart();
      const { positions, pattern } = await window.__toileSimulation.slots();
      let sum = 0;
      let count = 0;
      for (let slot = 0; slot < positions.length / 3; slot++) {
        if (!pieces.includes(pattern[3 * slot + 2])) continue;
        sum += positions[3 * slot + 1];
        count++;
      }
      return sum / count;
    }, [pieces, fromStart]);

  /**
   * Puts the cloth back at its first position, where its pieces are apart, and runs it again.
   * Returns the height of `pieces` there.
   */
  async function fromPlacement(page, pieces = []) {
    const open = await page.evaluate(() => {
      window.__toileSimulation.fromStart();
      return window.__toileSimulation.seams();
    });
    assert.ok(open.maxGap > 0.05, `the pieces start apart (${mm(open.maxGap)})`);
    return pieces.length ? height(page, pieces, true) : null;
  }

  /** Waits for rest, then checks the cloth: every seam closed and no vertex inside the body. */
  async function toRest(page, problems, label, timeout = 900_000) {
    await waitForState(page, 'rest', timeout).catch((error) => {
      throw new Error(`${label}: not at rest: ${error.message}; ${problems.join('; ')}`);
    });
    const info = await sim(page, 'info');
    const rest = await sim(page, 'seams');
    const against = await sim(page, 'contact');
    console.log(
      `      ${label}: ${rest.springs} sewn pairs; at rest after ${info.frames} frames, ${info.vertices} vertices; seam gap max ${mm(rest.maxGap)}, mean ${mm(rest.meanGap)}; nearest to the body ${mm(against.body)}, ${against.touching} vertices touch`,
    );
    assert.ok(rest.maxGap < 1e-3, `${label}: a seam is ${mm(rest.maxGap)} open`);
    assert.ok(against.touching >= 10, `${label}: ${against.touching} vertices touch the body`);
    assert.ok(against.body > 0, `${label}: a vertex is ${mm(-against.body)} inside the body`);
    return info;
  }

  /** The leaf of the collar lies on the draped garment where the garment has it (v2 ticket 21). */
  async function collarIsLaid(page) {
    const off = await sim(page, 'collar');
    console.log(`      the collar is ${mm(off)} from its place on the garment`);
    assert.ok(off >= 0 && off < 0.001, `the collar is not laid: ${mm(off)}`);
  }

  /** The lines of the toolbar, with its title and buttons. */
  const toolbarLines = (page) =>
    page.evaluate(() => {
      const middles = [...document.querySelector('.toolbar .options').children].map((el) => el.getBoundingClientRect()).map((r) => (r.top + r.bottom) / 2);
      return new Set(middles.map((y) => Math.round(y / 16))).size;
    });

  /** Advanced › How it is drafted: its steps beside the pattern, then closed again. */
  async function formulaSteps(page, name) {
    await page.getByRole('button', { name: 'Nâng cao', exact: true }).click();
    await page.getByRole('menuitem', { name: 'Cách dựng rập' }).click();
    await page.getByRole('menu').waitFor({ state: 'detached' });
    const panel = page.getByTestId('drafting');
    await panel.waitFor();
    await assertNoEnglish(page, fragments, `the steps of ${name}`);
    const rows = await panel.locator('[data-step]').allInnerTexts();
    assert.ok(rows.length > 40, `${name}: ${rows.length} steps`);
    console.log(`      ${name}: ${rows.length} steps`);
    await shot(page, `${name}-steps-vi`);
    await panel.locator('[data-step^="value:"] > button').first().scrollIntoViewIfNeeded();
    await shot(page, `${name}-values-vi`);
    await page.getByRole('button', { name: 'Đóng các bước' }).click();
    await panel.waitFor({ state: 'detached' });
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

  await check('Skirt template (v2 ticket 06): the A-line skirt card makes the design with its waist and length in the toolbar; the skirt sews, rests at the waist without pins with its darts and seams closed; it stays at the waist after the length slider and another size, from its drape, and with an elastic waist, from its placement; the GPU matches the CPU', async () => {
    const { context, page, problems } = await openHome();
    await shot(page, 'skirt-home');
    await openDesign(page, 'a-line-skirt', 6);
    const toolbar = page.locator('.toolbar');
    await toolbar.locator('h2').filter({ hasText: 'Design' }).waitFor();
    await toolbar.getByRole('radio', { name: 'Zip', exact: true }).waitFor();
    await toolbar.getByRole('spinbutton', { name: 'Skirt length' }).waitFor();
    await shot(page, 'skirt-placed');
    // The waistband is the fourth, fifth and sixth piece of the cloth.
    const start = await fromPlacement(page, [3, 4, 5]);
    await toRest(page, problems, 'A-line skirt M with a zip');
    // Held by the body: it does not slide down the hips. The waist line of body M is 1063 mm up;
    // that of another size is in proportion to its height.
    const atWaist = async (pieces, label, line = 1.063) => {
      const at = await height(page, pieces);
      console.log(`      ${label}: the waistband rests ${(at * 1000).toFixed(0)} mm up (the waist line is ${(line * 1000).toFixed(0)} mm up)`);
      assert.ok(at > line - 0.05 && at < line + 0.04, `${label}: the waistband rests at ${at} m`);
      return at;
    };
    const end = await atWaist([3, 4, 5], 'from the placement');
    console.log(`      it slid ${((start - end) * 1000).toFixed(1)} mm down from its start`);
    await views(page, 'skirt-zip');
    // The length's slider: a number option, so the cloth goes on from its drape; a change as large
    // as to the end of the slider can open the seams of the drape, and then it starts again.
    const slider = toolbar.getByRole('slider', { name: 'Skirt length' });
    let fine = (await sim(page, 'info')).vertices;
    await change(page, 'a skirt of 62 cm', () => slider.fill('62'), true);
    await page.waitForFunction((n) => window.__toileSimulation.info().vertices > n, fine, { timeout: 120_000 });
    await toRest(page, problems, 'A-line skirt M, 62 cm long');
    await atWaist([3, 4, 5], 'after the length slider');
    fine = (await sim(page, 'info')).vertices;
    await change(
      page,
      'the longest skirt',
      async () => {
        await slider.focus();
        await page.keyboard.press('End');
      },
      null,
    );
    await page.waitForFunction((n) => window.__toileSimulation.info().vertices > n, fine, { timeout: 120_000 });
    await toRest(page, problems, 'A-line skirt M, 90 cm long');
    await atWaist([3, 4, 5], 'at the end of the length slider');
    await views(page, 'skirt-long');
    // A larger size: from the drape too.
    await change(page, 'size XL', () => toolbar.getByRole('radio', { name: 'XL', exact: true }).click(), true);
    await toRest(page, problems, 'A-line skirt XL, 90 cm long');
    await atWaist([3, 4, 5], 'size XL', (1.063 * 167) / 162.5);
    // The elastic waist: other pieces, from their placement, one undo step.
    await change(page, 'an elastic waist', () => toolbar.getByRole('radio', { name: 'Elastic', exact: true }).click(), false);
    await waitForPlaced(page, 4);
    await toRest(page, problems, 'A-line skirt XL with an elastic waist');
    await atWaist([2, 3], 'the elastic', (1.063 * 167) / 162.5);
    await views(page, 'skirt-elastic');
    await gpuAgainstCpu(page);
    await page.getByRole('button', { name: 'Undo', exact: true }).click();
    await toolbar.getByRole('radio', { name: 'Zip', exact: true }).and(page.locator('[aria-checked="true"]')).waitFor();
    await waitForPlaced(page, 6);
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Dress template (v2 ticket 06): the shift dress card makes the design with a round neck and no sleeves; it sews and rests on the avatar with its darts and seams closed, and the GPU matches the CPU; a boat neck and long sleeves from the Details tab sew and rest too', async () => {
    const { context, page, problems } = await openHome();
    await openDesign(page, 'shift-dress', 6);
    const toolbar = page.locator('.toolbar');
    await toolbar.getByRole('radio', { name: 'Regular', exact: true }).waitFor();
    await toolbar.getByRole('spinbutton', { name: 'Skirt length' }).waitFor();
    await shot(page, 'dress-placed');
    await fromPlacement(page);
    await toRest(page, problems, 'shift dress M, round neck, no sleeves');
    await views(page, 'dress-round');
    await gpuAgainstCpu(page);
    const panel = page.locator('.library .panel');
    await page.getByRole('toolbar', { name: 'Library' }).getByRole('radio', { name: 'Details' }).click();
    for (const [name, pieces] of [['Boat neck', 6], ['Long sleeve', 8]]) {
      await change(page, name, () => panel.getByRole('button', { name, exact: true }).click(), false);
      await waitForPlaced(page, pieces);
    }
    await toRest(page, problems, 'shift dress M, boat neck, long sleeves');
    await views(page, 'dress-long');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Skirt template (v2 ticket 06) in Vietnamese, and the dress: the cards and the Templates panel have their names and pictures; the toolbar has the options; no English text; Details lists those of the skirt and of the dress; the steps of How it is drafted; the toolbar keeps to two rows at 1180 px; axe', async () => {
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
    await page.setViewportSize({ width: 1180, height: 820 });
    assert.ok((await toolbarLines(page)) <= 2, `the skirt's toolbar at 1180 px has ${await toolbarLines(page)} rows`);
    await shot(page, 'skirt-1180-vi');
    await page.setViewportSize(LAPTOP);
    await formulaSteps(page, 'skirt');
    await page.locator('.library').getByRole('radio', { name: 'Bộ phận' }).click();
    // v2 tickets 18 and 24: the skirt has box pleats, side slits, a ruffle and pockets (knife pleats are not offered).
    await page.locator('.library .panel [data-detail="slit-side-skirt"]').waitFor();
    assert.deepEqual(await page.locator('.library .panel section h3').allInnerTexts(), ['Eo', 'Sườn', 'Gấu', 'Túi']);
    assert.deepEqual(await page.locator('.library .panel [data-attach="waist"] .name').allInnerTexts(), ['Ly hộp']);
    assert.deepEqual(await clipped(page), []);
    await shot(page, 'skirt-details-vi');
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
    await page.setViewportSize({ width: 1180, height: 820 });
    assert.ok((await toolbarLines(page)) <= 2, `the dress's toolbar at 1180 px has ${await toolbarLines(page)} rows`);
    await shot(page, 'dress-1180-vi');
    await page.setViewportSize(LAPTOP);
    await formulaSteps(page, 'dress');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Details (v2 ticket 18): a chest pocket on the T-shirt, then a ruffle, patch pockets and side slits on the skirt, then side slits on the dress: each is one undo step, and each garment rests on the avatar with its seams closed', async () => {
    const panelOf = async (page) => {
      await page.getByRole('toolbar', { name: 'Library' }).getByRole('radio', { name: 'Details' }).click();
      const panel = page.locator('.library .panel');
      await panel.waitFor();
      return panel;
    };
    const pressed = (page, id, on) => page.waitForFunction(([d, v]) => document.querySelector(`.library .panel [data-detail="${d}"]`)?.getAttribute('aria-pressed') === v, [id, String(on)], { timeout: 20_000 });
    /** A tap on the detail: the cloth is built again. One Undo takes it off and Redo puts it back. */
    async function apply(page, panel, id, undoToo = true) {
      await change(page, id, () => panel.locator(`[data-detail="${id}"]`).click(), null);
      await pressed(page, id, true);
      if (!undoToo) return;
      await page.getByRole('button', { name: 'Undo', exact: true }).click();
      await pressed(page, id, false);
      await page.getByRole('button', { name: 'Redo', exact: true }).click();
      await pressed(page, id, true);
    }
    /** The front, side and back, then close views at the height `y` of the view. */
    async function looks(page, name, y, x = 0.5) {
      for (const [key, side] of [['1', 'front'], ['3', 'left'], ['2', 'back']]) {
        await page.locator(CANVAS_3D).focus();
        await page.keyboard.press(key);
        await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))));
        await shot(page, `${name}-${side}`);
      }
      for (const [key, side] of [['1', 'near'], ['3', 'near-side']]) {
        await page.locator(CANVAS_3D).focus();
        await page.keyboard.press('0');
        await page.keyboard.press(key);
        await closeUp(page, y, 1.2, `${name}-${side}`, x);
      }
      await page.locator(CANVAS_3D).focus();
      await page.keyboard.press('0');
    }

    const tshirt = await openHome();
    await openDesign(tshirt.page, 'tshirt', 6);
    let panel = await panelOf(tshirt.page);
    await apply(tshirt.page, panel, 'pocket-chest-t-shirt');
    // The pocket piece is on the avatar too, sewn onto the front (v2 ticket 26).
    await waitForPlaced(tshirt.page, 7);
    await toRest(tshirt.page, tshirt.problems, 'T-shirt M with a chest pocket');
    await looks(tshirt.page, 'v2t18-pocket-tshirt', 0.33, 0.55);
    assert.deepEqual(tshirt.problems, []);
    await tshirt.context.close();

    const skirt = await openHome();
    await openDesign(skirt.page, 'a-line-skirt', 6);
    panel = await panelOf(skirt.page);
    await apply(skirt.page, panel, 'slit-side-skirt', false);
    await apply(skirt.page, panel, 'pocket-patch-skirt', false);
    await apply(skirt.page, panel, 'ruffle-hem-skirt');
    await waitForPlaced(skirt.page, 10);
    await toRest(skirt.page, skirt.problems, 'A-line skirt M with side slits, patch pockets and a ruffle');
    await looks(skirt.page, 'v2t18-skirt', 0.5);
    // Remove takes a detail off: one undo step.
    await panel.getByRole('button', { name: 'Remove the detail from: Hems' }).click();
    await pressed(skirt.page, 'ruffle-hem-skirt', false);
    await skirt.page.getByRole('button', { name: 'Undo', exact: true }).click();
    await pressed(skirt.page, 'ruffle-hem-skirt', true);
    assert.deepEqual(skirt.problems, []);
    await skirt.context.close();

    const dress = await openHome();
    await openDesign(dress.page, 'shift-dress', 6);
    panel = await panelOf(dress.page);
    await apply(dress.page, panel, 'slit-side-dress');
    await waitForPlaced(dress.page, 6);
    await toRest(dress.page, dress.problems, 'shift dress M with side slits');
    await looks(dress.page, 'v2t18-slit-dress', 0.68);
    assert.deepEqual(dress.problems, []);
    await dress.context.close();
  });

  await check('Box pleats (v2 ticket 24): chosen from the Details list on a short A-line skirt, the skirt rests with its seams closed; one undo takes them off', async () => {
    // Few pixels and a short skirt: the software GPU takes minutes to bring this cloth to rest.
    const { context, page, problems } = await openHome({ deviceScaleFactor: 0.5 });
    await openDesign(page, 'a-line-skirt', 6);
    const length = page.locator('.toolbar').getByRole('spinbutton', { name: 'Skirt length' });
    await change(page, 'a skirt of 35 cm', async () => {
      await length.fill('35');
      await length.press('Enter');
    }, null);
    await page.getByRole('toolbar', { name: 'Library' }).getByRole('radio', { name: 'Details' }).click();
    const item = page.locator('.library .panel [data-detail="pleats-box-skirt"]');
    const chosen = (on) => page.waitForFunction((v) => document.querySelector('.library .panel [data-detail="pleats-box-skirt"]')?.getAttribute('aria-pressed') === v, String(on), { timeout: 20_000 });
    await change(page, 'box pleats', () => item.click(), null);
    await chosen(true);
    await waitForPlaced(page, 6);
    await toRest(page, problems, 'A-line skirt M, 35 cm, with box pleats', 1_800_000);
    for (const [key, side] of [['1', 'front'], ['3', 'side'], ['2', 'back']]) {
      await page.locator(CANVAS_3D).focus();
      await page.keyboard.press(key);
      await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))));
      await shot(page, `v2t24-box-pleats-${side}`);
    }
    await page.getByRole('button', { name: 'Undo', exact: true }).click();
    await chosen(false);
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

  /** The wheel on the canvas at (`x`, `y`) (shares of its size) until the camera is nearer than `distance` m. */
  async function closeUp(page, y, distance, name, x = 0.5) {
    const box = await page.locator(CANVAS_3D).boundingBox();
    const frame = () => page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))));
    await page.mouse.move(box.x + box.width * x, box.y + box.height * y);
    for (let i = 0; i < 40; i++) {
      if (Number(await page.locator(CANVAS_3D).getAttribute('data-distance')) < distance) break;
      await page.mouse.wheel(0, -60);
      await frame();
    }
    await page.mouse.move(0, 0);
    await frame();
    await shot(page, name);
  }

  /** The front, side and back views (the keys 1, 3 and 2), then close-ups of the collar and a cuff. */
  async function shirtViews(page, name) {
    for (const [key, side] of [['1', 'front'], ['3', 'left'], ['2', 'back']]) {
      await page.locator(CANVAS_3D).focus();
      await page.keyboard.press(key);
      await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))));
      await shot(page, `${name}-${side}`);
    }
    for (const [key, side, y, x] of [['1', 'collar-front', 0.19, 0.5], ['3', 'collar-side', 0.19, 0.5], ['1', 'cuff', 0.41, 0.31]]) {
      await page.locator(CANVAS_3D).focus();
      await page.keyboard.press('0');
      await page.keyboard.press(key);
      await closeUp(page, y, 0.9, `${name}-${side}`, x);
    }
    // Back to the whole body: a close view makes each frame much slower for a software GPU.
    await page.locator(CANVAS_3D).focus();
    await page.keyboard.press('0');
  }

  /** The yoke is in the toolbar's More menu. */
  async function yokeInMore(page, more, names) {
    await page.locator('.toolbar').getByRole('button', { name: more, exact: true }).click();
    for (const name of names) await page.getByRole('radio', { name, exact: true }).waitFor();
    await page.keyboard.press('Escape');
  }

  /** A tap on the collar, a cuff and the placket selects its part (v2 ticket 08), with the options a user expects. */
  async function shirtParts(page) {
    const at = async (option) => {
      const box = await page.locator(`[data-handle="${option}"]`).boundingBox();
      return [box.x + box.width / 2, box.y + box.height / 2];
    };
    const collar = await at('standHeight');
    const hem = await at('length');
    const sleeve = await at('sleeveLength');
    const canvas = await page.locator(CANVAS_3D).boundingBox();
    // The camera is at the front: the placket is on the middle of the view.
    const centre = canvas.x + canvas.width / 2;
    const points = {
      // Its handle is on the top edge.
      collar: [collar[0], collar[1] + 8],
      // The cuff is past the hem of the sleeve, away from the body.
      cuff: [sleeve[0] + (sleeve[0] < centre ? -4 : 4), sleeve[1] + 10],
      placket: [centre, (collar[1] + hem[1]) / 2],
    };
    const wrong = [];
    for (const [part, title, options] of [
      // Each has buttons on it: the trims are in the toolbar.
      ['cuff', 'Sleeves', ['style', 'detail:armhole:sleeveLength', 'detail:armhole:cuffHeight', 'fabric', 'trims']],
      ['placket', 'Body', ['option:fit', 'option:length', 'fabric', 'trims']],
      ['collar', 'Neckline', ['style', 'detail:neckline:standHeight', 'detail:neckline:collarWidth', 'fabric', 'trims']],
    ]) {
      await page.mouse.click(...points[part]);
      // The pick reads the cloth back from the GPU: the selection comes a little later.
      await page.waitForFunction(() => !document.querySelector('.toolbar h2')?.innerText.trim().endsWith('Design'), null, { timeout: 30_000 }).catch(() => {});
      const found = await page.evaluate(() => ({
        title: document.querySelector('.toolbar h2')?.innerText.replace(/\s+/g, ' ').trim(),
        options: [...document.querySelectorAll('.toolbar .option')].map((o) => o.dataset.option),
        handles: [...document.querySelectorAll('.handle:not(.idle)')].map((h) => h.dataset.handle),
      }));
      console.log(`      tap on the ${part}: ${found.title}: ${found.options.join(', ')}; handles: ${found.handles.join(', ')}`);
      await shot(page, `shirt-tap-${part}`);
      if (!found.title.endsWith(title) || String(found.options) !== String(options)) wrong.push({ part, ...found });
      if (part === 'collar') {
        // The collar's pieces are placed at the back and a handle is on one half of them: from the
        // front they do not show, from the right side they do.
        await page.locator(CANVAS_3D).focus();
        await page.keyboard.press('4');
        await page.locator('.handle:not(.idle)[data-handle="standHeight"]').waitFor({ timeout: 30_000 }).catch(() => wrong.push({ part, noHandleFromTheSide: true }));
        await shot(page, 'shirt-tap-collar-side');
        await page.keyboard.press('1');
      }
      await page.mouse.click(canvas.x + 30, canvas.y + 30);
      await page.waitForFunction(() => document.querySelector('.toolbar h2')?.innerText.trim().endsWith('Design'));
    }
    assert.deepEqual(wrong, []);
  }

  await check('Shirt template (v2 ticket 07): the shirt card makes the design with a shirt collar and cuffed sleeves; it sews and rests on the avatar with every seam closed, with its buttons and topstitch drawn, and the GPU matches the CPU; a mandarin collar from the Details tab sews and rests too; a tap on the collar, a cuff and the placket selects its part', async () => {
    const { context, page, problems } = await openHome();
    await openDesign(page, 'shirt', 10);
    const toolbar = page.locator('.toolbar');
    await toolbar.getByRole('radio', { name: 'Regular', exact: true }).waitFor();
    await yokeInMore(page, 'More', ['With yoke', 'Without yoke']);
    await shot(page, 'shirt-placed');
    await fromPlacement(page);
    await toRest(page, problems, 'shirt M with its collar and cuffs');
    const trims = await page.evaluate(() => window.__toileLook.trims());
    console.log(`      ${trims} trims drawn`);
    assert.ok(trims > 0, 'the buttons and topstitch are drawn');
    await collarIsLaid(page);
    await shirtParts(page);
    await shirtViews(page, 'shirt');
    await gpuAgainstCpu(page);
    const panel = page.locator('.library .panel');
    await page.getByRole('toolbar', { name: 'Library' }).getByRole('radio', { name: 'Details' }).click();
    await panel.getByRole('button', { name: 'Shirt collar', exact: true }).and(page.locator('[aria-pressed="true"]')).waitFor();
    await change(page, 'a mandarin collar', () => panel.getByRole('button', { name: 'Mandarin collar', exact: true }).click(), false);
    await waitForPlaced(page, 9);
    await toRest(page, problems, 'shirt M with a mandarin collar');
    await shirtViews(page, 'shirt-mandarin');
    await panel.getByRole('button', { name: 'Peter Pan collar', exact: true }).waitFor();
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Shirt template (v2 ticket 21) without WebGPU: the shirt rests on the CPU with its collar laid on the garment, as with WebGPU', async () => {
    const { context, page, problems } = await openPlain(undefined, { viewport: LAPTOP, deviceScaleFactor: 1 });
    await page.goto(url);
    await page.getByTestId('home').waitFor();
    await page.waitForFunction(() => document.querySelector('[data-template="shirt"]')?.disabled === false, null, { timeout: 30_000 });
    await openDesign(page, 'shirt', 10);
    await toRest(page, problems, 'shirt M on the CPU');
    await collarIsLaid(page);
    await shot(page, 'shirt-cpu');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Shirt template (v2 ticket 07) in Vietnamese: the card with its name and picture; the toolbar has the options; no English text; Details lists the collars and the sleeves; the steps of How it is drafted; the toolbar keeps to two rows at 1180 px; axe', async () => {
    const { context, page, problems } = await openHome({ locale: 'vi-VN', firstStart: true });
    const card = page.locator('[data-template="shirt"]');
    assert.match(await card.innerText(), /Áo sơ mi/);
    assert.equal(await card.locator('svg path.outline').count(), 1);
    await assertNoEnglish(page, fragments, 'the home screen');
    await shot(page, 'shirt-home-vi');
    await openDesign(page, 'shirt', 10);
    const toolbar = page.locator('.toolbar');
    await toolbar.getByRole('radio', { name: 'Vừa', exact: true }).waitFor();
    await yokeInMore(page, 'Thêm', ['Có đô', 'Không đô']);
    await assertNoEnglish(page, fragments, 'the design editor with the shirt');
    assert.deepEqual(await clipped(page), []);
    await axe(page, 'the shirt design, Vietnamese');
    await shot(page, 'shirt-design-vi');
    await page.setViewportSize({ width: 1180, height: 820 });
    assert.ok((await toolbarLines(page)) <= 2, `the shirt's toolbar at 1180 px has ${await toolbarLines(page)} rows`);
    await shot(page, 'shirt-1180-vi');
    await page.setViewportSize(LAPTOP);
    await page.locator('.library').getByRole('radio', { name: 'Bộ phận' }).click();
    for (const name of ['Cổ sơ mi', 'Cổ trụ', 'Cổ lá sen', 'Tay măng sét']) await page.locator('.library .panel').getByRole('button', { name, exact: true }).waitFor();
    await assertNoEnglish(page, fragments, 'the details of the shirt');
    await shot(page, 'shirt-details-vi');
    await formulaSteps(page, 'shirt');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Shirt template (v2 ticket 07): the pattern PDF of the shirt has no error in pdf.js, with the names of the pieces, how many to cut and the button places', async () => {
    const reader = await pdfReader(browser);
    const { context, page, problems } = await openHome();
    await openDesign(page, 'shirt', 10);
    // The strip's "Add design" lists the shirt (v2 ticket 12).
    await page.locator('.strip').getByRole('button', { name: 'Add design', exact: true }).click();
    await page.getByRole('menuitem', { name: 'Shirt', exact: true }).waitFor();
    await page.keyboard.press('Escape');
    await page.getByRole('button', { name: 'Export', exact: true }).click();
    await page.getByRole('menuitem', { name: 'Export pattern (PDF)' }).click();
    const dialog = page.getByRole('dialog', { name: 'Export pattern' });
    await dialog.waitFor();
    await dialog.getByRole('radio', { name: 'One A0 sheet' }).click();
    const [download] = await Promise.all([page.waitForEvent('download', { timeout: 60_000 }), dialog.getByRole('button', { name: 'Make PDF' }).click()]);
    const info = await reader.open(await readFile(await download.path()));
    assert.deepEqual(info.warnings, []);
    const words = [];
    for (let n = 1; n <= info.pages; n++) words.push(...(await reader.words(n)).map((w) => w.text));
    const text = words.join(' ');
    console.log(`      ${info.pages} A0 sheets`);
    for (const name of ['Left front', 'Yoke', 'Collar stand', 'Left cuff', 'Button or buttonhole', 'Cut 2 on the fold']) {
      assert.ok(text.includes(name), `"${name}" is on the sheet: ${text.slice(0, 900)}`);
    }
    await reader.close();
    assert.deepEqual(problems, []);
    await context.close();
  });
}
