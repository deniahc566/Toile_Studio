// Browser checks of the v2 home screen and design editor (ticket 03), run by browser-test.mjs with
// its helpers. The app opens on the home screen: the template cards and the recent projects. A card
// opens the design editor: the library at the left, the 3D view in the centre with the 3D | Pattern
// switch (both side by side in a wide window), the toolbar of the selected thing on top, the strip
// of designs at the bottom, Export at the top right. Advanced opens the MVP's editor.
// The flow in Vietnamese (the first start, touch) and in English (mouse and keyboard); the layout at
// the iPad sizes (1024 × 1366, 1366 × 1024) and 1280 × 800 in Ecru and Nocturne: the page fits the
// window, no clipped text, the 3D view has the most room, the touch targets, axe.
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { assertNoEnglish, clipped, englishFragments } from './browser-test-i18n.mjs';
import { openSettings, resize, setTheme, settled, targetProblems } from './browser-test-window.mjs';

const SIZES = {
  portrait: { width: 1024, height: 1366 },
  landscape: { width: 1366, height: 1024 },
  laptop: { width: 1280, height: 800 },
};
const CANVAS_3D = '.view[data-view="3d"] canvas';
const CANVAS_2D = '.view[data-view="pattern"] canvas';
const point = (state, key) => state.points.find((p) => p.key === key);

export async function homeChecks(h) {
  const { check, browser, url, axe, shot } = h;
  const fragments = await englishFragments();

  /**
   * Opens the app (the home screen) in a new context and waits until the engine is ready (the
   * Sample bodice card can be used). `firstStart`: as on a new device (Vietnamese).
   */
  async function openHome(options = {}) {
    const context = await browser.newContext({ deviceScaleFactor: 1, ...options });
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

  /** Opens the Sample bodice from its card (a tap with `touch`) and waits for the design editor with the avatar. */
  async function openDesign(page, touch = false, template = 'sample-bodice') {
    const card = page.locator(`[data-template="${template}"]`);
    if (touch) await card.tap();
    else await card.click();
    await page.getByTestId('studio').waitFor();
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.avatar === 'ready', CANVAS_3D, { timeout: 30_000 });
    assert.equal(new URL(page.url()).hash, '#/design');
  }

  /** The live cloth (v2 ticket 04) has `pieces` pieces: they are not placed previews any more. */
  const clothOf = (page, pieces) =>
    page.waitForFunction(
      ([sel, n]) => {
        const canvas = document.querySelector(sel);
        return ['running', 'rest'].includes(canvas?.dataset.simulation) && canvas.dataset.placed === '0' && window.__toileSimulation.info().pieces === n;
      },
      [CANVAS_3D, pieces],
      { timeout: 60_000 },
    );

  /** The text of the toolbar's heading (the selected thing). */
  const toolbarTitle = async (page) => (await page.locator('.toolbar h2').innerText()).replace(/\s+/g, ' ').trim();

  /** Export > `item` (a regular expression of its name): the downloaded file's name and bytes. */
  async function exportFrom(page, menuName, item) {
    await page.getByRole('button', { name: menuName, exact: true }).click();
    const menu = page.getByRole('menu');
    await menu.waitFor();
    // The name the page gives the link: Chromium on a machine whose file names are not UTF-8 drops
    // accented letters from the suggested name ("download"), so the test reads the attribute.
    await page.evaluate(() => {
      window.__downloadNames = [];
      document.addEventListener('click', (event) => event.target instanceof HTMLAnchorElement && event.target.download && window.__downloadNames.push(event.target.download), true);
    });
    const [download] = await Promise.all([page.waitForEvent('download', { timeout: 60_000 }), menu.getByRole('menuitem', { name: item }).first().click()]);
    return { name: (await page.evaluate(() => window.__downloadNames.at(-1))) ?? download.suggestedFilename(), bytes: await readFile(await download.path()) };
  }

  /** Fails if the page is wider or higher than the window (the screen scrolls), or a screen ends under it. */
  async function assertFits(page, label) {
    const layout = await page.evaluate(() => {
      const screen = document.querySelector('[data-testid="studio"], [data-testid="home"]');
      const box = screen.getBoundingClientRect();
      return { width: innerWidth, height: innerHeight, scrollWidth: document.documentElement.scrollWidth, right: box.right, bottom: box.bottom, studio: screen.dataset.testid === 'studio' };
    });
    assert.ok(layout.scrollWidth <= layout.width, `${label}: the page is wider than the window: ${JSON.stringify(layout)}`);
    assert.ok(layout.right <= layout.width + 0.5, `${label}: ${JSON.stringify(layout)}`);
    // The editor fills the window and does not scroll; the home screen can scroll down.
    if (layout.studio) assert.ok(Math.abs(layout.bottom - layout.height) <= 0.5, `${label}: the editor is the window's height: ${JSON.stringify(layout)}`);
  }

  /** Text cut with an ellipsis in `scope` (the selects, the strip, the names): none. */
  const cut = (page, scope) =>
    page.evaluate((scope) => {
      const list = [];
      for (const element of document.querySelectorAll(`${scope} *`)) {
        if (element.getBoundingClientRect().width === 0 || element.closest('.tl-sr-only')) continue;
        if (getComputedStyle(element).textOverflow === 'ellipsis' && element.scrollWidth > element.clientWidth + 1) {
          list.push(`"${element.textContent?.trim().slice(0, 40)}" is cut with an ellipsis`);
        }
      }
      return list;
    }, scope);

  await check('Home and design editor (ticket 03), Vietnamese, touch: the first start is the home screen in Vietnamese (also in an English browser); the T-shirt card (ticket 01) opens the design editor with its pieces on the avatar and its size and options in the toolbar; the cloth drapes them by itself; Export gives the project file and the 3D model; Home shows the project in Recent projects; no English text; axe', async () => {
    const { context, page, problems } = await openHome({ viewport: SIZES.landscape, hasTouch: true, locale: 'en-US', firstStart: true });
    assert.equal(await page.evaluate(() => document.documentElement.lang), 'vi');
    await page.getByRole('heading', { name: 'Bắt đầu một thiết kế' }).waitFor();
    await page.getByRole('heading', { name: 'Dự án gần đây' }).waitFor();
    // The T-shirt is a garment template (ticket 01): its card can be used.
    assert.equal(await page.locator('[data-template="tshirt"]').isDisabled(), false);
    await assertNoEnglish(page, fragments, 'the home screen');
    await axe(page, 'the home screen, Vietnamese');
    await shot(page, 'home-vi');

    await openDesign(page, true, 'tshirt');
    await page.getByRole('heading', { name: 'Áo thun', level: 1 }).waitFor();
    assert.equal(await toolbarTitle(page), 'Tuỳ chọn: Thiết kế');
    // The design's size and options (ticket 01), then the fabric of its pieces (the template's).
    assert.equal(await page.getByRole('radio', { name: 'M', exact: true }).getAttribute('aria-checked'), 'true');
    assert.equal(await page.getByRole('radio', { name: 'Vừa', exact: true }).getAttribute('aria-checked'), 'true');
    await page.getByRole('spinbutton', { name: 'Dài áo' }).waitFor();
    assert.equal(await page.getByRole('combobox', { name: 'Vải' }).innerText(), 'Jersey cotton');
    // The cloth drapes on the avatar by itself (v2 ticket 04): all six pieces leave the placed
    // preview (data-placed counts only the pieces that the cloth does not have).
    await page.waitForFunction((sel) => ['running', 'rest'].includes(document.querySelector(sel)?.dataset.simulation), CANVAS_3D, { timeout: 60_000 });
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.placed === '0', CANVAS_3D, { timeout: 20_000 });
    await assertNoEnglish(page, fragments, 'the design editor');
    await axe(page, 'the design editor, Vietnamese');
    await shot(page, 'design-vi');

    // No Simulate button (v2 ticket 04).
    assert.equal(await page.getByRole('button', { name: 'Chạy mô phỏng' }).count(), 0);
    await page.waitForTimeout(1500);
    await shot(page, 'design-vi-simulated');

    // Export: the project file, then the 3D model.
    await page.getByRole('button', { name: 'Xuất', exact: true }).tap();
    await page.getByRole('menu').waitFor();
    await assertNoEnglish(page, fragments, 'the Export menu');
    await axe(page, 'the Export menu, Vietnamese');
    await page.keyboard.press('Escape');
    await page.getByRole('menu').waitFor({ state: 'detached' });
    const project = await exportFrom(page, 'Xuất', /^Xuất tệp dự án/);
    assert.match(project.name, /\.toile$/);
    const json = JSON.parse(project.bytes.toString('utf8'));
    assert.equal(json.format, 'toile');
    assert.equal(json.project.pieces.length, 6);
    assert.equal(json.project.designs[0].recipe.template, 't-shirt');
    const model = await exportFrom(page, 'Xuất', /^Xuất mô hình 3D/);
    assert.match(model.name, /\.glb$/);
    assert.equal(model.bytes.subarray(0, 4).toString('ascii'), 'glTF');

    // Home: the project is in Recent projects; it opens in the design editor again.
    await page.getByRole('button', { name: 'Trang chủ' }).tap();
    await page.getByTestId('home').waitFor();
    assert.equal(new URL(page.url()).hash, '');
    const recent = page.getByTestId('recent-project');
    await recent.first().waitFor();
    assert.match(await recent.first().innerText(), /Áo thun/);
    await assertNoEnglish(page, fragments, 'the home screen with a recent project');
    await axe(page, 'the home screen with a recent project, Vietnamese');
    await shot(page, 'home-vi-recent');
    await recent.first().tap();
    await page.getByTestId('studio').waitFor();
    await page.getByRole('heading', { name: 'Áo thun', level: 1 }).waitFor();
    // The browser's Back goes to the home screen again.
    await page.goBack();
    await page.getByTestId('home').waitFor();
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Home and design editor (ticket 03), English, mouse and keyboard: a card opens with Enter; the library tabs open and close their panels (Details says what comes; Fabrics, Prints and Uploads have the panels of ticket 11); Avatar sets the measurements; the toolbar shows the options of the selection and sets the fabric (undo); 3D | Pattern | Both; Advanced opens the same project in the advanced editor, and Home goes back; axe', async () => {
    const { context, page, problems } = await openHome({ viewport: SIZES.laptop });
    assert.equal(await page.evaluate(() => document.documentElement.lang), 'en');
    await page.getByRole('heading', { name: 'Start a design' }).waitFor();
    await page.getByText('No projects are on this device. Select a template to start.').waitFor();
    await axe(page, 'the home screen, English');
    await shot(page, 'home-en');
    // The keyboard: Enter on the card (it has the focus) opens it.
    await page.locator('[data-template="sample-bodice"]').focus();
    await page.keyboard.press('Enter');
    await page.getByTestId('studio').waitFor();
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.avatar === 'ready', CANVAS_3D, { timeout: 30_000 });
    await page.getByRole('heading', { name: 'Sample bodice', level: 1 }).waitFor();

    // The library: Templates is open in a wide window; each tab opens its panel; a tap on the open tab closes it.
    const rail = page.getByRole('toolbar', { name: 'Library' });
    const panelTitle = () => page.locator('.library .panel h2').innerText();
    assert.equal(await panelTitle(), 'Templates');
    for (const [tab, text] of [
      ['Details', /Open a design made from a template/],
      // v2 ticket 11: the colorways, the print and logos of the selected piece, the uploads.
      ['Fabrics', /Colorways/],
      ['Prints', /Select a piece in the 3D view or the pattern/],
      ['Uploads', /No uploads/],
    ]) {
      await rail.getByRole('radio', { name: tab }).click();
      assert.equal(await panelTitle(), tab);
      assert.match(await page.locator('.library .panel').innerText(), text);
    }
    await axe(page, 'the Uploads panel');
    await rail.getByRole('radio', { name: 'Uploads' }).click();
    await page.locator('.library .panel').waitFor({ state: 'detached' });
    // Avatar: the height changes the avatar; Reset measurements sets it back.
    await rail.getByRole('radio', { name: 'Avatar' }).click();
    const avatarKey = () => page.locator(CANVAS_3D).getAttribute('data-mannequin');
    const before = await avatarKey();
    const height = page.getByRole('spinbutton', { name: 'Avatar height' });
    await height.fill('180');
    await height.press('Enter');
    await page.waitForFunction(([sel, key]) => document.querySelector(sel)?.dataset.mannequin !== key, [CANVAS_3D, before], { timeout: 20_000 });
    await axe(page, 'the Avatar panel');
    await shot(page, 'design-en-avatar');
    await page.getByRole('button', { name: 'Reset measurements' }).click();
    await page.waitForFunction(([sel, key]) => document.querySelector(sel)?.dataset.mannequin === key, [CANVAS_3D, before], { timeout: 20_000 });
    await page.getByRole('button', { name: 'Close the library' }).click();
    await page.locator('.library .panel').waitFor({ state: 'detached' });

    // The toolbar: the design's fabric; another one from the library, then Undo.
    assert.equal(await toolbarTitle(page), 'Options: Design');
    const fabric = page.getByRole('combobox', { name: 'Fabric' });
    assert.equal(await fabric.innerText(), 'Cotton poplin');
    await fabric.click();
    const options = page.getByRole('option');
    await options.first().waitFor();
    const other = (await options.allInnerTexts()).map((text) => text.trim()).find((text) => text && text !== 'Cotton poplin');
    assert.ok(other, 'another fabric in the list');
    await page.getByRole('option', { name: other, exact: true }).click();
    await page.waitForFunction((name) => document.querySelector('.toolbar [role="combobox"]')?.textContent?.trim() === name, other);
    await page.keyboard.press('ControlOrMeta+z');
    await page.waitForFunction(() => document.querySelector('.toolbar [role="combobox"]')?.textContent?.trim() === 'Cotton poplin');

    // The views: Both shows the 3D view and the pattern side by side; Pattern shows the pattern only.
    const views = page.getByRole('group', { name: 'Show' });
    await views.getByRole('radio', { name: 'Both' }).click();
    const [view3d, view2d] = [await page.locator(CANVAS_3D).boundingBox(), await page.locator(CANVAS_2D).boundingBox()];
    assert.ok(view3d.width > 300 && view2d.width > 300 && view3d.x + view3d.width <= view2d.x + 1, `side by side: ${JSON.stringify([view3d, view2d])}`);
    await axe(page, 'both views');
    await shot(page, 'design-en-both');
    await views.getByRole('radio', { name: 'Pattern' }).click();
    assert.equal(await page.locator(CANVAS_3D).isVisible(), false);
    // A piece selected in the pattern: the toolbar shows its options; Esc clears the selection.
    await page.getByRole('button', { name: 'Fit' }).click();
    const box = await page.locator(CANVAS_2D).boundingBox();
    await page.mouse.click(box.x + box.width * 0.26, box.y + box.height * 0.5);
    await page.waitForFunction(() => !document.querySelector('.toolbar h2')?.textContent?.includes('Design'), null, { timeout: 5_000 });
    assert.match(await toolbarTitle(page), /^Options: \S/);
    await page.getByRole('button', { name: 'Clear the selection' }).waitFor();
    await axe(page, 'a piece selected');
    await shot(page, 'design-en-piece');
    await page.keyboard.press('Escape');
    await page.waitForFunction(() => document.querySelector('.toolbar h2')?.textContent?.includes('Design'));
    await views.getByRole('radio', { name: '3D' }).click();

    // Export lists the formats that exist now.
    await page.getByRole('button', { name: 'Export', exact: true }).click();
    const items = (await page.getByRole('menu').getByRole('menuitem').allInnerTexts()).map((text) => text.split('\n')[0].trim());
    assert.deepEqual(items, ['Export mockup images', 'Export 360° video', 'Export pattern (PDF)', 'Export pattern (DXF)', 'Export project file (.toile)', 'Export 3D model (.glb)', 'Export 3D model with avatar (.glb)']);
    await axe(page, 'the Export menu');
    await shot(page, 'design-en-export');
    await page.keyboard.press('Escape');

    // Advanced: the same project in the advanced editor (the MVP's editor); its Home goes back.
    await page.getByRole('button', { name: 'Advanced' }).click();
    await page.getByRole('menuitem', { name: 'Edit pattern' }).click(); // v2 ticket 15
    await page.waitForFunction(() => [...document.querySelectorAll('footer .tl-statusbar > *')].some((item) => item.textContent?.trim() === '2 pieces'));
    assert.equal(new URL(page.url()).hash, '#/advanced');
    await page.getByRole('button', { name: 'Home', exact: true }).click();
    await page.getByTestId('home').waitFor();
    await page.getByTestId('recent-project').first().waitFor();
    // The Blank pattern card starts an empty project in the advanced editor.
    await page.locator('[data-template="blank"]').click();
    await page.waitForFunction(() => [...document.querySelectorAll('footer .tl-statusbar > *')].some((item) => item.textContent?.trim() === '0 pieces'));
    assert.deepEqual(problems, []);
    await context.close();
  });

  /** The toolbar of the design editor: every option inside the bar and the window, not scrolled out of view, in at most two rows. */
  async function toolbarLayout(page, label) {
    const layout = await page.evaluate(() => {
      const bar = document.querySelector('.toolbar').getBoundingClientRect();
      const options = [...document.querySelectorAll('.toolbar .option')].map((option) => {
        // With what its controls draw outside its box (a field wider than its place covered the switch).
        const boxes = [option, ...option.querySelectorAll('*')].filter((el) => el.checkVisibility() && !el.closest('.tl-sr-only')).map((el) => el.getBoundingClientRect()).filter((r) => r.width > 1 && r.height > 1);
        const of = (side, pick) => pick(...boxes.map((r) => r[side]));
        return { id: option.dataset.option, left: of('left', Math.min), right: of('right', Math.max), top: of('top', Math.min), bottom: of('bottom', Math.max) };
      });
      const end = document.querySelector('.toolbar .end')?.getBoundingClientRect();
      const scroller = document.querySelector('.toolbar .options');
      return { bar: { left: bar.left, right: bar.right, top: bar.top, bottom: bar.bottom }, options, end: end && { left: end.left, right: end.right, top: end.top, bottom: end.bottom }, scrolls: scroller.scrollWidth > scroller.clientWidth + 1, detail: `${scroller.scrollWidth} > ${scroller.clientWidth}: ${[...scroller.children].map((c) => `${c.tagName}.${c.className.toString().slice(0, 20)} ${Math.round(c.getBoundingClientRect().left)}-${Math.round(c.getBoundingClientRect().right)}`).join(', ')}`, width: innerWidth };
    });
    assert.ok(layout.options.length >= 4, `${label}: ${layout.options.length} options`);
    for (const option of layout.options) {
      assert.ok(option.left >= layout.bar.left - 0.5 && option.right <= layout.bar.right + 0.5 && option.right <= layout.width, `${label}: "${option.id}" is outside the toolbar: ${JSON.stringify(option)}`);
      assert.ok(option.top >= layout.bar.top - 0.5 && option.bottom <= layout.bar.bottom + 0.5, `${label}: "${option.id}" is outside the toolbar's height: ${JSON.stringify(option)}`);
    }
    assert.ok(layout.end && layout.end.right <= layout.width, `${label}: the 3D | Pattern switch is in the window`);
    const boxes = [...layout.options, { id: 'the 3D | Pattern switch', ...layout.end }];
    for (const [i, a] of boxes.entries()) {
      for (const b of boxes.slice(i + 1)) {
        const over = Math.min(a.right, b.right) - Math.max(a.left, b.left) > 0.5 && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 0.5;
        assert.ok(!over, `${label}: "${a.id}" and "${b.id}" are on top of each other: ${JSON.stringify([a, b])}`);
      }
    }
    const rows = new Set(layout.options.map((o) => Math.round(o.top / 8))).size;
    assert.ok(rows <= 2, `${label}: ${rows} rows of options: ${layout.options.map((o) => `${o.id} ${Math.round(o.left)}-${Math.round(o.right)} y${Math.round(o.top)}`).join(", ")}`);
    // All that the bar holds, with its title and the More button (they are not options).
    const lines = await page.evaluate(() => {
      const middles = [...document.querySelector('.toolbar .options').children].map((el) => el.getBoundingClientRect()).map((r) => (r.top + r.bottom) / 2);
      return new Set(middles.map((y) => Math.round(y / 16))).size;
    });
    assert.ok(lines <= 2, `${label}: the toolbar has ${lines} rows`);
    return { rows, height: layout.bar.bottom - layout.bar.top, count: layout.options.length };
  }

  // v2 ticket 08: direct manipulation on the 3D garment.

  /** The T-shirt in the design editor, draped. */
  async function openShirt(options) {
    const opened = await openHome(options);
    await openDesign(opened.page, options.hasTouch, 'tshirt');
    await clothOf(opened.page, 6);
    await clothSettles(opened.page);
    return opened;
  }

  /** The cloth has all but come to rest: in 6 frames its handles move less than 2 px. */
  async function clothSettles(page) {
    await page.evaluate(() => delete window.__settle);
    await page.waitForFunction(
      (sel) => {
        if (document.querySelector(sel)?.dataset.simulation === 'rest') return true;
        const frames = window.__toileSimulation.info().frames;
        const at = [...document.querySelectorAll('[data-handle]')].flatMap((h) => [h.getBoundingClientRect().x, h.getBoundingClientRect().y]);
        const last = window.__settle;
        if (last && frames >= last.frames && frames - last.frames < 6) return false;
        window.__settle = { frames, at };
        return !!last && frames > 30 && at.length > 0 && at.length === last.at.length && at.every((v, i) => Math.abs(v - last.at[i]) < 2);
      },
      CANVAS_3D,
      { timeout: 120_000, polling: 250 },
    );
  }

  const handleOf = (page, option) => page.locator(`[data-handle="${option}"]`);
  const centreOf = async (locator) => {
    const box = await locator.boundingBox();
    return [box.x + box.width / 2, box.y + box.height / 2];
  };
  const valueOf = async (page, option) => Number(await handleOf(page, option).getAttribute('aria-valuenow'));
  const shownHandles = (page) => page.locator('.handle:not(.idle)').evaluateAll((list) => list.map((h) => h.dataset.handle).sort());

  /** Where a tap finds each part, from where the (also hidden) handles are on the garment. */
  async function partPoints(page) {
    const canvas = await page.locator(CANVAS_3D).boundingBox();
    const [neck, hem, sleeve] = [await centreOf(handleOf(page, 'neckDepth')), await centreOf(handleOf(page, 'length')), await centreOf(handleOf(page, 'sleeveLength'))];
    return {
      body: [neck[0], (neck[1] + hem[1]) / 2],
      sleeve: [sleeve[0] + 0.25 * (neck[0] - sleeve[0]), sleeve[1] + 0.25 * (neck[1] - sleeve[1])],
      // The band lies above the edge of the neck that the handle is on.
      neckline: [neck[0], neck[1] - 5],
      empty: [canvas.x + 30, canvas.y + 30],
    };
  }

  /** A drag with the pointer of `kind`: a finger through the touch events, the pen as a pen. */
  async function dragAs(page, kind, from, to, steps = 6) {
    const at = (k) => [from[0] + ((to[0] - from[0]) * k) / steps, from[1] + ((to[1] - from[1]) * k) / steps];
    const cdp = await page.context().newCDPSession(page);
    if (kind === 'touch') {
      const send = (type, p) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: p ? [{ x: p[0], y: p[1], id: 0 }] : [] });
      await send('touchStart', from);
      for (let k = 1; k <= steps; k++) await send('touchMove', at(k));
      await send('touchEnd');
    } else {
      const send = (type, [x, y], buttons) => cdp.send('Input.dispatchMouseEvent', { type, x, y, button: 'left', buttons, clickCount: 1, pointerType: kind });
      await send('mousePressed', from, 1);
      for (let k = 1; k <= steps; k++) await send('mouseMoved', at(k), 1);
      await send('mouseReleased', to, 0);
    }
    await cdp.detach();
  }

  await check('Selection on the garment (v2 ticket 08): a tap (mouse, finger, pen) selects the part under it with its options in the toolbar, a second tap the piece; Esc or a tap on empty space clears it; a tap leaves a cloth at rest as it is; a drag pulls the cloth and selects nothing; axe', async () => {
    const { context, page, problems } = await openShirt({ viewport: SIZES.landscape, hasTouch: true });
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.simulation === 'rest', CANVAS_3D, { timeout: 240_000 });
    const atRest = await page.evaluate(() => window.__toileSimulation.info().frames);
    const points = await partPoints(page);
    const title = async (expected) => {
      await page.waitForFunction((t) => document.querySelector('.toolbar h2')?.innerText.replace(/\s+/g, ' ').trim().endsWith(t), expected, { timeout: 10_000 }).catch(async () => assert.fail(`the toolbar says "${await toolbarTitle(page)}", not "${expected}"`));
    };
    const options = () => page.evaluate(() => [...document.querySelectorAll('.toolbar .option')].map((o) => o.dataset.option));
    await title('Design');

    await page.mouse.click(...points.body);
    await title('Body');
    assert.deepEqual(await options(), ['option:fit', 'option:length', 'fabric']);
    assert.deepEqual(await shownHandles(page), ['length', 'neckDepth']);
    assert.equal(await page.locator(CANVAS_3D).getAttribute('data-simulation'), 'rest', 'a tap leaves the cloth at rest');
    assert.equal(await page.evaluate(() => window.__toileSimulation.info().frames), atRest, 'and runs no step');
    await axe(page, 'a part selected');
    await shot(page, 'select-body');
    await page.keyboard.press('Escape');
    await title('Design');
    assert.deepEqual(await shownHandles(page), []);

    await page.touchscreen.tap(...points.sleeve);
    await title('Sleeves');
    assert.deepEqual(await options(), ['style', 'detail:armhole:sleeveLength', 'fabric']);
    assert.deepEqual(await shownHandles(page), ['sleeveLength']);
    await shot(page, 'select-sleeves');
    await page.touchscreen.tap(...points.sleeve);
    await page.waitForFunction(() => !document.querySelector('.toolbar h2')?.innerText.includes('Sleeves'));
    assert.notEqual(await toolbarTitle(page), 'Design', 'the second tap selects one sleeve');
    await page.touchscreen.tap(...points.empty);
    await title('Design');

    await dragAs(page, 'pen', points.neckline, points.neckline, 1);
    await title('Neckline');
    assert.deepEqual(await options(), ['style', 'detail:neckline:neckDepth', 'detail:neckline:bandWidth', 'fabric']);
    await page.mouse.click(...points.empty);
    await title('Design');

    // A drag from the cloth pulls it: it wakes, and nothing is selected.
    await dragAs(page, 'mouse', points.body, [points.body[0] + 120, points.body[1]]);
    await title('Design');
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.simulation !== 'rest', CANVAS_3D, { timeout: 5000 });
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Handles on the garment (v2 ticket 08): the hem, neckline and sleeve-length handles change their value in its range with the mouse, a finger, the pen and the keys, one undo step a drag, Esc gives it up; 44 px, apart and inside the view; axe', async () => {
    const { context, page, problems } = await openShirt({ viewport: SIZES.laptop, hasTouch: true });
    const points = await partPoints(page);
    const undo = () => page.keyboard.press('ControlOrMeta+z');
    const valueIs = (option, value) =>
      page.waitForFunction(([o, v]) => Number(document.querySelector(`[data-handle="${o}"]`)?.getAttribute('aria-valuenow')) === v, [option, value], { timeout: 10_000 }).catch(async () => assert.fail(`${option} is ${await valueOf(page, option)}, not ${value}`));
    /** The handles that show: 44 px, inside the 3D view, 8 px apart. */
    const layout = async () => {
      const view = await page.locator(CANVAS_3D).boundingBox();
      const boxes = [];
      for (const handle of await page.locator('.handle:not(.idle)').all()) boxes.push(await handle.boundingBox());
      for (const [i, a] of boxes.entries()) {
        assert.ok(a.width >= 44 && a.height >= 44, JSON.stringify(a));
        assert.ok(a.x >= view.x && a.y >= view.y && a.x + a.width <= view.x + view.width && a.y + a.height <= view.y + view.height, `inside the view: ${JSON.stringify([a, view])}`);
        for (const b of boxes.slice(i + 1)) assert.ok(Math.max(b.x - a.x - a.width, a.x - b.x - b.width, b.y - a.y - a.height, a.y - b.y - b.height) >= 7.5, `8 px apart: ${JSON.stringify([a, b])}`);
      }
    };
    /** Drags the handle of `option` by (0, dy) and checks the value's direction and its range; returns the value. */
    async function drag(option, kind, dy) {
      await clothSettles(page);
      const before = await valueOf(page, option);
      const from = await centreOf(handleOf(page, option));
      await dragAs(page, kind, from, [from[0], from[1] + dy]);
      const after = await valueOf(page, option);
      assert.ok(after !== before, `${option} with ${kind}: ${before} stays`);
      const range = await handleOf(page, option).evaluate((h) => [Number(h.getAttribute('aria-valuemin')), Number(h.getAttribute('aria-valuemax'))]);
      assert.ok(after >= range[0] && after <= range[1], `${option}: ${after} in ${range}`);
      console.log(`      ${option}, ${kind}, ${dy} px: ${before} → ${after} cm`);
      return [before, after];
    }

    await page.mouse.click(...points.body);
    await page.locator('.handle:not(.idle)[data-handle="length"]').waitFor();
    await layout();
    await shot(page, 'handles-body');
    let [before, after] = await drag('length', 'mouse', 40);
    assert.ok(after > before, 'down is longer');
    await undo();
    await valueIs('length', before);
    [before, after] = await drag('length', 'touch', -40);
    assert.ok(after < before);
    await undo();
    await valueIs('length', before);
    [before, after] = await drag('neckDepth', 'pen', 30);
    assert.ok(after > before, 'down is deeper');
    await undo();
    await valueIs('neckDepth', before);

    // Far past the range: the value stops at its end.
    await drag('length', 'mouse', 300);
    assert.equal(await valueOf(page, 'length'), 80);
    await undo();

    // Esc during a drag: the value from before it.
    await clothSettles(page);
    before = await valueOf(page, 'length');
    const from = await centreOf(handleOf(page, 'length'));
    await page.mouse.move(...from);
    await page.mouse.down();
    await page.mouse.move(from[0], from[1] + 40, { steps: 4 });
    assert.notEqual(await valueOf(page, 'length'), before);
    await page.keyboard.press('Escape');
    await valueIs('length', before);
    await page.mouse.up();
    assert.ok((await toolbarTitle(page)).endsWith('Body'), 'Esc ended the drag only');

    // The keys: the handle is a slider.
    const length = page.getByRole('slider', { name: 'Body length on the garment' });
    await length.focus();
    await page.keyboard.press('ArrowDown');
    await valueIs('length', before - 0.5); // one step of the option
    await page.keyboard.press('ArrowUp');
    await valueIs('length', before);
    await page.keyboard.press('End');
    await valueIs('length', 80);
    await undo();
    await valueIs('length', before);

    await page.keyboard.press('Escape');
    await page.getByRole('slider', { name: 'Sleeve length on the garment' }).focus();
    await page.waitForFunction(() => document.querySelector('.toolbar h2')?.innerText.includes('Sleeves'));
    await layout();
    await axe(page, 'the handles');
    await shot(page, 'handles-sleeves');
    await page.getByRole('slider', { name: 'Sleeve length on the garment' }).blur();
    [before, after] = await drag('sleeveLength', 'mouse', 25);
    assert.ok(after > before, 'down is longer');
    await undo();
    await valueIs('sleeveLength', before);
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Drag a detail onto the garment (v2 ticket 08): a neckline or a sleeve dragged from the library lights the places where it fits and a drop there applies it, one undo step; a drop elsewhere or Esc changes nothing; a finger scrolls the list up and down and takes a detail to the side', async () => {
    const { context, page, problems } = await openShirt({ viewport: SIZES.laptop, hasTouch: true });
    const points = await partPoints(page);
    await page.getByRole('toolbar', { name: 'Library' }).getByRole('radio', { name: 'Details' }).click();
    const panel = page.locator('.library .panel');
    await panel.waitFor();
    await settled(page);
    await clothSettles(page);
    const item = (id) => panel.locator(`[data-detail="${id}"]`);
    const applied = (id) => page.waitForFunction((d) => document.querySelector(`[data-detail="${d}"]`)?.getAttribute('aria-pressed') === 'true', id, { timeout: 10_000 });
    const pressed = async (id) => (await item(id).getAttribute('aria-pressed')) === 'true';
    const places = page.locator('[data-testid="detail-places"]');
    const moved = await partPoints(page);

    // Held over the neck: its places light up.
    await page.mouse.move(...(await centreOf(item('neckline-v'))));
    await page.mouse.down();
    await page.mouse.move(...moved.neckline, { steps: 5 });
    await places.locator('polyline[data-place="neckline"]').first().waitFor({ state: 'attached' });
    assert.equal(await places.locator('polyline[data-place="armhole"]').count(), 0);
    assert.equal(await places.getAttribute('data-near'), '');
    await shot(page, 'drag-neckline');
    await page.keyboard.press('Escape');
    await places.waitFor({ state: 'detached' });
    await page.mouse.up();
    assert.ok(await pressed('neckline-round'), 'Esc changes nothing');

    // Dropped far from the garment: nothing.
    const from = await centreOf(item('neckline-v'));
    await dragAs(page, 'mouse', from, moved.empty);
    assert.ok(await pressed('neckline-round'), 'a drop elsewhere changes nothing');
    await dragAs(page, 'mouse', from, moved.neckline);
    await applied('neckline-v');
    await page.keyboard.press('ControlOrMeta+z');
    await applied('neckline-round');

    // A finger: to the side it takes the detail.
    await clothSettles(page);
    await item('sleeve-long').scrollIntoViewIfNeeded();
    const sleeve = (await partPoints(page)).sleeve;
    const long = await centreOf(item('sleeve-long'));
    const cdp = await context.newCDPSession(page);
    const touch = (type, p) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: p ? [{ x: p[0], y: p[1], id: 0 }] : [] });
    await touch('touchStart', long);
    for (const dx of [8, 16, 30]) await touch('touchMove', [long[0] + dx, long[1]]);
    for (let k = 1; k <= 5; k++) await touch('touchMove', [long[0] + 30 + ((sleeve[0] - long[0] - 30) * k) / 5, long[1] + ((sleeve[1] - long[1]) * k) / 5]);
    await places.locator('polyline[data-place="armhole"]').first().waitFor({ state: 'attached' });
    await shot(page, 'drag-sleeve');
    await touch('touchEnd');
    await applied('sleeve-long');

    // Up and down, it scrolls the list and takes nothing.
    const scrolled = () => page.evaluate(() => [...document.querySelectorAll('.library, .library *')].reduce((sum, el) => sum + el.scrollTop, 0));
    await resize(page, { width: 1280, height: 560 });
    await settled(page);
    // The list is longer than the window: the item that the finger takes must be on screen.
    await item('sleeve-cap').scrollIntoViewIfNeeded();
    const start = await centreOf(item('sleeve-cap'));
    const before = await scrolled();
    await dragAs(page, 'touch', start, [start[0] + 4, start[1] - 150], 10);
    await page.waitForTimeout(500);
    assert.ok((await scrolled()) > before, 'the list scrolls');
    assert.equal(await places.count(), 0);
    assert.ok(await pressed('sleeve-long'));
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Details (v2 ticket 05): the Details tab lists the necklines and sleeves that fit the T-shirt; a tap applies one, Remove takes it off, each one undo step; the detail options are in the toolbar; the toolbar shows every option in two rows at 1366 × 1024, 1180 × 820 and 1280 × 800', async () => {
    const { context, page, problems } = await openHome({ viewport: SIZES.landscape });
    await openDesign(page, false, 'tshirt');
    await clothOf(page, 6);
    const rail = page.getByRole('toolbar', { name: 'Library' });
    await rail.getByRole('radio', { name: 'Details' }).click();
    const panel = page.locator('.library .panel');
    const names = async (group) => (await panel.getByRole('region', { name: group }).locator('[data-detail]').allInnerTexts()).map((x) => x.trim());
    assert.deepEqual(await names('Necklines'), ['Round neck', 'V neck', 'Boat neck', 'Square neck', 'Ruffle neck', 'Mandarin collar', 'Peter Pan collar']); // v2 ticket 18: the ruffle
    assert.deepEqual(await names('Sleeves'), ['Sleeveless', 'Cap sleeve', 'Short sleeve', 'Three-quarter sleeve', 'Long sleeve', 'Puff sleeve', 'Short, turned hem', 'Cuffed sleeve', 'Ruffle sleeve']);
    assert.deepEqual(await names('Chest pocket'), ['Chest pocket']); // v2 ticket 18
    const pressed = async (name) => (await panel.getByRole('button', { name, exact: true }).getAttribute('aria-pressed')) === 'true';
    assert.ok((await pressed('Round neck')) && (await pressed('Short sleeve')));
    // The design's main options are in the row; the options of its details are in the More menu.
    const options = () => page.evaluate(() => [...document.querySelectorAll('.toolbar .option')].map((o) => o.dataset.option));
    const inMore = async () => {
      await page.getByRole('button', { name: 'More', exact: true }).click();
      const dialog = page.getByRole('dialog', { name: 'More' });
      await dialog.waitFor();
      return dialog;
    };
    const closeMore = async () => {
      // Escape in a field that is being edited ends the edit first.
      for (let k = 0; k < 3 && (await page.getByRole('dialog', { name: 'More' }).count()) > 0; k++) {
        await page.keyboard.press('Escape');
        await page.waitForTimeout(150);
      }
      await page.getByRole('dialog', { name: 'More' }).waitFor({ state: 'detached' });
    };
    assert.deepEqual(await options(), ['size', 'option:fit', 'trims', 'option:length', 'fabric']); // v2 ticket 17: trims
    let more = await inMore();
    assert.deepEqual(await more.locator('.option').evaluateAll((list) => list.map((o) => o.dataset.option)), ['detail:neckline:neckDepth', 'detail:neckline:bandWidth', 'detail:armhole:sleeveLength']);
    await closeMore();
    await axe(page, 'the Details tab');
    await shot(page, 'details-tab');

    // The toolbar at the three sizes, with the most options (a boat neck: width, depth, facing width).
    await panel.getByRole('button', { name: 'Boat neck', exact: true }).click();
    more = await inMore();
    await more.getByRole('spinbutton', { name: 'Facing width' }).waitFor();
    assert.deepEqual(await more.locator('.option').evaluateAll((list) => list.map((o) => o.dataset.option)), ['detail:neckline:neckHalfWidth', 'detail:neckline:neckDepth', 'detail:neckline:facingWidth', 'detail:armhole:sleeveLength']);
    await shot(page, 'details-more');
    await closeMore();
    for (const size of [{ width: 1366, height: 1024 }, { width: 1180, height: 820 }, { width: 1280, height: 800 }]) {
      await resize(page, size);
      await settled(page);
      const found = await toolbarLayout(page, `${size.width} × ${size.height}`);
      const views = await page.locator('.views').boundingBox();
      console.log(`      ${size.width} × ${size.height}: ${found.count} options in ${found.rows} row(s), the toolbar is ${found.height.toFixed(0)} px high, the views ${views.width.toFixed(0)} × ${views.height.toFixed(0)} px`);
      assert.ok(views.height >= 0.4 * size.height, `the views have ${views.height} px of ${size.height}`);
      await shot(page, `details-toolbar-${size.width}`);
    }
    await resize(page, SIZES.landscape);
    // A narrow window closes the library; open the Details tab again.
    if ((await panel.count()) === 0 || !(await panel.isVisible())) await rail.getByRole('radio', { name: 'Details' }).click();
    await panel.waitFor();

    // One undo step each: boat → undo → round neck again → redo.
    const front = () => page.evaluate(() => document.querySelector('[data-testid="studio"]') !== null);
    assert.ok(await front());
    await page.keyboard.press('ControlOrMeta+z');
    await page.waitForFunction(() => document.querySelector('.library .panel [data-detail="neckline-round"]')?.getAttribute('aria-pressed') === 'true', null, { timeout: 10_000 }).catch(async () =>
      assert.fail(`undo did not bring the round neck back: ${JSON.stringify(await page.evaluate(() => [...document.querySelectorAll('.library .panel [data-detail]')].map((b) => `${b.dataset.detail}:${b.getAttribute('aria-pressed')}`)))}; the panel: ${await page.locator('.library .panel h2').innerText()}`),
    );
    more = await inMore();
    assert.equal(await more.getByRole('spinbutton', { name: 'Facing width' }).count(), 0);
    await closeMore();
    await page.keyboard.press('ControlOrMeta+Shift+z');
    await page.waitForFunction(() => document.querySelector('.library .panel [data-detail="neckline-boat"]')?.getAttribute('aria-pressed') === 'true');
    // An option of the detail, one step: the neck depth of the boat neck.
    more = await inMore();
    const depth = more.getByRole('spinbutton', { name: 'Neck depth' });
    const before = await depth.getAttribute('aria-valuenow');
    await depth.fill('5');
    await depth.press('Enter');
    await page.waitForFunction(() => [...document.querySelectorAll('[role="dialog"] input')].some((i) => i.getAttribute('aria-label') === 'Neck depth' && Number(i.getAttribute('aria-valuenow')) === 5), null, { timeout: 5000 });
    await closeMore();
    await page.keyboard.press('ControlOrMeta+z');
    more = await inMore();
    assert.equal(await more.getByRole('spinbutton', { name: 'Neck depth' }).getAttribute('aria-valuenow'), before);
    await closeMore();
    assert.ok(await pressed('Boat neck'), 'one undo step: only the depth went back');
    // Sleeves: the pair of sleeves goes and comes back; Remove takes the detail off.
    await panel.getByRole('button', { name: 'Sleeveless', exact: true }).click();
    await clothOf(page, 4);
    await panel.getByRole('button', { name: 'Puff sleeve', exact: true }).click();
    await clothOf(page, 6);
    more = await inMore();
    assert.ok(await more.getByRole('spinbutton', { name: 'Puff' }).isVisible());
    await closeMore();
    await panel.getByRole('button', { name: 'Remove the detail from: Sleeves' }).click();
    await clothOf(page, 4);
    assert.equal(await panel.getByRole('button', { name: 'Remove the detail from: Sleeves' }).count(), 0);
    await page.keyboard.press('ControlOrMeta+z');
    assert.ok(await pressed('Puff sleeve'));
    // The seams list (the advanced editor): the eased seams are marked, none is a problem.
    await page.getByRole('button', { name: 'Advanced' }).click();
    await page.getByRole('menuitem', { name: 'Edit pattern' }).click(); // v2 ticket 15
    await page.getByTestId('seam-row').first().waitFor();
    assert.equal(await page.getByTestId('seam-row').count(), 11);
    assert.equal(await page.locator('[data-testid="seam-row"] .tl-badge, [data-testid="seam-row"] [class*="badge"]').filter({ hasText: 'Δ' }).count(), 0, 'a planned ease is not a problem');
    assert.equal(await page.locator('[data-testid="seam-row"]').filter({ hasText: /Eased|Stretched/ }).count(), 4, "the four sleeve caps (a boat neck has facings: no ease)");
    await shot(page, 'details-seams');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Details (v2 ticket 05): a boat neck (facings) and then long sleeves on the T-shirt: the live cloth (v2 ticket 04) sews the pieces, the T-shirt rests on the avatar with the seams closed, and the GPU matches the CPU', async () => {
    const { context, page, problems } = await openHome({ viewport: SIZES.laptop });
    await openDesign(page, false, 'tshirt');
    await clothOf(page, 6);
    const panel = page.locator('.library .panel');
    await page.getByRole('toolbar', { name: 'Library' }).getByRole('radio', { name: 'Details' }).click();
    const sim = (name) => page.evaluate((n) => window.__toileSimulation[n](), name);
    const mm = (m) => `${(m * 1000).toFixed(2)} mm`;
    /** Applies the detail `name`: another garment, so the cloth starts from its placement; then it rests. */
    async function toRest(label, name) {
      const { builds } = await sim('info');
      await panel.getByRole('button', { name, exact: true }).click();
      await page.waitForFunction((n) => window.__toileSimulation.info().builds > n, builds, { timeout: 60_000 });
      const open = await sim('seams');
      assert.equal((await sim('info')).carried, null, 'another detail does not go on from the drape');
      await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.simulation === 'rest', CANVAS_3D, { timeout: 600_000 });
      const info = await sim('info');
      const rest = await sim('seams');
      const against = await sim('contact');
      console.log(`      ${label}: ${open.springs} sewn pairs; at rest after ${info.frames} frames, ${info.vertices} vertices; seam gap max ${mm(rest.maxGap)}, mean ${mm(rest.meanGap)}; nearest to the body ${mm(against.body)}, ${against.touching} vertices touch`);
      assert.ok(open.maxGap > 0.05, `the pieces start apart (${mm(open.maxGap)})`);
      assert.ok(rest.maxGap < 1e-3, `a seam is ${mm(rest.maxGap)} open`);
      assert.ok(against.touching >= 10, `${against.touching} vertices touch the body`);
      assert.ok(against.body > 0, `a vertex is ${mm(-against.body)} inside the body`);
      return info;
    }
    // A neckline: the boat neck with its two facings.
    await toRest('boat neck, short sleeves', 'Boat neck');
    await shot(page, 'details-boat-rest');
    const result = await page.evaluate(() => window.__toileSimulation.compare(40));
    console.log(`      GPU vs CPU: ${result.vertices} vertices, ${result.frames} frames: max difference ${result.maxDifference.toExponential(2)} m, max move ${(result.maxMove * 1000).toFixed(1)} mm`);
    assert.ok(result.maxMove > 0.02, `the cloth moved ${result.maxMove} m`);
    assert.ok(result.maxDifference < 1e-4, `max difference ${result.maxDifference} m`);
    // A sleeve: long sleeves; the cloth is built again, then it rests with the seams closed.
    await toRest('boat neck, long sleeves', 'Long sleeve');
    await shot(page, 'details-long-rest');
    // The round neck's rib bands (stretched on 15 %) sew too.
    await toRest('V neck with a rib band, long sleeves', 'V neck');
    await shot(page, 'details-v-rest');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Model tab (v2 ticket 02): the T-shirt design keeps its body; a size of the chart and each measurement make the avatar again (its body measures them) and draft the pieces in one undo step; the details follow the main measurements, a set detail stays with a mark and a reset; Save as my body; a reload keeps them; axe', async () => {
    const { context, page, problems } = await openHome({ viewport: SIZES.laptop });
    await openDesign(page, false, 'tshirt');
    await clothOf(page, 6);
    const avatarKey = () => page.locator(CANVAS_3D).getAttribute('data-mannequin');
    const waitForKey = (key) => page.waitForFunction(([sel, k]) => document.querySelector(sel)?.dataset.mannequin === k, [CANVAS_3D, key], { timeout: 60_000 });
    const state = () => page.evaluate(() => window.__toileAvatar.state());
    const times = () => page.evaluate(() => window.__toileAvatar.times());
    const undo = () => page.getByRole('button', { name: 'Undo', exact: true }).click();
    const redo = () => page.getByRole('button', { name: 'Redo', exact: true }).click();
    // The design's size M is the avatar's body.
    await waitForKey('162.5,88,70,94');
    await page.getByRole('toolbar', { name: 'Library' }).getByRole('radio', { name: 'Avatar' }).click();
    const panel = page.locator('.library .panel');
    const field = (name) => panel.getByRole('spinbutton', { name, exact: true });
    const setField = async (name, value) => {
      await field(name).fill(String(value));
      await field(name).press('Enter');
    };
    assert.equal(await panel.getByRole('radio', { name: 'M', exact: true }).getAttribute('aria-checked'), 'true');
    assert.equal(await panel.getByRole('radio', { name: 'Female' }).getAttribute('aria-checked'), 'true');
    await axe(page, 'the Model tab');

    // Size S: the avatar of S (made in the worker), its body measures the chart, as one undo step.
    await panel.getByRole('radio', { name: 'S', exact: true }).click();
    await waitForKey('157,83,65,89');
    // One undo step: the design's size and its body go back together.
    await undo();
    await waitForKey('162.5,88,70,94');
    assert.equal(await panel.getByRole('radio', { name: 'M', exact: true }).getAttribute('aria-checked'), 'true');
    await redo();
    await waitForKey('157,83,65,89');
    const small = await state();
    for (const [name, value] of Object.entries({ bust: 83, waist: 65, hip: 89, neck: 32, shoulder: 35, backLength: 36, armLength: 53, underBust: 70, upperArm: 25, thigh: 50, crotchHeight: 70.5 })) {
      assert.ok(Math.abs(small.measured[name] - value) < 0.25, `size S: the body's ${name} is ${small.measured[name]} cm, not ${value}`);
    }
    const timing = await times();
    console.log(`      avatar worker (size S): shape, points and measurements ${timing.shape.toFixed(0)} ms, mesh ${timing.mesh.toFixed(0)} ms`);

    // The bust: the neck and the shoulders follow it (linked), the arm length does not.
    await setField('Avatar bust', 90);
    await waitForKey('157,90,65,89');
    const larger = await state();
    assert.ok(larger.mannequin.neck > small.mannequin.neck && larger.mannequin.shoulder > small.mannequin.shoulder, 'the neck and the shoulders follow the bust');
    assert.equal(larger.mannequin.armLength, small.mannequin.armLength);
    assert.ok(Math.abs(larger.measured.bust - 90) < 0.25, `the body's bust is ${larger.measured.bust} cm`);
    assert.equal(await panel.getByRole('radio', { name: 'S', exact: true }).getAttribute('aria-checked'), 'false', 'a body of its own, not size S');
    await undo();
    await waitForKey('157,83,65,89');
    await redo();
    await waitForKey('157,90,65,89');

    // A detail: set, it stays when the bust changes again, with its mark; the reset links it again.
    await panel.getByText('More measurements').click();
    await setField('Avatar arm length', 57);
    await page.waitForFunction(() => window.__toileAvatar.state()?.mannequin.armLength === 57, null, { timeout: 60_000 });
    await panel.getByText('Set by you').waitFor();
    const longer = await state();
    assert.ok(Math.abs(longer.measured.armLength - 57) < 0.25, `the body's arm length is ${longer.measured.armLength} cm`);
    assert.ok(point(longer, 'arm-left').y < point(larger, 'arm-left').y, 'the arm point goes down with a longer arm');
    await setField('Avatar bust', 92);
    await waitForKey('157,92,65,89');
    assert.equal((await state()).mannequin.armLength, 57, 'a set detail stays');
    await axe(page, 'the Model tab with the details');
    await shot(page, 'design-en-model-tab');
    await panel.getByRole('button', { name: 'Link Arm length to the main measurements again' }).click();
    await page.waitForFunction(() => window.__toileAvatar.state()?.mannequin.armLength !== 57, null, { timeout: 60_000 });
    assert.equal(await panel.getByText('Set by you').count(), 0);

    // Save as my body: kept in the project; size L, then the saved body again.
    await panel.getByRole('textbox', { name: 'Name of the body' }).fill('Lan');
    await panel.getByRole('button', { name: 'Save as my body' }).click();
    await panel.getByRole('button', { name: 'Lan', exact: true }).waitFor();
    await undo();
    await panel.getByRole('button', { name: 'Lan', exact: true }).waitFor({ state: 'detached' });
    await redo();
    await panel.getByRole('button', { name: 'Lan', exact: true }).waitFor();
    const lan = (await state()).mannequin;
    await panel.getByRole('radio', { name: 'L', exact: true }).click();
    await waitForKey('165,92.5,74.5,98');
    await panel.getByRole('button', { name: 'Lan', exact: true }).click();
    await waitForKey(`${lan.height},${lan.bust},${lan.waist},${lan.hip}`);
    assert.equal(await panel.getByRole('button', { name: 'Lan', exact: true }).getAttribute('aria-pressed'), 'true');

    // A reload keeps the design's body and the saved body.
    // The autosave (if the editor shows its state, until it says Saved).
    await page.waitForFunction(() => (document.querySelector('[data-testid="save-state"]')?.textContent ?? 'Saved') === 'Saved', null, { timeout: 10_000 });
    await page.waitForTimeout(1000);
    await page.reload();
    await page.getByTestId('studio').waitFor();
    await waitForKey(`${lan.height},${lan.bust},${lan.waist},${lan.hip}`);
    await page.getByRole('toolbar', { name: 'Library' }).getByRole('radio', { name: 'Avatar' }).click();
    await panel.getByRole('button', { name: 'Lan', exact: true }).waitFor();
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Male body (v2 ticket 16): the Model tab chooses Male (men\'s M, a chest, no under-bust), one undo step; the avatar is made in the worker and measures the chart; the live cloth (v2 ticket 04) starts from the placement on it: at rest, seams closed, no vertex inside the body, the GPU matches the CPU', async () => {
    const { context, page, problems } = await openHome({ viewport: SIZES.laptop });
    await openDesign(page, false, 'tshirt');
    // The cloth drapes by itself (v2 ticket 04): the pieces are the cloth's, not placed previews.
    await page.waitForFunction((sel) => ['running', 'rest'].includes(document.querySelector(sel)?.dataset.simulation), CANVAS_3D, { timeout: 60_000 });
    const waitForKey = (key) => page.waitForFunction(([sel, k]) => document.querySelector(sel)?.dataset.mannequin === k, [CANVAS_3D, key], { timeout: 60_000 });
    const state = () => page.evaluate(() => window.__toileAvatar.state());
    const simulation = (name) => page.evaluate((n) => window.__toileSimulation[n](), name);
    const mm = (m) => `${(m * 1000).toFixed(2)} mm`;
    await waitForKey('162.5,88,70,94');
    await page.getByRole('toolbar', { name: 'Library' }).getByRole('radio', { name: 'Avatar' }).click();
    const panel = page.locator('.library .panel');
    assert.equal(await panel.getByRole('radio', { name: 'Male', exact: true }).getAttribute('aria-checked'), 'false');
    // Male: the men's chart, size M (the same size), the avatar of the male body.
    await panel.getByRole('radio', { name: 'Male', exact: true }).click();
    await waitForKey('167.5,94,79,96');
    assert.equal(await panel.getByRole('radio', { name: 'M', exact: true }).getAttribute('aria-checked'), 'true');
    assert.equal(await panel.getByRole('radio', { name: 'Male', exact: true }).getAttribute('aria-checked'), 'true');
    await page.waitForFunction(() => window.__toileAvatar.state()?.mannequin.kind === 'male', null, { timeout: 60_000 });
    const man = await state();
    for (const [name, value] of Object.entries({ height: 167.5, bust: 94, waist: 79, hip: 96, neck: 36.5, shoulder: 43, backLength: 45, armLength: 60.5, upperArm: 29.5, thigh: 55, crotchHeight: 76 })) {
      assert.ok(Math.abs(man.measured[name] - value) < 0.25 || (name === 'shoulder' && man.measured[name] > value), `the male body's ${name} is ${man.measured[name]} cm, not ${value}`);
    }
    const timing = await page.evaluate(() => window.__toileAvatar.times());
    console.log(`      avatar worker (male M): shape, points and measurements ${timing.shape.toFixed(0)} ms, mesh ${timing.mesh.toFixed(0)} ms`);
    // The chest, and no under-bust.
    assert.ok(await panel.getByRole('spinbutton', { name: 'Avatar chest', exact: true }).isVisible());
    assert.equal(await panel.getByRole('spinbutton', { name: 'Avatar bust', exact: true }).count(), 0);
    await panel.getByText('More measurements').click();
    assert.equal(await panel.getByRole('spinbutton', { name: 'Avatar under-bust', exact: true }).count(), 0);
    await shot(page, 'design-en-male-model-tab');
    await axe(page, 'the Model tab, male');
    // One undo step: the woman's M back; redo: the man's.
    await page.getByRole('button', { name: 'Undo', exact: true }).click();
    await waitForKey('162.5,88,70,94');
    assert.equal(await panel.getByRole('radio', { name: 'Female', exact: true }).getAttribute('aria-checked'), 'true');
    await page.getByRole('button', { name: 'Redo', exact: true }).click();
    await waitForKey('167.5,94,79,96');

    // The T-shirt at men's M on the male body M rests with the seams closed and no vertex inside.
    assert.equal(await page.getByRole('button', { name: 'Simulate', exact: true }).count(), 0);
    // A rest that holds with no new build (his collision field can come after the redo): not the
    // rest of a cloth before it.
    for (let builds = -1; ; ) {
      await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.simulation === 'rest', CANVAS_3D, { timeout: 900_000 });
      const now = (await simulation('info')).builds;
      if (now === builds) break;
      builds = now;
      await page.waitForTimeout(3000);
    }
    const [info, seams, contact] = [await simulation('info'), await simulation('seams'), await simulation('contact')];
    console.log(`      men's M on the male body M: at rest after ${info.frames} frames (carried ${JSON.stringify(info.carried)}), ${info.vertices} vertices; seam gap max ${mm(seams.maxGap)}; nearest to the body ${mm(contact.body)}, ${contact.touching} vertices touch`);
    assert.ok(seams.maxGap < 1e-3, `a seam is ${mm(seams.maxGap)} open`);
    assert.ok(contact.touching >= 10, `${contact.touching} vertices touch the body`);
    assert.ok(contact.body > 0, `a vertex is ${mm(-contact.body)} inside the body`);
    await page.locator(CANVAS_3D).focus();
    await page.keyboard.press('1');
    await shot(page, 'design-en-male-rest');
    const result = await page.evaluate(() => window.__toileSimulation.compare(40));
    console.log(`      GPU vs CPU: ${result.vertices} vertices, ${result.frames} frames: max difference ${result.maxDifference.toExponential(2)} m, max move ${(result.maxMove * 1000).toFixed(1)} mm`);
    assert.ok(result.maxDifference < 1e-4, `max difference ${result.maxDifference} m`);
    assert.deepEqual(problems, []);
    await context.close();
  });

  for (const [density, touch, sizes] of [
    ['touch, Vietnamese', true, ['portrait', 'landscape']],
    ['mouse, English', false, ['laptop']],
  ]) {
    await check(`Home and design editor layout (ticket 03), ${density}, ${sizes.map((s) => `${SIZES[s].width}x${SIZES[s].height}`).join(' and ')}: the page fits the window, no clipped text, the 3D view has the most room${touch ? ', touch targets 44 px and 8 px apart' : ''}; axe in Ecru and Nocturne`, async () => {
      const options = touch ? { viewport: SIZES[sizes[0]], hasTouch: true, locale: 'vi-VN' } : { viewport: SIZES[sizes[0]] };
      const { context, page, problems } = await openHome(options);
      const themes = touch ? ['Sáng', 'Tối'] : ['Light', 'Dark'];
      assert.equal(await page.evaluate(() => document.documentElement.dataset.density), touch ? 'touch' : 'compact');

      // The home screen.
      for (const theme of themes) {
        await setTheme(page, theme);
        for (const size of sizes) {
          const where = `home, ${size}, ${theme}`;
          await resize(page, SIZES[size]);
          await assertFits(page, where);
          assert.deepEqual([...(await clipped(page)), ...(await cut(page, '.home'))], [], `clipped text (${where})`);
          if (touch) assert.deepEqual(await targetProblems(page, '.home'), [], `touch targets (${where})`);
          await axe(page, where);
          await shot(page, `home-${size}-${theme === themes[0] ? 'light' : 'dark'}`);
        }
      }

      // The design editor, with the Templates panel and the Avatar panel.
      await openDesign(page, touch);
      if (sizes.length > 1) {
        // A rotation with a tooltip or the Settings panel open: what floats at its old place does not make the page wider.
        await resize(page, SIZES.landscape);
        for (const open of ['tooltip', 'Settings']) {
          if (open === 'Settings') await openSettings(page);
          else {
            await page.locator('.export').focus();
            await page.keyboard.press('Shift+Tab');
            await page.locator('.tl-tooltip').waitFor();
          }
          for (const size of ['portrait', 'landscape']) {
            // Read at once: the box moves with the next frames.
            await page.setViewportSize(SIZES[size]);
            await assertFits(page, `a rotation to ${size} with the ${open} open`);
          }
          await page.keyboard.press('Escape');
        }
        await page.getByRole('dialog').waitFor({ state: 'detached' });
      }
      const rail = page.locator('.library-rail');
      for (const theme of themes) {
        await setTheme(page, theme);
        for (const size of sizes) {
          await resize(page, SIZES[size]);
          for (const tab of [0, 4]) {
            const item = rail.getByRole('radio').nth(tab);
            if ((await item.getAttribute('aria-checked')) !== 'true') await item.click();
            await page.locator('.library .panel').waitFor();
            const where = `design editor, ${size}, ${theme}, ${await page.locator('.library .panel h2').innerText()}`;
            await assertFits(page, where);
            assert.deepEqual([...(await clipped(page)), ...(await cut(page, '.studio'))], [], `clipped text (${where})`);
            if (touch) assert.deepEqual(await targetProblems(page, '.studio'), [], `touch targets (${where})`);
            // The 3D view has the most room: half of the window or more, and 1.5 times the library's width.
            const [views, library] = [await page.locator('.views').boundingBox(), await page.locator('.library').boundingBox()];
            const area = SIZES[size].width * SIZES[size].height;
            assert.ok(views.width * views.height >= 0.5 * area, `${where}: the views have ${Math.round((100 * views.width * views.height) / area)} % of the window`);
            assert.ok(views.width > 1.5 * library.width, `${where}: the views are wider than the library: ${views.width} / ${library.width}`);
            await axe(page, where);
            await shot(page, `design-${size}-${theme === themes[0] ? 'light' : 'dark'}-${tab === 0 ? 'templates' : 'avatar'}`);
          }
          // The Export menu.
          await page.locator('.export').click();
          await page.getByRole('menu').waitFor();
          await settled(page);
          assert.deepEqual(await clipped(page), [], `clipped text (Export, ${size}, ${theme})`);
          if (touch) assert.deepEqual(await targetProblems(page, '[role="menu"]'), [], `touch targets (Export, ${size}, ${theme})`);
          await page.keyboard.press('Escape');
          await page.getByRole('menu').waitFor({ state: 'detached' });
        }
      }
      assert.deepEqual(problems, []);
      await context.close();
    });
  }
}
