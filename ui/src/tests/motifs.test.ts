import { describe, expect, it } from 'vitest';
import { render } from '@testing-library/svelte';
import { motifNames, motifSvg } from '../lib/motifs/motifs.js';
import { motifParts, prepareMotif } from '../lib/motifs/prepare.js';
import Motif from '../lib/components/Motif.svelte';
import EmptyState from '../lib/components/EmptyState.svelte';
import Splash from '../lib/components/Splash.svelte';

describe('motifs', () => {
  it('draw in one ink (currentColor) and use only "m-" ids', () => {
    for (const name of motifNames) {
      const svg = motifSvg[name];
      expect(svg).toContain('stroke="currentColor"');
      expect(svg).not.toMatch(/#[0-9a-f]{3,6}\b/i);
      for (const [, id] of svg.matchAll(/id="([^"]+)"/g)) expect(id.startsWith('m-')).toBe(true);
    }
  });

  it('get ids per instance, so two copies on a page do not share clip paths', () => {
    const a = prepareMotif('mark', { uid: 'a1' });
    const b = prepareMotif('mark', { uid: 'b2' });
    const ids = (s: string) => [...s.matchAll(/id="([^"]+)"/g)].map((m) => m[1]);
    expect(ids(a).length).toBeGreaterThan(0);
    expect(ids(a).filter((id) => ids(b).includes(id))).toEqual([]);
    for (const [, ref] of a.matchAll(/url\(#([^)]+)\)/g)) expect(ids(a)).toContain(ref);
  });

  it('are decoration without a label, and a named image with one', () => {
    expect(prepareMotif('shears', { uid: 'x' })).toMatch(/aria-hidden="true"/);
    expect(prepareMotif('shears', { uid: 'x' })).not.toContain('<title>');
    const named = prepareMotif('shears', { uid: 'x', label: 'Shears & "pins"' });
    expect(named).toContain('aria-label="Shears &amp; &quot;pins&quot;"');
    expect(named).toContain('<title>Shears &amp; &quot;pins&quot;</title>');
  });

  it('engrave gives each line pathLength, but not the dotted lines', () => {
    const svg = prepareMotif('mark', { uid: 'e', engrave: true });
    expect(svg).toMatch(/<path pathLength="1"/);
    expect(svg).not.toMatch(/<path pathLength="1"[^>]*stroke-dasharray/);
  });

  it('motifParts gives the viewBox and the inner markup for a <pattern>', () => {
    const { viewBox, body } = motifParts('repeat', 'r');
    expect(viewBox).toBe('0 0 240 240');
    expect(body.startsWith('<svg')).toBe(false);
    expect(body).not.toContain('</svg>');
  });
});

describe('brand components', () => {
  it('Motif renders the SVG in a span', () => {
    const { container } = render(Motif, { props: { name: 'thimble', label: 'Thimble' } });
    expect(container.querySelector('.tl-motif svg[role="img"]')?.getAttribute('aria-label')).toBe('Thimble');
  });

  it('EmptyState is a region named by its title, with the repeat behind the plate', () => {
    const { getByRole, container } = render(EmptyState, { props: { title: 'No pieces' } });
    expect(getByRole('region', { name: 'No pieces' })).toBeTruthy();
    expect(getByRole('heading', { level: 2, name: 'No pieces' })).toBeTruthy();
    expect(container.querySelector('.tl-toile svg pattern')).toBeTruthy();
  });

  it('Splash is one status for screen readers', () => {
    const { getByRole } = render(Splash);
    expect(getByRole('status', { name: 'Opening Toile' })).toBeTruthy();
  });
});
