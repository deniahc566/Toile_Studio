// Browser checks of "How it is drafted" (v2 ticket 14), run by browser-test.mjs with its helpers:
// Advanced › How it is drafted puts the steps beside the pattern; a step marks its points and lines
// on the canvas (pixels in the selection color); the pattern beside it only pans; a change of an
// option changes the values; nothing is added to the undo history and the selection stays. In
// Vietnamese (touch) and English (mouse and keyboard), at 1280 × 800 and 1024 × 1366: the page fits,
// no clipped text, the touch targets, axe in Ecru and Nocturne.
import assert from 'node:assert/strict';
import { clipped } from './browser-test-i18n.mjs';
import { setTheme, settled, targetProblems } from './browser-test-window.mjs';

const CANVAS_2D = '.view[data-view="pattern"] canvas';
const SIZES = { laptop: { width: 1280, height: 800 }, portrait: { width: 1024, height: 1366 } };

export async function draftingChecks(h) {
  const { check, browser, url, axe, shot } = h;

  async function openTShirt(options) {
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
      () => !document.querySelector('[data-testid="splash"]') && document.querySelector('[data-template="tshirt"]')?.disabled === false,
      null,
      { timeout: 30_000 },
    );
    await page.locator('[data-template="tshirt"]').click();
    await page.getByTestId('studio').waitFor();
    return { context, page, problems };
  }

  /** Waits until the pattern canvas has drawn the last change. */
  const frames = (page) => page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => requestAnimationFrame(resolve)))));

  /** The pixels of the pattern canvas in the selection color (--selection-line). */
  async function marked(page) {
    await frames(page);
    const png = (await page.locator(CANVAS_2D).screenshot()).toString('base64');
    return page.evaluate(async (png) => {
      const probe = document.createElement('span');
      probe.style.color = 'var(--selection-line)';
      document.querySelector('[data-testid="studio"]').append(probe);
      const context = new OffscreenCanvas(1, 1).getContext('2d', { willReadFrequently: true });
      context.fillStyle = getComputedStyle(probe).color;
      context.fillRect(0, 0, 1, 1);
      probe.remove();
      const color = context.getImageData(0, 0, 1, 1).data;
      const image = await createImageBitmap(await (await fetch(`data:image/png;base64,${png}`)).blob());
      const canvas = new OffscreenCanvas(image.width, image.height).getContext('2d', { willReadFrequently: true });
      canvas.drawImage(image, 0, 0);
      const { data } = canvas.getImageData(0, 0, image.width, image.height);
      let count = 0;
      for (let i = 0; i < data.length; i += 4) {
        if (Math.abs(data[i] - color[0]) + Math.abs(data[i + 1] - color[1]) + Math.abs(data[i + 2] - color[2]) < 40) count++;
      }
      return count;
    }, png);
  }

  /** The panel, the pattern and the bar: nothing outside the window, clipped or on top of another. */
  async function layout(page, label, touch) {
    await settled(page);
    const boxes = await page.evaluate(() => {
      const box = (selector) => document.querySelector(selector).getBoundingClientRect().toJSON();
      const panel = document.querySelector('[data-testid="drafting"]');
      return {
        width: innerWidth,
        scrollWidth: document.documentElement.scrollWidth,
        pattern: box('.view[data-view="pattern"]'),
        panel: box('[data-testid="drafting"]'),
        wide: [...panel.querySelectorAll('*')]
          .filter((e) => !e.closest('.tl-sr-only') && e.clientWidth > 0 && e.scrollWidth > e.clientWidth + 1)
          .map((e) => `${e.tagName} ${e.className} "${e.textContent.trim().slice(0, 40)}"`),
      };
    });
    assert.ok(boxes.scrollWidth <= boxes.width, `${label}: the page is wider than the window`);
    assert.ok(boxes.pattern.right <= boxes.panel.left + 0.5, `${label}: the steps are beside the pattern: ${JSON.stringify(boxes)}`);
    assert.ok(boxes.pattern.width >= 300, `${label}: the pattern has room: ${JSON.stringify(boxes.pattern)}`);
    assert.ok(boxes.panel.right <= boxes.width + 0.5, `${label}: the steps are in the window`);
    assert.deepEqual(boxes.wide, [], `${label}: text wider than its box`);
    assert.deepEqual(await clipped(page), [], `${label}: clipped text`);
    if (touch) assert.deepEqual(await targetProblems(page, '[data-testid="drafting"], .toolbar, .view[data-view="pattern"] .tl-pane-header'), [], `${label}: touch targets`);
  }

  async function open(page, advanced, item) {
    await page.getByRole('button', { name: advanced, exact: true }).click();
    await page.getByRole('menuitem', { name: item }).click();
    await page.getByRole('menu').waitFor({ state: 'detached' });
    await page.getByTestId('drafting').waitFor();
    await page.locator(CANVAS_2D).waitFor();
  }

  await check('How it is drafted (ticket 14), English, mouse and keyboard, 1280 × 800: Advanced › How it is drafted shows the steps beside the pattern with formulas, values and sources; a step marks its points and lines; the arrows move between steps; the values follow the fit; the pattern only pans; no undo step, the selection stays; axe', async () => {
    const { context, page, problems } = await openTShirt({ viewport: SIZES.laptop });
    const undo = page.getByRole('button', { name: 'Undo' });
    // The user's selection: a piece of the pattern.
    await page.getByRole('radio', { name: 'Pattern', exact: true }).click();
    await page.locator(CANVAS_2D).waitFor();
    await frames(page);
    const title = () => page.locator('.toolbar h2').innerText();
    const area = await page.locator(CANVAS_2D).boundingBox();
    for (let x = 0.1; x < 0.95 && /Design/.test(await title()); x += 0.04) {
      await page.mouse.click(area.x + area.width * x, area.y + area.height * 0.5);
    }
    const selected = await title();
    assert.doesNotMatch(selected, /Design/, 'a piece is selected');
    const before = await undo.isDisabled();

    await open(page, 'Advanced', 'How it is drafted');
    const panel = page.getByTestId('drafting');
    await panel.getByRole('heading', { name: 'How it is drafted' }).waitFor();
    const chest = panel.locator('[data-step="value:chestWidth"]');
    assert.match(await chest.innerText(), /Bust \/ 4 \+ chest ease/);
    assert.match(await chest.innerText(), /Áo tay ráp căn bản không pince/);
    assert.match(await chest.innerText(), /Not checked: read only in a search summary/);
    assert.match(await panel.locator('[data-step="value:backNeckDepth"]').innerText(), /Assumed/);
    await layout(page, '1280 × 800, English', false);
    assert.equal(await marked(page), 0, 'no step, nothing marked');
    await shot(page, 'drafting-en-1280');

    const point = panel.locator('[data-step="point:U"] > button');
    await point.click();
    assert.equal(await point.getAttribute('aria-pressed'), 'true');
    assert.equal(await panel.getByRole('status').innerText(), 'Point U. Points marked on the pattern: 2. Lines: 4.');
    const onPoint = await marked(page);
    assert.ok(onPoint > 400, `the step is easy to see: ${onPoint} pixels`);
    await shot(page, 'drafting-en-1280-point');
    // Keyboard: the next step, Enter.
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('Enter');
    assert.equal(await point.getAttribute('aria-pressed'), 'false');
    assert.equal(await panel.locator('[data-step] > [aria-pressed="true"]').count(), 1);
    await panel.locator('[data-step="value:chestWidth"]').click();
    assert.ok((await marked(page)) > 400);
    await shot(page, 'drafting-en-1280-value');
    await panel.locator('[data-step="edge:front.armhole"]').click();
    await shot(page, 'drafting-en-1280-edge');
    await axe(page, 'How it is drafted, English');

    // The pattern only pans (a middle button drag) and zooms: a drag of the pieces does nothing,
    // with no question and no undo step.
    const pane = await page.locator(CANVAS_2D).boundingBox();
    const origin = () => page.locator(CANVAS_2D).getAttribute('data-origin-x');
    const drag = async (button) => {
      await page.mouse.move(pane.x + pane.width * 0.5, pane.y + pane.height * 0.5);
      await page.mouse.down({ button });
      await page.mouse.move(pane.x + pane.width * 0.5 + 60, pane.y + pane.height * 0.5 + 30, { steps: 4 });
      await page.mouse.up({ button });
      await frames(page);
    };
    const at = await origin();
    for (let x = 0.15; x < 0.9; x += 0.15) {
      await page.mouse.move(pane.x + pane.width * x, pane.y + pane.height * 0.5);
      await page.mouse.down();
      await page.mouse.move(pane.x + pane.width * x + 30, pane.y + pane.height * 0.5 + 30, { steps: 3 });
      await page.mouse.up();
    }
    assert.equal(await origin(), at);
    await drag('middle');
    assert.notEqual(await origin(), at, 'the middle button pans');
    assert.equal(await page.getByRole('dialog').count(), 0);
    assert.equal(await undo.isDisabled(), before);
    assert.equal(await title(), selected, 'the selection stays');

    // The fit is an option of the design: the values follow it.
    await page.getByRole('button', { name: 'Clear the selection' }).click();
    const value = async () => Number.parseFloat(await chest.locator('.value').innerText());
    const regular = await value();
    await page.getByRole('radio', { name: 'Loose', exact: true }).click();
    await page.waitForFunction(([was]) => Number.parseFloat(document.querySelector('[data-step="value:chestWidth"] .value').textContent) === was + 2, [regular]);

    // A measurement of the body, in the Avatar tab beside the steps: the values follow it.
    await page.getByRole('toolbar', { name: 'Library' }).getByRole('radio', { name: 'Avatar' }).click();
    const bust = page.locator('.library .panel').getByRole('spinbutton', { name: 'Avatar bust', exact: true });
    const loose = await value();
    await bust.fill(String(Number.parseFloat(await bust.inputValue()) + 4));
    await bust.press('Enter');
    await page.waitForFunction(([was]) => Number.parseFloat(document.querySelector('[data-step="value:chestWidth"] .value').textContent) === was + 1, [loose]);
    assert.match(await panel.locator('.intro').innerText(), /The values are for the measurements of this design\./);
    await panel.getByRole('button', { name: 'Close the steps' }).click();
    await panel.waitFor({ state: 'detached' });
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('How it is drafted (ticket 14), Vietnamese, touch, 1024 × 1366 and 1280 × 800, Ecru and Nocturne: names a tailor reads, a tap marks the step, no clipped text, the targets are 44 px and 8 px apart, axe', async () => {
    const { context, page, problems } = await openTShirt({ viewport: SIZES.portrait, hasTouch: true, firstStart: true });
    await open(page, 'Nâng cao', 'Cách dựng rập');
    const panel = page.getByTestId('drafting');
    const chest = panel.locator('[data-step="value:chestWidth"]');
    assert.match(await chest.innerText(), /Ngang ngực[\s\S]*Vòng ngực \/ 4 \+ cử động ngực/);
    await panel.locator('[data-step="point:U"]').tap();
    assert.ok((await marked(page)) > 400);
    await layout(page, '1024 × 1366, Vietnamese', true);
    await shot(page, 'drafting-vi-1024-point');
    await chest.scrollIntoViewIfNeeded();
    await chest.tap();
    await shot(page, 'drafting-vi-1024-value');
    await axe(page, 'How it is drafted, Vietnamese');
    await panel.locator('[data-step="curve:front.S"]').tap();
    await shot(page, 'drafting-vi-1024-curve');
    await setTheme(page, 'Tối');
    await axe(page, 'How it is drafted, Vietnamese, Nocturne');
    assert.ok((await marked(page)) > 100);
    await shot(page, 'drafting-vi-1024-dark');
    await setTheme(page, 'Sáng');
    await page.setViewportSize(SIZES.laptop);
    await layout(page, '1280 × 800, Vietnamese', true);
    await shot(page, 'drafting-vi-1280');
    assert.deepEqual(problems, []);
    await context.close();
  });

  // v2 ticket 35: the panel's code and the notes of the template files load when the panel opens.
  await check('how it is drafted: the panel says so when its file does not load, and nothing moves', async () => {
    const context = await browser.newContext({ viewport: SIZES.laptop, deviceScaleFactor: 1, serviceWorkers: 'block', firstStart: true });
    try {
      await context.route(/DraftingPanel-[^/]*\.js$/, (route) => route.abort());
      const page = await context.newPage();
      await page.goto(url);
      await page.waitForFunction(() => !document.querySelector('[data-testid="splash"]') && document.querySelector('[data-template="tshirt"]')?.disabled === false, null, { timeout: 30_000 });
      await page.locator('[data-template="tshirt"]').click();
      await page.getByTestId('studio').waitFor();
      await page.getByRole('button', { name: 'Nâng cao', exact: true }).click();
      await page.getByRole('menuitem', { name: 'Cách dựng rập' }).click();
      await page.getByText('Toile không thể mở cách dựng rập.').first().waitFor();
      assert.equal(await page.getByTestId('drafting').count(), 0);
      assert.equal(await page.locator('.views[data-drafting]').count(), 0);
    } finally {
      await context.close();
    }
  });
}
