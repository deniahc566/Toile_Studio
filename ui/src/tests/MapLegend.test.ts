import { describe, expect, it } from 'vitest';
import { render, screen, within } from '@testing-library/svelte';
import MapLegend from '../lib/components/MapLegend.svelte';

describe('MapLegend', () => {
  it('continuous: the scale with its values, and no fit levels', () => {
    const { container } = render(MapLegend, { props: { title: 'Strain', unit: '%', min: 0, max: 20 } });
    expect(container.querySelector('figure > figcaption')?.textContent?.replace(/\s+/g, ' ').trim()).toBe('Strain %');
    expect(container.querySelector('.tl-legend__bar')?.getAttribute('aria-hidden')).toBe('true');
    expect([...container.querySelectorAll('.tl-legend__ticks span')].map((s) => s.textContent)).toEqual(['0', '5', '10', '15', '20']);
    expect(screen.queryByRole('list')).toBeNull();
  });

  it('fit: the three levels, without a scale', () => {
    const { container } = render(MapLegend, { props: { title: 'Fit', mode: 'fit' } });
    const items = within(screen.getByRole('list')).getAllByRole('listitem');
    expect(items.map((item) => item.textContent?.trim())).toEqual(['Fits', 'Tight', 'Too tight']);
    expect(container.querySelector('.tl-legend__bar')).toBeNull();
  });

  it('continuous with bins: the scale, then each level on a row with its values', () => {
    const bins = [
      { kind: 'ok' as const, label: 'Fits', range: 'less than 3 %' },
      { kind: 'tight' as const, label: 'Tight', range: '3 to 10 %' },
      { kind: 'over' as const, label: 'Too tight', range: 'more than 10 %' },
    ];
    const { container } = render(MapLegend, { props: { title: 'Strain', unit: '%', max: 20, bins } });
    expect(container.querySelector('.tl-legend__bar')).toBeTruthy();
    const list = screen.getByRole('list');
    expect(list.classList.contains('tl-legend__bins--ranges')).toBe(true);
    const items = within(list).getAllByRole('listitem');
    expect(items.map((item) => item.textContent?.replace(/\s+/g, ' ').trim())).toEqual([
      'Fits less than 3 %',
      'Tight 3 to 10 %',
      'Too tight more than 10 %',
    ]);
    expect(items.map((item) => item.dataset.kind)).toEqual(['ok', 'tight', 'over']);
    expect(container.querySelector('.tl-bin__chip--tight')?.getAttribute('aria-hidden')).toBe('true');
  });
});
