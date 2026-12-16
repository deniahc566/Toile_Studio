// Ticket 21, install as an app: main.ts calls startPwa() once.
// - The <meta name="theme-color"> follows the theme (the browser and app title bar).
// - Production builds register the service worker (offline use and "Reload to update").
//   `npm run dev` and the unit tests do not: they have no sw.js and no build version.
import { SW_FILE, VERSION_META } from './build-info.js';
import { AppUpdates } from './updates.svelte.js';

/** The color of the menu bar (`surface-panel`) in the theme of the page. */
const CHROME_COLOR = '--surface-panel';

export interface PwaOptions {
  /** Writes the open project before "Reload to update" reloads the page. */
  flush: () => Promise<void>;
}

export function startPwa(options: PwaOptions, win: Window = window): AppUpdates | null {
  followThemeColor(win.document);
  const pageVersion = win.document.querySelector(`meta[name="${VERSION_META}"]`)?.getAttribute('content') ?? null;
  if (!import.meta.env.PROD || !pageVersion || !('serviceWorker' in win.navigator)) return null;
  const updates = new AppUpdates(win.navigator.serviceWorker, { pageVersion, flush: options.flush });
  updates.listen(win);
  // After the page loaded, so the worker's downloads do not slow down the first start.
  const register = () => void updates.register(`./${SW_FILE}`);
  if (win.document.readyState === 'complete') register();
  else win.addEventListener('load', register, { once: true });
  return updates;
}

/** Keeps <meta name="theme-color"> at the menu bar color of the theme (data-theme on <html>). */
export function followThemeColor(doc: Document): () => void {
  const meta = doc.querySelector<HTMLMetaElement>('meta[name="theme-color"]');
  const view = doc.defaultView;
  if (!meta || !view) return () => {};
  const update = () => {
    const color = view.getComputedStyle(doc.documentElement).getPropertyValue(CHROME_COLOR).trim();
    if (color) meta.content = color;
  };
  const observer = new view.MutationObserver(update);
  observer.observe(doc.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
  update();
  return () => observer.disconnect();
}
