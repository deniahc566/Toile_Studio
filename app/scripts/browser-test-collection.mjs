// Browser checks of v2 ticket 12 (the collection), run by browser-test.mjs with its helpers. In the
// design editor: the strip adds a design from a template, duplicates, renames, moves and deletes,
// and Undo brings a deleted design back; a reload keeps the designs. The grid shows the designs
// side by side with the pictures of their drapes, made without a solver; after the reload only the
// design on screen has a drape, and "Drape the other designs" drapes the rest one after the other.
import assert from 'node:assert/strict';
import { resize, targetProblems } from './browser-test-window.mjs';

const CANVAS_3D = '.view[data-view="3d"] canvas';
const PORTRAIT = { width: 1024, height: 1366 };
const LAPTOP = { width: 1280, height: 800 };
/** A drape in software can take this long on a busy machine. */
const DRAPE = 900_000;

export async function collectionChecks(h) {
  const { check, browser, url, axe, shot } = h;

  async function openHome(options = {}) {
    const context = await browser.newContext({ deviceScaleFactor: 1, viewport: LAPTOP, ...options });
    const page = await context.newPage();
    const problems = [];
    page.on('pageerror', (error) => problems.push(`page error: ${error.message}`));
    page.on('console', (message) => {
      if (message.type() === 'error' || message.type() === 'warning') problems.push(`console ${message.type()}: ${message.text()}`);
    });
    await page.goto(url);
    await ready(page);
    return { context, page, problems };
  }

  const ready = (page) =>
    page.waitForFunction(
      () => !document.querySelector('[data-testid="splash"]') && document.querySelector('[data-template="tshirt"]')?.disabled === false,
      null,
      { timeout: 30_000 },
    );

  /** The cloth of the design on screen is built (all its pieces are in it). */
  const clothOn = (page) =>
    page.waitForFunction(
      (sel) => {
        const canvas = document.querySelector(sel);
        return ['running', 'rest'].includes(canvas?.dataset.simulation) && canvas.dataset.placed === '0';
      },
      CANVAS_3D,
      { timeout: 120_000 },
    );

  const rest = (page) => page.waitForFunction((sel) => document.querySelector(sel)?.dataset.simulation === 'rest', CANVAS_3D, { timeout: DRAPE });

  const strip = (page) => page.locator('section.strip');
  /** The names of the designs in the strip, in order. */
  const names = (page) => strip(page).locator('li.design .name').allInnerTexts();
  const shownName = (page) => strip(page).locator('li.design[aria-current="true"] .name').innerText();

  /** `item` of the menu that `button` of the strip opens. */
  async function command(page, button, item) {
    await strip(page).getByRole('button', { name: button }).click();
    await page.getByRole('menu').waitFor();
    await page.getByRole('menuitem', { name: item }).click();
    await page.getByRole('menu').waitFor({ state: 'detached' });
  }

  const undo = (page) => page.keyboard.press('ControlOrMeta+z');

  const card = (page, name) => page.getByTestId('collection').locator('button.card', { has: page.locator('.name', { hasText: new RegExp(`^${name}$`) }) });

  /** How much of a card's picture is the garment, 0 to 1. */
  const coverage = (page, name) =>
    card(page, name)
      .locator('canvas')
      .evaluate((canvas) => {
        const { data } = canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height);
        let there = 0;
        for (let i = 3; i < data.length; i += 4) if (data[i] > 0) there++;
        return there / (canvas.width * canvas.height);
      });

  await check('v2 ticket 12, the collection: the strip adds, duplicates, renames, moves and deletes designs, each one undo step; the grid shows each design with the picture of its drape, and after a reload drapes the others one after the other; touch targets; axe', async () => {
    // Touch density, as on the iPad.
    const { context, page, problems } = await openHome({ hasTouch: true });
    try {
      await page.locator('[data-template="tshirt"]').click();
      await page.getByTestId('studio').waitFor();
      await rest(page);
      await clothOn(page);
      await page.getByRole('button', { name: 'Close message' }).first().click({ timeout: 1000 }).catch(() => {});

      // The strip.
      await command(page, 'Add design', 'A-line skirt');
      assert.deepEqual(await names(page), ['T-shirt', 'A-line skirt']);
      assert.equal(await shownName(page), 'A-line skirt');
      await rest(page);
      await command(page, 'Commands for A-line skirt', 'Duplicate design');
      assert.deepEqual(await names(page), ['T-shirt', 'A-line skirt', 'A-line skirt 2']);
      await command(page, 'Commands for A-line skirt 2', 'Rename design…');
      const dialog = page.getByRole('dialog', { name: 'Rename design' });
      await dialog.getByRole('textbox', { name: 'Name' }).fill('Long skirt');
      await dialog.getByRole('button', { name: 'Rename', exact: true }).click();
      await dialog.waitFor({ state: 'detached' });
      assert.deepEqual(await names(page), ['T-shirt', 'A-line skirt', 'Long skirt']);
      // The grip, with the keyboard and with a drag.
      await strip(page).getByRole('button', { name: 'Move Long skirt' }).press('ArrowLeft');
      assert.deepEqual(await names(page), ['T-shirt', 'Long skirt', 'A-line skirt']);
      const grip = await strip(page).getByRole('button', { name: 'Move Long skirt' }).boundingBox();
      const first = await strip(page).locator('li.design').first().boundingBox();
      await page.mouse.move(grip.x + grip.width / 2, grip.y + grip.height / 2);
      await page.mouse.down();
      await page.mouse.move(first.x + 4, first.y + first.height / 2, { steps: 6 });
      await shot(page, 'collection-strip-drag');
      await page.mouse.up();
      assert.deepEqual(await names(page), ['Long skirt', 'T-shirt', 'A-line skirt']);
      await undo(page);
      assert.deepEqual(await names(page), ['T-shirt', 'Long skirt', 'A-line skirt']);
      await clothOn(page);
      await command(page, 'Commands for Long skirt', 'Delete design');
      assert.deepEqual(await names(page), ['T-shirt', 'A-line skirt']);
      assert.equal(await page.getByRole('dialog').count(), 0, 'no question');
      await undo(page);
      assert.deepEqual(await names(page), ['T-shirt', 'Long skirt', 'A-line skirt']);
      assert.equal(await shownName(page), 'Long skirt');
      await command(page, 'Commands for Long skirt', 'Delete design');
      assert.deepEqual(await names(page), ['T-shirt', 'A-line skirt']);

      // The grid: every design has a drape, so both cards get a picture.
      await strip(page).getByRole('button', { name: 'T-shirt' }).click();
      await clothOn(page);
      await rest(page);
      const toggle = strip(page).getByRole('button', { name: 'All designs' });
      await toggle.click();
      const collection = page.getByTestId('collection');
      await collection.waitFor();
      await card(page, 'T-shirt').locator('canvas').waitFor({ timeout: 120_000 });
      await card(page, 'A-line skirt').locator('canvas').waitFor({ timeout: 120_000 });
      assert.ok((await coverage(page, 'T-shirt')) > 0.08, 'the T-shirt is in its picture');
      assert.ok((await coverage(page, 'A-line skirt')) > 0.08, 'the skirt is in its picture');
      assert.equal(await collection.getByRole('button', { name: 'Drape the other designs' }).count(), 0);
      await shot(page, 'collection-grid-en-1280');
      await axe(page, 'the collection');
      await resize(page, PORTRAIT);
      await shot(page, 'collection-grid-en-1024');
      assert.deepEqual(await targetProblems(page, '[data-testid="collection"], section.strip'), []);
      await resize(page, LAPTOP);
      // Escape closes it, and the focus goes back to the button.
      await page.keyboard.press('Escape');
      await collection.waitFor({ state: 'detached' });
      assert.equal(await page.evaluate(() => document.activeElement?.textContent?.trim()), 'All designs');

      // A reload keeps the designs; only the one on screen drapes.
      await page.getByRole('button', { name: 'Home', exact: true }).click();
      await page.getByTestId('recent-project').first().waitFor();
      await page.waitForTimeout(2000);
      await page.reload();
      await ready(page);
      await page.getByTestId('recent-project').first().click();
      await page.getByTestId('studio').waitFor();
      assert.deepEqual(await names(page), ['T-shirt', 'A-line skirt']);
      assert.equal(await shownName(page), 'T-shirt');
      await clothOn(page);
      await rest(page);
      await strip(page).getByRole('button', { name: 'All designs' }).click();
      await card(page, 'T-shirt').locator('canvas').waitFor({ timeout: 120_000 });
      assert.match(await card(page, 'A-line skirt').innerText(), /Not draped yet/);
      await shot(page, 'collection-grid-undraped');
      await collection.getByRole('button', { name: 'Drape the other designs' }).click();
      await card(page, 'A-line skirt').locator('canvas').waitFor({ timeout: DRAPE });
      // The design that was on screen is back.
      await page.waitForFunction(() => document.querySelector('section.strip li[aria-current="true"] .name')?.textContent === 'T-shirt');
      assert.ok((await coverage(page, 'A-line skirt')) > 0.08);
      // A card shows its design.
      await card(page, 'A-line skirt').click();
      await collection.waitFor({ state: 'detached' });
      assert.equal(await shownName(page), 'A-line skirt');
      await clothOn(page);
      await shot(page, 'collection-after-choose');
      assert.deepEqual(problems, []);
    } finally {
      await context.close();
    }
  });
}
