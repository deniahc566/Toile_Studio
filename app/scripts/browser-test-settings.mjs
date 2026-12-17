// The header of ticket 62 for the browser checks: the Settings panel (Theme, Language, Density) and
// the inspector button (under 1200 px wide the inspector is a sheet, closed at the start).

const SETTINGS = /^(Settings|Cài đặt)$/;
const THEMES = { Light: 'light', Dark: 'dark', Sáng: 'light', Tối: 'dark' };

/** Opens Settings, picks `choice` ("Dark", "Tiếng Việt", "Touch"), and closes the panel again. */
export async function chooseSetting(page, choice) {
  await page.getByRole('button', { name: SETTINGS }).click();
  const panel = page.getByRole('dialog', { name: SETTINGS });
  await panel.getByRole('radio', { name: choice, exact: true }).click();
  await page.keyboard.press('Escape');
  await panel.waitFor({ state: 'detached' });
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
