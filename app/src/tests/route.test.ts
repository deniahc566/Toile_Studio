// The screen in the address (v2, ticket 03): no hash is the home screen, #/design the design editor,
// #/advanced the advanced editor; a new screen is a history entry; Back follows.
import { describe, expect, it } from 'vitest';
import { Route, screenOf, type RouteWindow } from '../route.svelte.js';

/** A window with an address and a history, without a browser. */
function fakeWindow(hash = '') {
  const listeners = new Map<string, Set<() => void>>();
  const entries: string[] = [];
  const win: RouteWindow & { entries: string[]; back(to: string): void } = {
    location: { hash, pathname: '/app/', search: '?x=1' },
    history: {
      pushState: (_data, _unused, url) => {
        entries.push(url);
        win.location.hash = url.includes('#') ? url.slice(url.indexOf('#')) : '';
      },
      replaceState: (_data, _unused, url) => {
        entries[entries.length - 1] = url;
        win.location.hash = url.includes('#') ? url.slice(url.indexOf('#')) : '';
      },
    },
    addEventListener: (type, listener) => {
      if (!listeners.has(type)) listeners.set(type, new Set());
      listeners.get(type)!.add(listener);
    },
    removeEventListener: (type, listener) => listeners.get(type)?.delete(listener),
    entries,
    /** The browser's Back button: the address changes, then popstate. */
    back(to: string) {
      win.location.hash = to;
      for (const listener of listeners.get('popstate') ?? []) listener();
    },
  };
  return win;
}

describe('the route (v2, ticket 03)', () => {
  it('reads the screen from the hash: home for no hash and any other hash', () => {
    expect(screenOf('')).toBe('home');
    expect(screenOf('#/design')).toBe('design');
    expect(screenOf('#/advanced')).toBe('advanced');
    expect(screenOf('#/other')).toBe('home');
  });

  it('starts on the screen of the address, so a reload stays on it', () => {
    expect(new Route(fakeWindow('#/advanced')).screen).toBe('advanced');
    expect(new Route(fakeWindow()).screen).toBe('home');
  });

  it('a new screen is a new history entry with the same path and query; Back goes to the screen before', () => {
    const win = fakeWindow();
    const route = new Route(win);
    route.go('design');
    expect(route.screen).toBe('design');
    expect(win.entries).toEqual(['/app/?x=1#/design']);
    route.go('design');
    expect(win.entries).toHaveLength(1);
    route.go('home');
    expect(win.entries.at(-1)).toBe('/app/?x=1');
    win.back('#/design');
    expect(route.screen).toBe('design');
    route.go('advanced', { replace: true });
    expect(win.entries).toEqual(['/app/?x=1#/design', '/app/?x=1#/advanced']);
    route.dispose();
    win.back('');
    expect(route.screen).toBe('advanced');
  });

  it('without a window the screen is only state (tests)', () => {
    const route = new Route(null);
    expect(route.screen).toBe('home');
    route.go('advanced');
    expect(route.screen).toBe('advanced');
  });
});
