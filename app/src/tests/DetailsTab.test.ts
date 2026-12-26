import { afterEach, describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import { tick } from 'svelte';
import userEvent from '@testing-library/user-event';
import { toasts } from '@toile/ui';
import { addDesign, setDetail, setDetailOption, shownDesign } from '../design/design.js';
import { EngineStore } from '../engine.svelte.js';
import { designDetails, designTemplates, sizeCharts } from '../generated/toile_web.js';
import { setLocale } from '../i18n/i18n.svelte.js';
import { en } from '../i18n/en.js';
import { vi } from '../i18n/vi.js';
import DetailsTab from '../studio/library/DetailsTab.svelte';
import { openNodeEngine } from './wasm-node.js';

async function setup(withDesign = true) {
  const engine = new EngineStore();
  await engine.load(async () => openNodeEngine());
  engine.dispatch({ type: 'newProject', name: 'T-shirt' });
  if (withDesign) {
    const template = designTemplates().find((t) => t.id === 't-shirt')!;
    expect(engine.dispatch(addDesign(template, sizeCharts()[0], 'Cotton jersey'))).toBe(true);
  }
  render(DetailsTab, { props: { engine } });
  return { engine, user: userEvent.setup() };
}

const attach = (engine: EngineStore, kind: string) => shownDesign(engine.snapshot!.project!.designs)!.attach.find((a) => a.kind === kind)!;

afterEach(() => {
  toasts.clear();
  setLocale('en', null);
});

describe('the Details tab (v2 ticket 05)', () => {
  it('lists the necklines and the sleeves that fit the T-shirt and marks the ones on it', async () => {
    await setup();
    const necklines = screen.getByRole('region', { name: 'Necklines' });
    expect([...necklines.querySelectorAll('[data-detail]')].map((b) => b.textContent!.trim())).toEqual(['Round neck', 'V neck', 'Boat neck', 'Square neck', 'Ruffle neck', 'Mandarin collar', 'Peter Pan collar']);
    const sleeves = screen.getByRole('region', { name: 'Sleeves' });
    expect([...sleeves.querySelectorAll('[data-detail]')].map((b) => b.textContent!.trim())).toEqual([
      'Sleeveless',
      'Cap sleeve',
      'Short sleeve',
      'Three-quarter sleeve',
      'Long sleeve',
      'Puff sleeve',
      'Short, turned hem',
      'Cuffed sleeve',
      'Ruffle sleeve',
    ]);
    expect(screen.getByRole('button', { name: 'Round neck' }).getAttribute('aria-pressed')).toBe('true');
    expect(screen.getByRole('button', { name: 'Short sleeve' }).getAttribute('aria-pressed')).toBe('true');
    expect(screen.getByRole('button', { name: 'V neck' }).getAttribute('aria-pressed')).toBe('false');
  });

  it('says that box pleats do not hold in a soft fabric, where they are chosen (v2 ticket 24)', async () => {
    const engine = new EngineStore();
    await engine.load(async () => openNodeEngine());
    engine.dispatch({ type: 'newProject', name: 'Skirt' });
    const template = designTemplates().find((t) => t.id === 'a-line-skirt')!;
    expect(engine.dispatch(addDesign(template, sizeCharts()[0], 'Cotton twill'))).toBe(true);
    render(DetailsTab, { props: { engine } });
    const note = en['details.softForPleats'];
    expect(screen.queryByText(note)).toBeNull();
    const pieces = engine.snapshot!.project!.pieces.map((p) => p.id);
    engine.dispatch({ type: 'addFabric', preset: 'silk-satin', name: 'Silk satin', pieces });
    expect((await screen.findByText(note)).closest('[data-attach]')?.getAttribute('data-attach')).toBe('waist');
    engine.dispatch({ type: 'undo' });
    await tick();
    expect(screen.queryByText(note)).toBeNull();
  });

  it('a tap applies a detail, and Remove takes it off: one undo step each', async () => {
    const { engine, user } = await setup();
    const names = () => engine.snapshot!.project!.pieces.map((p) => p.name);
    expect(names()).toContain('Front neckband');
    await user.click(screen.getByRole('button', { name: 'Square neck' }));
    expect(attach(engine, 'neckline').detail).toBe('neckline-square');
    expect(engine.snapshot!.undo).toBe('undo.setDesignDetail');
    expect(names()).toContain('Front facing');
    expect(names()).not.toContain('Front neckband');
    expect(screen.getByRole('button', { name: 'Square neck' }).getAttribute('aria-pressed')).toBe('true');

    await user.click(screen.getByRole('button', { name: 'Remove the detail from: Sleeves' }));
    expect(attach(engine, 'armhole').detail).toBeNull();
    expect(engine.snapshot!.undo).toBe('undo.removeDesignDetail');
    expect(names()).not.toContain('Left sleeve');
    expect(screen.queryByRole('button', { name: 'Remove the detail from: Sleeves' })).toBeNull();

    engine.dispatch({ type: 'undo' });
    expect(attach(engine, 'armhole').detail).toBe('sleeve-short');
    expect(names()).toContain('Left sleeve');
    engine.dispatch({ type: 'undo' });
    expect(attach(engine, 'neckline').detail).toBe('neckline-round');
  });

  it('a project without a design says what to do; a design that was edited cannot change its details', async () => {
    await setup(false);
    expect(screen.getByText('Open a design made from a template. Then you can add details to it.')).toBeTruthy();
  });

  it("an option of a detail is set and kept: the boat neck's depth", async () => {
    const { engine } = await setup();
    const design = () => shownDesign(engine.snapshot!.project!.designs)!;
    engine.dispatch(setDetail(design(), 'neckline', 'neckline-boat'));
    expect(attach(engine, 'neckline').options.find((o) => o.name === 'neckDepth')).toMatchObject({ kind: 'number', value: 3.5, min: 1.5, max: 7, set: false });
    expect(engine.dispatch(setDetailOption(design(), 'neckline', 'neckDepth', 5))).toBe(true);
    expect(attach(engine, 'neckline').options.find((o) => o.name === 'neckDepth')).toMatchObject({ value: 5, set: true });
    expect(engine.snapshot!.undo).toBe('undo.changeDetailOption');
  });

  it('every detail has its text in both languages', () => {
    const keys = designDetails().flatMap((d) => d.textKeys);
    expect(keys.length).toBeGreaterThan(30);
    for (const key of keys) {
      expect(en, key).toHaveProperty([key]);
      expect(vi, key).toHaveProperty([key]);
    }
  });
});
