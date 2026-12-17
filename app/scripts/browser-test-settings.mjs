// The Settings panel of the header (ticket 62): Theme, Language and Density, for the browser checks.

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
