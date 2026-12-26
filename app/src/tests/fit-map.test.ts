import { describe, expect, it } from 'vitest';
import { render, screen, within } from '@testing-library/svelte';
import FitMapLegend from '../viewport/FitMapLegend.svelte';
import { fitBins, fitLevel } from '../viewport/fit-map.js';
import { VIEW_SETTINGS_KEY, ViewSettings } from '../viewport/view-settings.svelte.js';
import { fitMapScale } from '../generated/toile_web.js';
import type { Memory } from '../pwa/persistence.svelte.js';
import { memory } from './fake-memory.js';
import { openNodeEngine } from './wasm-node.js';

describe('ViewSettings', () => {
  it('starts with the fit map off, and keeps it on this device', () => {
    const kept = memory();
    const settings = new ViewSettings(kept);
    expect(settings.fitMap).toBe(false);
    settings.setFitMap(true);
    expect(settings.fitMap).toBe(true);
    expect(JSON.parse(kept.items.get(VIEW_SETTINGS_KEY)!)).toMatchObject({ fitMap: true });
    // The next session reads it.
    expect(new ViewSettings(kept).fitMap).toBe(true);
    settings.setFitMap(false);
    expect(new ViewSettings(kept).fitMap).toBe(false);
  });

  it('keeps the other saved settings, and a damaged value is off', () => {
    const kept = memory();
    kept.items.set(VIEW_SETTINGS_KEY, JSON.stringify({ later: 1 }));
    new ViewSettings(kept).setFitMap(true);
    expect(JSON.parse(kept.items.get(VIEW_SETTINGS_KEY)!)).toMatchObject({ later: 1, fitMap: true });
    for (const damaged of ['{', 'null', '"on"', JSON.stringify({ fitMap: 'yes' })]) {
      kept.items.set(VIEW_SETTINGS_KEY, damaged);
      expect(new ViewSettings(kept).fitMap).toBe(false);
    }
  });

  it('without storage, or when it refuses a write, the setting stays for the session', () => {
    const none = new ViewSettings(null);
    none.setFitMap(true);
    expect(none.fitMap).toBe(true);
    const full: Memory = {
      getItem: () => null,
      setItem: () => {
        throw new Error('QuotaExceededError');
      },
    };
    const settings = new ViewSettings(full);
    expect(() => settings.setFitMap(true)).not.toThrow();
    expect(settings.fitMap).toBe(true);
  });
});

describe('fit map legend', () => {
  it('the levels come from the engine table: less than 3 % fits, 3 to 10 % is tight, more than 10 % is too tight', () => {
    openNodeEngine();
    const scale = fitMapScale();
    expect(scale).toEqual({ tight: 3, over: 10, max: 20, ticks: 5, knitTight: 50, knitOver: 80, knitMax: 100, knitOffset: 1000 });
    expect(fitBins(scale)).toEqual([
      { kind: 'ok', range: 'less than 3 %' },
      { kind: 'tight', range: '3 to 10 %' },
      { kind: 'over', range: 'more than 10 %' },
    ]);
    expect([-1, 0, 2.9, 3, 9.9, 10, 40].map((s) => fitLevel(scale, s))).toEqual(['ok', 'ok', 'ok', 'tight', 'tight', 'over', 'over']);
  });

  it('judges a knit with a stretch limit by the share of the limit that it uses (v2 ticket 37)', async () => {
    openNodeEngine();
    const scale = fitMapScale();
    expect(fitBins(scale, true)).toEqual([
      { kind: 'ok', range: 'less than 50 %' },
      { kind: 'tight', range: '50 to 80 %' },
      { kind: 'over', range: 'more than 80 %' },
    ]);
    expect([997, 1040, 1060, 1090].map((s) => fitLevel(scale, s))).toEqual(['ok', 'ok', 'tight', 'over']);
    const { rerender } = render(FitMapLegend, { props: { hasCloth: true, knit: true, woven: false } });
    const titles = () => [...screen.getByTestId('fit-legend').querySelectorAll('figcaption')].map((f) => f.textContent?.replace(/\s+/g, ' ').trim());
    expect(titles()).toEqual(['Share of the stretch limit %']);
    await rerender({ hasCloth: true, knit: true, woven: true });
    expect(titles()).toEqual(['Strain %', 'Share of the stretch limit %']);
  });

  it('shows the scale in % with its values and the three levels; without a cloth it says what to do', async () => {
    openNodeEngine();
    const { rerender } = render(FitMapLegend, { props: { hasCloth: false } });
    const legend = screen.getByTestId('fit-legend');
    expect(legend.querySelector('figcaption')?.textContent?.replace(/\s+/g, ' ').trim()).toBe('Strain %');
    expect([...legend.querySelectorAll('.tl-legend__ticks span')].map((s) => s.textContent)).toEqual(['0', '5', '10', '15', '20']);
    const levels = within(legend).getAllByRole('listitem').map((item) => item.textContent?.replace(/\s+/g, ' ').trim());
    expect(levels).toEqual(['Fits less than 3 %', 'Tight 3 to 10 %', 'Too tight more than 10 %']);
    expect(within(legend).getByText('Start the simulation to see the strain.')).toBeTruthy();
    await rerender({ hasCloth: true });
    expect(within(legend).queryByText('Start the simulation to see the strain.')).toBeNull();
  });
});
