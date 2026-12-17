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
        wider: header.scrollWidth > header.clientWidth + 1 || header.getBoundingClientRect().width > window.innerWidth + 0.5,
      };
    });
  const inspector = (page) => page.locator('#app-inspector');
  /** Waits until the animations of the page end (the sheet slides in). */
  const settled = (page) =>
    page.evaluate(() => Promise.all(document.getAnimations().filter((a) => a.effect?.getComputedTiming().iterations !== Infinity).map((a) => a.finished.catch(() => {}))));
  const toggle = (page) => page.getByRole('button', { name: 'Show properties' });

  for (const [density, options] of [['touch', TOUCH], ['compact', { deviceScaleFactor: 1 }]]) await check(`iPad layout (ticket 62): the header is one row at 1366, 1180, 820 and 320 px wide, with Settings at its right (${density} density)`, async () => {
    const { context, page, problems } = await openApp({ viewport: SIZES.pro, ...options });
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
      await shot(page, `ipad-header-${name}-${density}`);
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

  await check('Placement point names (ticket 62): no two over each other and all inside the 3D pane, at 1366 x 1024, 1180 x 820 and 820 x 1180', async () => {
    const { context, page, problems } = await openApp({ viewport: SIZES.pro, ...TOUCH });
    await page.getByRole('button', { name: 'File' }).click();
    await page.getByRole('menuitem', { name: 'Open sample' }).click();
    await waitForStatus(page, '2 pieces');
    const pane = page.getByRole('region', { name: '3D view' });
    for (const [name, size] of [['pro', SIZES.pro], ['landscape', SIZES.landscape], ['portrait', SIZES.portrait]]) {
      await page.setViewportSize(size);
      if (name === 'portrait') await page.getByRole('tab', { name: '3D view' }).click();
      const toggle = pane.getByRole('button', { name: 'Show placement points' });
      if ((await toggle.getAttribute('aria-pressed')) !== 'true') await toggle.click();
      await page.locator('[data-point="torso-front"]').waitFor();
      await page.waitForTimeout(300);
      const { labels, dots, area } = await page.evaluate(() => {
        const box = (el) => { const r = el.getBoundingClientRect(); return { left: r.left, top: r.top, right: r.right, bottom: r.bottom }; };
        return {
          labels: [...document.querySelectorAll('[data-label-for]')].map((el) => ({ key: el.dataset.labelFor, ...box(el) })),
          dots: document.querySelectorAll('[data-point]').length,
          area: box(document.querySelector('canvas[aria-label="3D view canvas"]')),
        };
      });
      assert.ok(labels.length >= 4, `${name}: ${labels.length} names for ${dots} points`);
      for (const label of labels) {
        assert.ok(label.left >= area.left && label.right <= area.right && label.top >= area.top && label.bottom <= area.bottom, `${name}: ${label.key} is inside the pane`);
      }
      for (let i = 0; i < labels.length; i++) {
        for (let j = i + 1; j < labels.length; j++) {
          const [a, b] = [labels[i], labels[j]];
          assert.ok(!(a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom), `${name}: ${a.key} and ${b.key} overlap`);
        }
      }
      await shot(page, `ipad-points-${name}`);
    }
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Press feedback and popovers (ticket 62): a button shrinks at pointer down; the File menu opens from its trigger in 120 ms and closes in 80 ms; with reduced motion nothing moves', async () => {
    for (const motion of ['no-preference', 'reduce']) {
      const { context, page, problems } = await openApp({ viewport: SIZES.pro, reducedMotion: motion });
      // A button (a menu button opens its menu at pointer down: that is its feedback).
      const button = toggle(page);
      const pressAt = await button.boundingBox();
      await page.mouse.move(pressAt.x + pressAt.width / 2, pressAt.y + pressAt.height / 2);
      await page.mouse.down();
      await page.waitForTimeout(100);
      // Within 100 ms of the press the button is smaller, on its way to 0.97 (a transition of
      // 120 ms: a busy machine draws it later, so read where it goes, not where it is).
      const pressed = await button.evaluate((el) => {
        const transition = el.getAnimations().find((a) => a.transitionProperty === 'transform');
        const timing = transition?.effect.getTiming();
        return {
          to: transition ? transition.effect.getKeyframes().at(-1).transform : getComputedStyle(el).transform,
          timing: timing ? [timing.delay, timing.duration] : null,
        };
      });
      await page.mouse.up();
      await button.click(); // the inspector back
      const file = page.getByRole('button', { name: 'File' });
      const box = await file.boundingBox();
      await file.click();
      const menu = page.getByRole('menu');
      await menu.waitFor();
      if (motion === 'reduce') {
        assert.equal(pressed.to, 'none', 'no size change with reduced motion');
      } else {
        // A transition to 0.97 that starts at the press, with no delay, in 120 ms.
        assert.match(pressed.to, /^(scale\(0\.97\)|matrix\(0\.97, 0, 0, 0\.97, 0, 0\))$/, `to 0.97: ${JSON.stringify(pressed)}`);
        assert.deepEqual(pressed.timing, [0, 120], 'no delay, 120 ms');
        const opened = await menu.evaluate((el) => ({
          origin: getComputedStyle(el).transformOrigin,
          animations: el.getAnimations().map((a) => [a.animationName, a.effect.getTiming().duration]),
        }));
        assert.deepEqual(opened.animations, [['tl-pop-in', 120]], 'it opens in 120 ms');
        const [ox, oy] = opened.origin.split(' ').map(parseFloat);
        const menuBox = await menu.boundingBox();
        assert.ok(oy <= 8 && ox <= box.width, `it grows from the File button: origin ${opened.origin} in a ${menuBox.width} px menu`);
        await page.keyboard.press('Escape');
        const closing = await page.evaluate(() => document.querySelector('.tl-menu')?.getAnimations().map((a) => [a.animationName, a.effect.getTiming().duration]));
        assert.deepEqual(closing, [['tl-pop-out', 80]], 'it closes faster than it opens');
      }
      await page.keyboard.press('Escape');
      await menu.waitFor({ state: 'detached' });
      assert.deepEqual(problems, []);
      await context.close();
    }
  });

  /**
   * The touch targets in `scope` (a CSS selector): every visible control is 44 x 44 px or larger,
   * and two controls side by side or one over the other are 8 px apart. A segmented control's
   * options are one control (2 px apart); a field's input is inside its field.
   */
  const targetProblems = (page, scope) =>
    page.evaluate((scope) => {
      // A switch's row is its target (its label toggles it too).
      const selector = 'button, [role="radio"], [role="tab"], [role="menuitem"], [role="menuitemcheckbox"], [role="treeitem"], .tl-switch-row, [role="combobox"], .tl-field, a[href]';
      const roots = [...document.querySelectorAll(scope)];
      const all = roots.flatMap((root) => [...root.querySelectorAll(selector)]);
      const targets = all.filter((el) => {
        const r = el.getBoundingClientRect();
        if (r.width === 0 || r.height === 0 || getComputedStyle(el).visibility === 'hidden') return false;
        if (el.closest('.tl-statusbar, canvas')) return false;
        // Under the inspector sheet a pane's control is not a target (it cannot be tapped).
        const hit = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
        if (hit && !el.contains(hit) && !hit.contains(el)) return false;
        // An element inside another target (an input in its field, a select's trigger in its field) is part of it.
        return !all.some((other) => other !== el && other.contains(el));
      });
      const name = (el) => (el.getAttribute('aria-label') || el.textContent || el.className).trim().replace(/\s+/g, ' ').slice(0, 30);
      const problems = [];
      const boxes = targets.map((el) => ({ el, r: el.getBoundingClientRect() }));
      for (const { el, r } of boxes) {
        if (r.width < 43.5 || r.height < 43.5) problems.push(`${name(el)}: ${r.width.toFixed(1)} x ${r.height.toFixed(1)} px`);
      }
      for (let i = 0; i < boxes.length; i++) {
        for (let j = i + 1; j < boxes.length; j++) {
          const [a, b] = [boxes[i], boxes[j]];
          const seg = a.el.closest('.tl-seg');
          if (seg && seg === b.el.closest('.tl-seg')) continue;
          // The inspector sheet is a layer over the panes: its controls and the panes' are not side by side.
          if (Boolean(a.el.closest('.tl-inspector--sheet')) !== Boolean(b.el.closest('.tl-inspector--sheet'))) continue;
          const overlapX = Math.min(a.r.right, b.r.right) - Math.max(a.r.left, b.r.left);
          const overlapY = Math.min(a.r.bottom, b.r.bottom) - Math.max(a.r.top, b.r.top);
          let gap = null;
          if (overlapY > 0 && overlapX <= 0) gap = -overlapX;
          else if (overlapX > 0 && overlapY <= 0) gap = -overlapY;
          else if (overlapX > 0 && overlapY > 0) gap = -1;
          if (gap !== null && gap < 7.5) problems.push(`${name(a.el)} / ${name(b.el)}: ${gap.toFixed(1)} px apart`);
        }
      }
      return problems;
    }, scope);

  await check('Touch targets (ticket 62): at touch density every control of the header, the pane toolbars, the tool rail, the inspector, the pieces list and the menus is 44 x 44 px or larger, 8 px apart (1366 x 1024, 1180 x 820)', async () => {
    const { context, page, problems } = await openApp({ viewport: SIZES.pro, ...TOUCH });
    await page.getByRole('button', { name: 'File' }).click();
    await page.getByRole('menuitem', { name: 'Open sample' }).click();
    await waitForStatus(page, '2 pieces');
    await page.getByRole('treeitem').first().click();
    for (const [name, size] of [['pro', SIZES.pro], ['landscape', SIZES.landscape]]) {
      await page.setViewportSize(size);
      // Wait until the layout follows the width (a column from 1200 px, else a sheet).
      await page.waitForFunction((sheet) => document.getElementById('app-inspector')?.classList.contains('tl-inspector--sheet') === sheet, size.width < 1200);
      if (!(await inspector(page).isVisible())) await toggle(page).click();
      await inspector(page).waitFor();
      await settled(page);
      assert.deepEqual(await targetProblems(page, 'header.top, .tl-pane-header, .rail, #app-inspector'), [], `${name}: the window`);
      for (const menu of ['File', 'View']) {
        await page.getByRole('button', { name: menu, exact: true }).click();
        await page.getByRole('menu').waitFor();
        await settled(page);
        assert.deepEqual(await targetProblems(page, '[role="menu"]'), [], `${name}: the ${menu} menu`);
        await page.keyboard.press('Escape');
        await page.getByRole('menu').waitFor({ state: 'detached' });
      }
      await page.getByRole('button', { name: 'Settings' }).click();
      await page.getByRole('dialog', { name: 'Settings' }).waitFor();
      await settled(page);
      assert.deepEqual(await targetProblems(page, '[role="dialog"]'), [], `${name}: Settings`);
      await page.keyboard.press('Escape');
      await shot(page, `ipad-targets-${name}`);
    }
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Messages (ticket 62): a message shows at the top centre under the header and the pane headers, over no command (1366 x 1024, 1180 x 820 and 820 x 1180)', async () => {
    const { context, page, problems } = await openApp({ viewport: SIZES.pro, ...TOUCH });
    await page.keyboard.press('ControlOrMeta+n');
    await waitForStatus(page, '0 pieces');
    // Open file with a file that is not a project: an error message that stays.
    const chooser = page.waitForEvent('filechooser');
    await page.getByRole('button', { name: 'File' }).click();
    await page.getByRole('menuitem', { name: /Open file/ }).click();
    await (await chooser).setFiles({ name: 'not-a-project.toile', mimeType: 'application/octet-stream', buffer: Buffer.from('hello') });
    const toast = page.locator('.tl-toast').first();
    await toast.waitFor();
    for (const [name, size] of [['pro', SIZES.pro], ['landscape', SIZES.landscape], ['portrait', SIZES.portrait]]) {
      await page.setViewportSize(size);
      await page.waitForTimeout(300);
      const { message, controls } = await page.evaluate(() => {
        const box = (el) => { const r = el.getBoundingClientRect(); return { left: r.left, top: r.top, right: r.right, bottom: r.bottom }; };
        return {
          message: box(document.querySelector('.tl-toast')),
          controls: [...document.querySelectorAll('header.top button, .tl-pane-header button, [role="tab"]')]
            .filter((el) => el.getBoundingClientRect().width > 0)
            .map((el) => ({ name: el.getAttribute('aria-label') || el.textContent.trim(), ...box(el) })),
        };
      });
      assert.ok(Math.abs((message.left + message.right) / 2 - size.width / 2) <= 1, `${name}: at the centre`);
      const covered = controls.filter((c) => c.left < message.right && message.left < c.right && c.top < message.bottom && message.top < c.bottom);
      assert.deepEqual(covered.map((c) => c.name), [], `${name}: the message covers no command`);
      assert.ok(message.top < size.height / 3, `${name}: at the top (${message.top})`);
      await shot(page, `ipad-message-${name}`);
    }
    // The file's own warning and error are in the console (they are the point of the message).
    assert.deepEqual(problems.filter((p) => !p.startsWith('console')), []);
    await context.close();
  });
}
