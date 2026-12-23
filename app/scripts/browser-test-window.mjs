// Shared helpers of the browser checks for the window (ticket 62): the Settings panel (Theme,
// Language, Density), the inspector button (under 1200 px wide the inspector is a sheet, closed at
// the start), the sample, the Add fabric picker, a file to open, a window size, the window's fit
// and its touch targets, and the end of the animations.

const SETTINGS = /^(Settings|Cài đặt)$/;
const THEMES = { Light: 'light', Dark: 'dark', Sáng: 'light', Tối: 'dark' };

/** Waits until the animations of the page end (not the endless ones: the loading hatch). */
export const settled = (page) =>
  page.evaluate(() =>
    Promise.all(
      document
        .getAnimations()
        .filter((a) => a.effect?.getComputedTiming().iterations !== Infinity)
        .map((a) => a.finished.catch(() => {})),
    ),
  );

/** Sets the window's size and waits until the layout follows it (two frames). */
export async function resize(page, size) {
  await page.setViewportSize(size);
  await page.waitForFunction(([w, h]) => innerWidth === w && innerHeight === h, [size.width, size.height]);
  await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))));
}

/** Opens Settings and gives its panel. */
export async function openSettings(page) {
  await page.getByRole('button', { name: SETTINGS }).click();
  const panel = page.getByRole('dialog', { name: SETTINGS });
  await panel.waitFor();
  return panel;
}

/** Closes the Settings panel (Escape). */
export async function closeSettings(page) {
  await page.keyboard.press('Escape');
  await page.getByRole('dialog', { name: SETTINGS }).waitFor({ state: 'detached' });
}

/** Opens Settings, picks `choice` ("Dark", "Tiếng Việt", "Touch"), and closes the panel again. */
export async function chooseSetting(page, choice) {
  const panel = await openSettings(page);
  await panel.getByRole('radio', { name: choice, exact: true }).click();
  await closeSettings(page);
}

/** Picks Light (Ecru, the default) or Dark (Nocturne), in English or Vietnamese, and waits until the page has the theme. */
export async function setTheme(page, theme) {
  await chooseSetting(page, theme);
  await page.waitForFunction((t) => document.documentElement.dataset.theme === t, THEMES[theme]);
}

const inspectorButton = (page) => page.getByRole('button', { name: /^(Show properties|Hiện thuộc tính)$/ });

/** Shows the inspector if it is hidden (the header button "Show properties"). */
export async function showInspector(page) {
  if ((await inspectorButton(page).getAttribute('aria-pressed')) !== 'true') await inspectorButton(page).click();
  await page.locator('#app-inspector').waitFor();
}

/** Hides the inspector if it shows. */
export async function hideInspector(page) {
  if ((await inspectorButton(page).getAttribute('aria-pressed')) === 'true') await inspectorButton(page).click();
  await page.locator('#app-inspector').waitFor({ state: 'hidden' });
}

/** Adds the fabric `name` (My fabrics or the library) to the selected pieces with the Add fabric picker. */
export async function addFabric(page, name) {
  await page.getByRole('button', { name: 'Add fabric', exact: true }).click();
  const option = page.getByRole('option', { name, exact: true });
  await option.click();
  await option.waitFor({ state: 'detached' });
}

/**
 * Waits until one item of the status bar (the footer) shows `text`, and the splash has gone (it
 * covers the window while the GPU starts and the last project opens, ticket 24).
 */
export async function waitForStatus(page, text) {
  await page.waitForFunction(
    (expected) =>
      [...document.querySelectorAll('footer .tl-statusbar > *')].some((item) => item.textContent?.trim() === expected) &&
      !document.querySelector('[data-testid="splash"]'),
    text,
    { timeout: 10_000 },
  );
}

/** File > Open sample, and waits until the status bar counts its two pieces. */
export async function openSample(page) {
  await page.getByRole('button', { name: 'File' }).click();
  await page.getByRole('menuitem', { name: 'Open sample' }).click();
  await waitForStatus(page, '2 pieces');
}

/** File > Open file, and the file picker gets `file`. */
export async function openFile(page, file, names = { file: 'File', open: /Open file/ }) {
  const chooser = page.waitForEvent('filechooser');
  await page.getByRole('button', { name: names.file }).click();
  await page.getByRole('menuitem', { name: names.open }).click();
  await (await chooser).setFiles(file);
}

/** Fails if any part of the page is wider than the window (WCAG reflow), or the status bar is off screen. */
export async function assertFitsWindow(page) {
  const layout = await page.evaluate(() => ({
    width: window.innerWidth,
    height: window.innerHeight,
    scrollWidth: document.documentElement.scrollWidth,
    footerBottom: document.querySelector('footer')?.getBoundingClientRect().bottom ?? Infinity,
  }));
  if (!(layout.scrollWidth <= layout.width)) throw new Error(`page is wider than the window: ${JSON.stringify(layout)}`);
  if (!(layout.footerBottom <= layout.height + 0.5)) throw new Error(`status bar is not on screen: ${JSON.stringify(layout)}`);
}

/**
 * The touch targets in `scope` (a CSS selector): every visible control is 44 x 44 px or larger,
 * and two controls side by side or one over the other are 8 px apart. A segmented control's
 * options are one control (2 px apart); a field's input is inside its field. Gives the problems.
 */
export const targetProblems = (page, scope) =>
  page.evaluate((scope) => {
    // A switch's row is its target (its label toggles it too).
    const selector = 'button, [role="radio"], [role="tab"], [role="menuitem"], [role="menuitemcheckbox"], [role="treeitem"], .tl-switch-row, [role="combobox"], .tl-field, a[href]';
    const roots = [...document.querySelectorAll(scope)];
    const all = roots.flatMap((root) => [...root.querySelectorAll(selector)]);
    const targets = all.filter((el) => {
      const r = el.getBoundingClientRect();
      if (r.width === 0 || r.height === 0 || getComputedStyle(el).visibility === 'hidden') return false;
      // A control in a closed fold (<details>) keeps a box, but it does not show and cannot be tapped.
      if (!el.checkVisibility()) return false;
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
