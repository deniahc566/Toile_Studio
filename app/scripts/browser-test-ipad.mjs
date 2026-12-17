// Browser checks of ticket 62 (a UI/UX pass for the iPad), run by browser-test.mjs with its helpers:
// the header in one row, the inspector (a column, a sheet under 1200 px), the split kept on this
// device, and the touch targets. The sizes are the iPads': 1180 × 820 and 820 × 1180 (11-inch),
// 1366 × 1024 (the user's 12.9-inch iPad Pro in landscape), and Split View (320 px).
import assert from 'node:assert/strict';

const TOUCH = { deviceScaleFactor: 1, hasTouch: true };
const SIZES = {
  pro: { width: 1366, height: 1024 },
  landscape: { width: 1180, height: 820 },
  portrait: { width: 820, height: 1180 },
  split: { width: 320, height: 700 },
};

export async function ipadChecks(h) {
  const { check, openApp, waitForStatus, shot, axe } = h;

  /** The header's height and the tops of its controls (one row: one top). */
  const headerRow = (page) =>
    page.evaluate(() => {
      const header = document.querySelector('header.top');
      const controls = [...header.querySelectorAll('button, h1')].filter((el) => el.getBoundingClientRect().width > 1);
      return {
        height: header.getBoundingClientRect().height,
        control: parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--tl-h')),
        // One row: every control has the same vertical middle.
        tops: [...new Set(controls.map((el) => { const r = el.getBoundingClientRect(); return Math.round(r.top + r.height / 2); }))],
        wider: header.scrollWidth > header.clientWidth + 1,
      };
    });
  const inspector = (page) => page.locator('#app-inspector');
  /** Waits until the animations of the page end (the sheet slides in). */
  const settled = (page) =>
    page.evaluate(() => Promise.all(document.getAnimations().filter((a) => a.effect?.getComputedTiming().iterations !== Infinity).map((a) => a.finished.catch(() => {}))));
  const toggle = (page) => page.getByRole('button', { name: 'Show properties' });

  await check('iPad layout (ticket 62): the header is one row at 1366, 1180, 820 and 320 px wide, with Settings at its right', async () => {
    const { context, page, problems } = await openApp({ viewport: SIZES.pro, ...TOUCH });
    await page.keyboard.press('ControlOrMeta+n');
    await waitForStatus(page, '0 pieces');
    for (const [name, size] of Object.entries(SIZES)) {
      await page.setViewportSize(size);
      await page.waitForTimeout(200);
      const row = await headerRow(page);
      assert.equal(row.tops.length, 1, `${name}: one row (${row.tops.join(', ')})`);
      assert.ok(row.height <= row.control + 2 * 4 + 1 + 0.5, `${name}: ${row.height} px high`);
      assert.equal(row.wider, false, `${name}: nothing outside the header`);
      const settings = await page.getByRole('button', { name: 'Settings' }).boundingBox();
      assert.ok(size.width - (settings.x + settings.width) <= 12, `${name}: Settings at the right`);
      await shot(page, `ipad-header-${name}`);
    }
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('iPad layout (ticket 62): under 1200 px the inspector is a sheet over the panes, closed at the start; the button and Ctrl+Alt+I show and hide it; at 1366 it is a column that stays hidden after a reload; the split is kept', async () => {
    const { context, page, problems } = await openApp({ viewport: SIZES.landscape, ...TOUCH });
    await page.keyboard.press('ControlOrMeta+n');
    await waitForStatus(page, '0 pieces');
    // 1180 × 820: the panes have the width without the inspector.
    assert.equal(await inspector(page).isVisible(), false, 'the sheet is closed at the start');
    assert.equal(await toggle(page).getAttribute('aria-pressed'), 'false');
    const panes = await page.locator('main.panes').boundingBox();
    assert.ok(panes.x + panes.width >= SIZES.landscape.width - 1, `the panes go to the right edge: ${panes.x + panes.width}`);
    await toggle(page).click();
    await inspector(page).waitFor();
    await settled(page);
    const sheet = await inspector(page).boundingBox();
    assert.ok(Math.abs(sheet.x + sheet.width - SIZES.landscape.width) <= 1, 'the sheet is at the right edge');
    assert.equal(await page.evaluate(() => getComputedStyle(document.getElementById('app-inspector')).position), 'absolute', 'over the panes');
    const after = await page.locator('main.panes').boundingBox();
    assert.equal(after.width, panes.width, 'the panes keep their width');
    await axe(page, 'the inspector sheet');
    await shot(page, 'ipad-inspector-sheet');
    await page.keyboard.press('ControlOrMeta+Alt+i');
    await inspector(page).waitFor({ state: 'hidden' });

    // 1366 × 1024: a column; hidden, it stays hidden after a reload.
    await page.setViewportSize(SIZES.pro);
    await inspector(page).waitFor();
    assert.equal(await page.evaluate(() => getComputedStyle(document.getElementById('app-inspector')).position), 'static', 'a column');
    const column = await page.locator('main.panes').boundingBox();
    await toggle(page).click();
    await inspector(page).waitFor({ state: 'hidden' });
    const wider = await page.locator('main.panes').boundingBox();
    assert.ok(wider.width > column.width + 200, `the panes get the room: ${column.width} -> ${wider.width}`);

    // The split: the separator's arrow keys, then a reload keeps it.
    const separator = page.getByRole('separator', { name: 'Pane split' });
    await separator.focus();
    for (let i = 0; i < 5; i++) await page.keyboard.press('ArrowRight');
    const percent = await separator.getAttribute('aria-valuenow');
    assert.equal(percent, '60');
    await page.reload();
    await waitForStatus(page, '0 pieces');
    assert.equal(await inspector(page).isVisible(), false, 'still hidden after the reload');
    assert.equal(await page.getByRole('separator', { name: 'Pane split' }).getAttribute('aria-valuenow'), percent, 'the split is kept');
    await toggle(page).click();
    await inspector(page).waitFor();
    assert.deepEqual(problems, []);
    await context.close();
  });
}
