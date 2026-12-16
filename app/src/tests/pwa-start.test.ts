import { afterEach, describe, expect, it, vi } from 'vitest';
import { followThemeColor, startPwa } from '../pwa/start.js';

afterEach(() => {
  document.head.innerHTML = '';
  document.documentElement.removeAttribute('data-theme');
  document.documentElement.removeAttribute('style');
});

describe('startPwa', () => {
  it('does not register a service worker outside a production build (dev server, tests)', () => {
    document.head.innerHTML = '<meta name="toile-version" content="abc">';
    const register = vi.fn();
    Object.defineProperty(navigator, 'serviceWorker', { value: { register }, configurable: true });
    try {
      expect(import.meta.env.PROD).toBe(false);
      expect(startPwa({ flush: async () => {} })).toBeNull();
      expect(register).not.toHaveBeenCalled();
    } finally {
      delete (navigator as { serviceWorker?: unknown }).serviceWorker;
    }
  });
});

describe('followThemeColor', () => {
  it('keeps <meta name="theme-color"> at the menu bar color of the theme', async () => {
    document.head.innerHTML = '<meta name="theme-color" content="#000000">';
    const root = document.documentElement;
    root.style.setProperty('--surface-panel', '#1a1c1f');
    const stop = followThemeColor(document);
    const meta = document.querySelector<HTMLMetaElement>('meta[name="theme-color"]')!;
    expect(meta.content).toBe('#1a1c1f');
    root.style.setProperty('--surface-panel', '#fcfdff');
    root.dataset.theme = 'light';
    await vi.waitFor(() => expect(meta.content).toBe('#fcfdff'));
    stop();
    root.style.setProperty('--surface-panel', '#1a1c1f');
    root.dataset.theme = 'dark';
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(meta.content).toBe('#fcfdff');
  });
});
