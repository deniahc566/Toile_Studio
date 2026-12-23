// The screen that the window shows (v2, ticket 03): the home screen (templates and recent projects),
// the design editor ("Canva" layout), or the advanced editor (the MVP's window, ticket 15). The
// screen is in the address (`#/design`, `#/advanced`; no hash is home), so a reload stays on it
// and the browser's Back button goes back to the home screen. The app opens on the home screen.

export type Screen = 'home' | 'design' | 'advanced';

const HASHES: Record<Screen, string> = { home: '', design: '#/design', advanced: '#/advanced' };

/** The screen of an address's hash ("#/design"); home for any other hash. */
export function screenOf(hash: string): Screen {
  if (hash === HASHES.design) return 'design';
  if (hash === HASHES.advanced) return 'advanced';
  return 'home';
}

/** The part of a window that the route needs (tests give a fake one). */
export interface RouteWindow {
  location: { hash: string; pathname: string; search: string };
  history: { pushState(data: unknown, unused: string, url: string): void; replaceState(data: unknown, unused: string, url: string): void };
  addEventListener(type: 'hashchange' | 'popstate', listener: () => void): void;
  removeEventListener(type: 'hashchange' | 'popstate', listener: () => void): void;
}

export class Route {
  /** The screen that the window shows. */
  screen: Screen = $state('home');

  #win: RouteWindow | null;
  #stop: () => void = () => {};

  /** `win`: the window whose address keeps the screen (null: the screen is only state, tests). */
  constructor(win: RouteWindow | null = typeof window === 'undefined' ? null : window) {
    this.#win = win;
    if (!win) return;
    this.screen = screenOf(win.location.hash);
    const follow = () => (this.screen = screenOf(win.location.hash));
    win.addEventListener('hashchange', follow);
    win.addEventListener('popstate', follow);
    this.#stop = () => {
      win.removeEventListener('hashchange', follow);
      win.removeEventListener('popstate', follow);
    };
  }

  /** Shows `screen`. A new screen is a new entry of the history (Back goes to the one before), unless `replace`. */
  go(screen: Screen, { replace = false }: { replace?: boolean } = {}): void {
    if (screen === this.screen) return;
    this.screen = screen;
    const win = this.#win;
    if (!win) return;
    const url = `${win.location.pathname}${win.location.search}${HASHES[screen]}`;
    if (replace) win.history.replaceState(null, '', url);
    else win.history.pushState(null, '', url);
  }

  /** Stops following the address (tests). */
  dispose(): void {
    this.#stop();
  }
}
