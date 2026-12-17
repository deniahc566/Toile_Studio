// The settings of this device (ticket 62): theme, density and layout, kept in localStorage.
import { describe, expect, it } from 'vitest';
import { DENSITY_KEY, DeviceSettings, INSPECTOR_KEY, SPLIT_KEY, THEME_KEY } from '../settings.svelte.js';
import type { Memory } from '../pwa/persistence.svelte.js';

function memory(items = new Map<string, string>()): Memory & { items: Map<string, string> } {
  return { items, getItem: (key) => items.get(key) ?? null, setItem: (key, value) => void items.set(key, value) };
}

describe('DeviceSettings', () => {
  it('starts in Ecru, auto density, the inspector shown and the split in the middle', () => {
    const settings = new DeviceSettings(memory());
    expect([settings.theme, settings.density, settings.inspector, settings.split]).toEqual(['light', 'auto', true, 0.5]);
  });

  it('keeps each choice, and reads it at the next start', () => {
    const kept = memory();
    const settings = new DeviceSettings(kept);
    settings.setTheme('dark');
    settings.setDensity('touch');
    settings.setInspector(false);
    settings.setSplit(0.6234);
    expect(Object.fromEntries(kept.items)).toEqual({
      [THEME_KEY]: 'dark',
      [DENSITY_KEY]: 'touch',
      [INSPECTOR_KEY]: 'hidden',
      [SPLIT_KEY]: '0.623',
    });
    const next = new DeviceSettings(kept);
    expect([next.theme, next.density, next.inspector, next.split]).toEqual(['dark', 'touch', false, 0.623]);
  });

  it('ignores values it does not know, and works without localStorage', () => {
    const odd = new DeviceSettings(memory(new Map([[THEME_KEY, 'sepia'], [DENSITY_KEY, 'huge'], [SPLIT_KEY, '7']])));
    expect([odd.theme, odd.density, odd.split]).toEqual(['light', 'auto', 0.5]);
    const blocked: Memory = {
      getItem: () => {
        throw new DOMException('denied', 'SecurityError');
      },
      setItem: () => {
        throw new DOMException('denied', 'SecurityError');
      },
    };
    const session = new DeviceSettings(blocked);
    session.setTheme('dark');
    expect(session.theme).toBe('dark');
  });
});
