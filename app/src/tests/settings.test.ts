// The view settings of ticket 62 (theme, density, layout), with the fit map in one JSON value on
// this device (ViewSettings; the fit map's own tests are in fit-map.test.ts).
import { describe, expect, it } from 'vitest';
import { VIEW_SETTINGS_KEY, ViewSettings } from '../viewport/view-settings.svelte.js';
import { blocked, memory } from './fake-memory.js';

describe('ViewSettings (ticket 62)', () => {
  it('starts in Ecru, auto density, the inspector shown and the split in the middle', () => {
    const settings = new ViewSettings(memory());
    expect([settings.theme, settings.density, settings.inspector, settings.split]).toEqual(['light', 'auto', true, 0.5]);
  });

  it('keeps each choice in the one value, and reads it at the next start', () => {
    const kept = memory();
    const settings = new ViewSettings(kept);
    settings.setTheme('dark');
    settings.setDensity('touch');
    settings.setInspector(false);
    settings.setSplit(0.6234);
    expect([...kept.items.keys()]).toEqual([VIEW_SETTINGS_KEY]);
    expect(JSON.parse(kept.items.get(VIEW_SETTINGS_KEY)!)).toEqual({ fitMap: false, theme: 'dark', density: 'touch', inspector: false, split: 0.623 });
    const next = new ViewSettings(kept);
    expect([next.theme, next.density, next.inspector, next.split]).toEqual(['dark', 'touch', false, 0.623]);
  });

  it('ignores values it does not know, and works without localStorage', () => {
    const odd = new ViewSettings(memory(new Map([[VIEW_SETTINGS_KEY, JSON.stringify({ theme: 'sepia', density: 'huge', split: 7, inspector: 'no' })]])));
    expect([odd.theme, odd.density, odd.split, odd.inspector]).toEqual(['light', 'auto', 0.5, true]);
    const session = new ViewSettings(blocked());
    session.setTheme('dark');
    expect(session.theme).toBe('dark');
  });
});
