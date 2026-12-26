// Browser checks of the Vietnamese interface (ticket 39). The other checks run in English (the
// context locale is pinned to en-US in browser-test.mjs). These switch to Vietnamese and walk the
// main screens: the 2D pane (with the draft overlay of ticket 43), the 3D pane, the inspector, the
// menus, the dialogs, an error and an undo label. On each screen no English text of the catalog shows (app/src/i18n/en.ts, the texts
// that differ from Vietnamese), and axe finds no problem with lang="vi". The Vietnamese text fits:
// no clipped menu item, button, tab or panel header on the iPad sizes of ticket 1, in both themes
// and both densities. Screenshots of both languages (SCREENSHOTS=<folder>).
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { chooseSetting, closeSettings, openSettings, showInspector } from './browser-test-window.mjs';

/** A catalog file (en.ts or vi.ts) as a map of key to text. */
async function readCatalog(name) {
  const text = await readFile(new URL(`../src/i18n/${name}`, import.meta.url), 'utf8');
  const catalog = new Map();
  for (const line of text.split('\n')) {
    const match = /^\s*'([^']+)': '(.*)',$/.exec(line);
    if (match) catalog.set(match[1], JSON.parse(`"${match[2].replaceAll("\\'", "'")}"`));
  }
  return catalog;
}

/**
 * The English words that must not show on a Vietnamese screen: the parts of each English text
 * between its values, with a word of 3 or more letters that its Vietnamese text does not have.
 */
export async function englishFragments() {
  const en = await readCatalog('en.ts');
  const vi = await readCatalog('vi.ts');
  assert.ok(en.size > 400 && en.size === vi.size, `the catalogs: ${en.size} and ${vi.size} keys`);
  const fragments = new Set();
  for (const [key, text] of en) {
    const own = vi.get(key);
    if (own === text) continue;
    for (const part of text.split(/\{[^{}]*\}/)) {
      const words = part.match(/[A-Za-z]{3,}/g) ?? [];
      if (words.some((word) => !own.includes(word)) && part.trim().length >= 3) fragments.add(part.trim());
    }
  }
  return [...fragments];
}

/** The text that a person sees or hears on the page now: the visible text and the accessible names. */
async function screenText(page) {
  return page.evaluate(() => {
    const parts = [document.body.innerText];
    for (const element of document.querySelectorAll('[aria-label], [title], [placeholder], [aria-valuetext]')) {
      for (const name of ['aria-label', 'title', 'placeholder', 'aria-valuetext']) {
        const value = element.getAttribute(name);
        if (value) parts.push(value);
      }
    }
    return parts.join('\n');
  });
}

/** Fails if an English fragment of the catalog is on the screen (as whole words). */
export async function assertNoEnglish(page, fragments, label) {
  const text = await screenText(page);
  const found = fragments.filter((fragment) => {
    const escaped = fragment.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
    return new RegExp(`(^|[^\\p{L}])${escaped}([^\\p{L}]|$)`, 'u').test(text);
  });
  assert.deepEqual(found, [], `English text on the Vietnamese screen (${label})`);
}

/**
 * The menu items, buttons, tabs and panel headers whose text does not fit (clipped or cut with an
 * ellipsis). Also used by the checks of the home screen and the design editor (browser-test-home.mjs).
 */
export async function clipped(page) {
  return page.evaluate(() => {
    const selectors = [
      '.tl-btn',
      '[role="menuitem"]',
      '[role="menuitemcheckbox"]',
      '[role="tab"]',
      '[role="radio"]',
      '.tl-section__title',
      '.pane-title',
      '.tl-statusbar__item',
      '.tl-prop__label',
      '.tl-rail__label',
      '.tl-btn__caption',
      'h2',
      'h3',
    ];
    const list = [];
    for (const element of document.querySelectorAll(selectors.join(','))) {
      const rect = element.getBoundingClientRect();
      if (rect.width === 0 || rect.height === 0) continue;
      // A heading for screen readers only (a 1 px box) shows no text to clip.
      if (element.closest('.tl-sr-only')) continue;
      if (element.scrollWidth > element.clientWidth + 1 || element.scrollHeight > element.clientHeight + 2) {
        list.push(`${element.tagName.toLowerCase()} "${element.textContent?.trim().slice(0, 40)}" ${element.scrollWidth}>${element.clientWidth}`);
      }
      for (const child of [element, ...element.querySelectorAll('*')]) {
        const style = getComputedStyle(child);
        if (style.textOverflow === 'ellipsis' && child.scrollWidth > child.clientWidth + 1) {
          list.push(`"${child.textContent?.trim().slice(0, 40)}" is cut with an ellipsis`);
        }
      }
    }
    // Ticket 62: a label on two lines breaks between words (a Vietnamese word is a syllable), never inside one.
    for (const element of document.querySelectorAll('.tl-prop__label, .tl-rail__label')) {
      if (element.getBoundingClientRect().width === 0) continue;
      const text = element.firstChild;
      if (!text || text.nodeType !== Node.TEXT_NODE) continue;
      let start = 0;
      for (const word of text.textContent.split(' ')) {
        const range = document.createRange();
        range.setStart(text, start);
        range.setEnd(text, start + word.length);
        const lines = new Set([...range.getClientRects()].filter((r) => r.width > 0).map((r) => Math.round(r.top)));
        if (lines.size > 1) list.push(`"${word}" of "${text.textContent}" is broken over two lines`);
        start += word.length + 1;
      }
    }
    return list;
  });
}

export async function i18nChecks({ check, openApp, waitForStatus, url, axe, shot, canvasInfo, pageXY, afterFrames }) {
  /** Zooms out five steps and takes the Draw piece tool; the canvas as it then is. */
  async function zoomOutToDraw(page) {
    // The File menu that closes fades out over the canvas: a click then goes to it (as in drawPiece).
    await page.waitForFunction(() => !document.querySelector('[role="menu"]') && getComputedStyle(document.body).pointerEvents !== 'none');
    for (let i = 0; i < 5; i++) await page.keyboard.press('-');
    await page.keyboard.press('p');
    await afterFrames(page);
    return canvasInfo(page);
  }

  const fragments = await englishFragments();

  /**
   * Opens the app in a context with this browser language (no project). It starts in that language:
   * the app starts in Vietnamese (v2, ticket 03) and the harness gives an English context English
   * as the saved choice.
   */
  const open = (locale, options = {}) =>
    openApp({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, ...options, locale }, url, locale.startsWith('vi') ? 'Không có dự án' : 'No project');

  await check('Vietnamese (ticket 39): the first start is in Vietnamese, also in an English browser (v2, ticket 03); Fraunces and IBM Plex load their Vietnamese files; the switch changes the language at once and it stays after a reload', async () => {
    const { context, page, problems } = await open('vi-VN');
    assert.equal(await page.evaluate(() => document.documentElement.lang), 'vi');
    // The empty state's title is in Fraunces and the window in IBM Plex: their Vietnamese files load.
    const faces = await page.evaluate(async () => {
      await document.fonts.ready;
      return [...document.fonts]
        .filter((face) => face.status === 'loaded')
        .map((face) => ({ family: face.family.replaceAll('"', ''), range: face.unicodeRange }));
    });
    for (const family of ['Fraunces', 'IBM Plex Sans']) {
      assert.ok(
        faces.some((face) => face.family === family && /1EA0-1EF9/i.test(face.range)),
        `the Vietnamese file of ${family} is loaded: ${JSON.stringify(faces)}`,
      );
    }
    assert.equal(await page.evaluate(() => document.querySelector('link[rel="manifest"]').getAttribute('href')), '/manifest.vi.webmanifest');
    const manifest = await page.evaluate(async () => (await fetch('/manifest.vi.webmanifest')).json());
    assert.equal(manifest.lang, 'vi');
    await chooseSetting(page, 'English');
    await waitForStatus(page, 'No project');
    assert.equal(await page.evaluate(() => document.documentElement.lang), 'en');
    await page.reload();
    await waitForStatus(page, 'No project');
    assert.equal(await page.evaluate(() => document.documentElement.lang), 'en');
    await context.close();
    // An English browser on a new device also starts in Vietnamese (the first language of v2).
    const first = await openApp({ viewport: { width: 1280, height: 800 }, locale: 'en-US', firstStart: true }, url, 'Không có dự án');
    assert.equal(await first.page.evaluate(() => document.documentElement.lang), 'vi');
    assert.deepEqual(first.problems, []);
    await first.context.close();
    // With English chosen, the switch gives Vietnamese, and a reload keeps it.
    const english = await open('en-US');
    assert.equal(await english.page.evaluate(() => document.documentElement.lang), 'en');
    await chooseSetting(english.page, 'Tiếng Việt');
    await waitForStatus(english.page, 'Không có dự án');
    await english.page.reload();
    await waitForStatus(english.page, 'Không có dự án');
    assert.equal(await english.page.evaluate(() => document.documentElement.lang), 'vi');
    assert.deepEqual([...problems, ...english.problems], []);
    await english.context.close();
  });

  await check('Vietnamese (ticket 39): the 2D and 3D panes, the inspector, the menus, the dialogs, an error and an undo label show no English text; axe with lang="vi"', async () => {
    // English first, for the screenshots of both languages.
    const en = await open('en-US');
    await shot(en.page, 'i18n-en-start');
    await en.context.close();

    const { context, page, problems } = await open('vi-VN');
    await assertNoEnglish(page, fragments, 'no project');
    await axe(page, 'Vietnamese, no project');
    await shot(page, 'i18n-vi-start');
    // File > New project (Tệp > Tạo dự án mới).
    await page.getByRole('button', { name: 'Tệp' }).click();
    const fileMenu = page.getByRole('menu');
    await assertNoEnglish(page, fragments, 'File menu');
    await axe(page, 'Vietnamese, File menu');
    await fileMenu.getByRole('menuitem', { name: /Tạo dự án mới/ }).click();
    await waitForStatus(page, '0 chi tiết');
    await page.waitForFunction(() => document.querySelector('canvas')?.dataset.zoom, null, { timeout: 10_000 });
    // Draw a piece: its default name is Vietnamese ("Chi tiết 1").
    const info = await zoomOutToDraw(page);
    const points = [[0, 0], [100, 0], [100, 150], [0, 150]];
    await page.mouse.click(...pageXY(info, points[0]));
    await assertNoEnglish(page, fragments, 'Draw piece hint');
    for (const point of points.slice(1)) await page.mouse.click(...pageXY(info, point));
    // The draft overlay (ticket 43) in Vietnamese.
    const draftButtons = await page.getByTestId('draft-actions').getByRole('button').allInnerTexts();
    assert.deepEqual(draftButtons.map((text) => text.trim()), ['Bỏ điểm cuối', 'Huỷ', 'Đóng chi tiết']);
    await assertNoEnglish(page, fragments, 'the draft overlay');
    await axe(page, 'Vietnamese, the draft overlay');
    await shot(page, 'i18n-vi-draft');
    await page.mouse.click(...pageXY(info, points[0]));
    await waitForStatus(page, '1 chi tiết');
    await afterFrames(page);
    const names = await page.evaluate(() =>
      // The piece's name (the row also has its fabric's name after the chip, ticket 62).
      [...document.querySelectorAll('[role="tree"] [role="treeitem"]')].map((row) => row.querySelector('.tl-tree__name')?.textContent?.trim()),
    );
    assert.deepEqual(names, ['Chi tiết 1']);
    // The inspector of the selected piece, its measures with a decimal comma.
    const inspector = await page.locator('.app-inspector').innerText();
    assert.match(inspector, /Chiều rộng\s+100,0 mm/);
    assert.match(inspector, /Diện tích\s+150,0 cm²/);
    await assertNoEnglish(page, fragments, '2D pane and inspector with a piece');
    await axe(page, 'Vietnamese, a piece in the inspector');
    await shot(page, 'i18n-vi-piece');
    // The undo label in the Edit menu (Sửa).
    await page.getByRole('button', { name: 'Sửa' }).click();
    await page.getByRole('menuitem', { name: 'Hoàn tác: thêm chi tiết' }).waitFor();
    await assertNoEnglish(page, fragments, 'Edit menu');
    await page.keyboard.press('Escape');
    // The View and Simulation menus (Xem, Mô phỏng).
    for (const menu of ['Xem', 'Mô phỏng']) {
      await page.getByRole('button', { name: menu, exact: true }).click();
      await page.getByRole('menu').waitFor();
      await assertNoEnglish(page, fragments, `${menu} menu`);
      await page.keyboard.press('Escape');
    }
    // An error of the engine: an empty name (in the language of the moment).
    const name = page.locator('.app-inspector').getByRole('textbox').first();
    await name.fill(' ');
    await name.press('Enter');
    await page.locator('.tl-toast__text', { hasText: 'Tên đang trống. Gõ một tên.' }).waitFor();
    await assertNoEnglish(page, fragments, 'an error');
    await shot(page, 'i18n-vi-error');
    // The 3D pane: show the placement points.
    await page.getByRole('button', { name: 'Hiện điểm đặt' }).click();
    await page.getByTestId('placement-hint').waitFor();
    await assertNoEnglish(page, fragments, '3D pane with placement points');
    await axe(page, 'Vietnamese, 3D pane');
    await shot(page, 'i18n-vi-3d');
    // The dialogs: Open project and Measure a fabric (Đo vải).
    await page.getByRole('button', { name: 'Tệp' }).click();
    await page.getByRole('menuitem', { name: /^Mở dự án Ctrl/ }).click();
    await page.getByRole('dialog').waitFor();
    await assertNoEnglish(page, fragments, 'Open project dialog');
    await axe(page, 'Vietnamese, Open project dialog');
    await shot(page, 'i18n-vi-open-dialog');
    await page.keyboard.press('Escape');
    await page.getByRole('dialog').waitFor({ state: 'hidden' });
    await page.getByRole('button', { name: 'Đo vải' }).click();
    await page.getByRole('dialog').waitFor();
    await assertNoEnglish(page, fragments, 'Measure a fabric dialog');
    await axe(page, 'Vietnamese, Measure a fabric dialog');
    await shot(page, 'i18n-vi-measure');
    await page.keyboard.press('Escape');
    // The refused rename is logged (EngineStore writes each refusal to the console).
    assert.deepEqual(
      problems.filter((problem) => !problem.startsWith('console error: Error: error.emptyName')),
      [],
    );
    await context.close();
  });

  for (const [name, viewport] of [
    ['iPad landscape', { width: 1180, height: 820 }],
    ['iPad portrait', { width: 820, height: 1180 }],
    ['iPad Pro 12.9 landscape', { width: 1366, height: 1024 }],
  ]) {
    await check(`Vietnamese (ticket 39) fits on ${name} ${viewport.width}x${viewport.height}: no clipped menu item, button, tab, header or label, no word broken over two lines; the inspector and Settings too (both themes, both densities)`, async () => {
      for (const touch of [true, false]) {
        const { context, page, problems } = await open('vi-VN', { viewport, hasTouch: touch, isMobile: false, deviceScaleFactor: 2 });
        assert.equal(await page.evaluate(() => document.documentElement.dataset.density), touch ? 'touch' : 'compact');
        await page.getByRole('button', { name: 'Tệp' }).click();
        await page.getByRole('menuitem', { name: /Tạo dự án mới/ }).click();
        await waitForStatus(page, '0 chi tiết');
        // A piece, selected: the inspector shows its sections and their buttons.
        await page.waitForFunction(() => document.querySelector('canvas')?.dataset.zoom, null, { timeout: 10_000 });
        const info = await zoomOutToDraw(page);
        for (const point of [[0, 0], [100, 0], [100, 150], [0, 0]]) await page.mouse.click(...pageXY(info, point));
        await waitForStatus(page, '1 chi tiết');
        // Ticket 62: the inspector (a sheet under 1200 px) and the Settings panel are checked too.
        await showInspector(page);
        for (const [theme, value] of [['Sáng', 'light'], ['Tối', 'dark']]) {
          const where = `${name}, ${touch ? 'touch' : 'compact'}, ${theme}`;
          // One time in Settings for each theme: pick it there, and check the panel in it.
          const settings = await openSettings(page);
          await settings.getByRole('radio', { name: theme, exact: true }).click();
          await page.waitForFunction((t) => document.documentElement.dataset.theme === t, value);
          assert.deepEqual(await clipped(page), [], `clipped in Settings (${where})`);
          await closeSettings(page);
          assert.deepEqual(await clipped(page), [], `clipped (${where})`);
          for (const menu of ['Tệp', 'Sửa', 'Xem', 'Mô phỏng']) {
            await page.getByRole('button', { name: menu, exact: true }).click();
            await page.getByRole('menu').waitFor();
            assert.deepEqual(await clipped(page), [], `clipped in the ${menu} menu (${where})`);
            await page.keyboard.press('Escape');
            await page.getByRole('menu').waitFor({ state: 'hidden' });
          }
        }
        await shot(page, `i18n-vi-${name.split(' ').slice(1).join('-')}-${touch ? 'touch' : 'compact'}`);
        assert.deepEqual(problems, []);
        await context.close();
      }
    });
  }
}
