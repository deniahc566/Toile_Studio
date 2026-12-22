// The Model tab (ticket 44, v2 ticket 02): the presets, the main measurements and the details,
// linked; a detail the user set has a mark and a reset; what the body measures; saved bodies; the
// design's body changes with its pieces in one undo step.
import { afterEach, describe, expect, it } from 'vitest';
import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import { toasts } from '@toile/ui';
import AvatarTab from './AvatarTabHarness.svelte';
import { addDesign, shownDesign } from '../design/design.js';
import { EngineStore } from '../engine.svelte.js';
import { chartBody, designTemplates, sizeCharts, type Mannequin } from '../generated/toile_web.js';
import { openNodeEngine } from './wasm-node.js';

async function setup({ withDesign = false, shown = null as Mannequin | null, measured = null as Mannequin | null } = {}) {
  const engine = new EngineStore();
  await engine.load(async () => openNodeEngine());
  engine.dispatch({ type: 'newProject', name: 'Untitled' });
  if (withDesign) {
    const template = designTemplates().find((t) => t.id === 't-shirt')!;
    const chart = sizeCharts().find((c) => c.id === 'vn-women')!;
    expect(engine.dispatch(addDesign(template, chart, 'Cotton jersey'))).toBe(true);
  }
  const view = render(AvatarTab, { props: { engine, shown, measured } });
  return { engine, view, user: userEvent.setup() };
}

const body = (engine: EngineStore) => engine.snapshot!.project!.mannequin;
const field = (name: string) => screen.getByRole('spinbutton', { name }) as HTMLInputElement;
async function type(user: ReturnType<typeof userEvent.setup>, name: string, value: string) {
  await user.clear(field(name));
  await user.type(field(name), `${value}{Enter}`);
}

afterEach(() => toasts.clear());

describe('AvatarTab (v2 ticket 02)', () => {
  it('has the main measurements and, in a fold, the details; every value has a number field', async () => {
    await setup();
    for (const name of ['Avatar height', 'Avatar bust', 'Avatar waist', 'Avatar hip']) expect(field(name)).toBeTruthy();
    const fold = screen.getByText('More measurements').closest('details')!;
    const details = within(fold).getAllByRole('spinbutton', { hidden: true }).map((input) => input.getAttribute('aria-label'));
    expect(details).toEqual([
      'Avatar neck',
      'Avatar shoulder width',
      'Avatar back length',
      'Avatar arm length',
      'Avatar upper arm',
      'Avatar under-bust',
      'Avatar thigh',
      'Avatar crotch height',
    ]);
    expect(screen.getByRole('radio', { name: 'Female' })).toBeTruthy();
  });

  it('a main measurement moves the details; a detail set by the user stays, with a mark and a reset', async () => {
    const { engine, user } = await setup();
    await type(user, 'Avatar bust', '96');
    expect(body(engine).bust).toBe(96);
    expect(body(engine).neck).toBeGreaterThan(39.4);
    expect(body(engine).shoulder).toBeGreaterThan(35.6);
    expect(body(engine).armLength).toBe(59.1);
    expect(engine.snapshot!.undo).toBe('undo.changeMannequin');

    await user.click(screen.getByText('More measurements'));
    await type(user, 'Avatar neck', '36');
    expect(body(engine)).toMatchObject({ neck: 36, set: ['neck'] });
    expect(screen.getByText('Set by you')).toBeTruthy();
    await type(user, 'Avatar bust', '100');
    expect(body(engine).neck).toBe(36);
    await user.click(screen.getByRole('button', { name: 'Link Neck to the main measurements again' }));
    expect(body(engine).set ?? []).toEqual([]);
    expect(body(engine).neck).not.toBe(36);
    expect(screen.queryByText('Set by you')).toBeNull();
  });

  it('a value out of the body\'s plausible range is clamped to it: the fields take their limits from the body', async () => {
    const { engine, user } = await setup();
    await user.click(screen.getByText('More measurements'));
    await type(user, 'Avatar shoulder width', '20');
    // The plausible lower end for a bust of 88 cm (0.22 × 88 + 14).
    expect(body(engine).shoulder).toBe(33.4);
  });

  it('the sizes of the chart are presets; Save as my body keeps the body in the project', async () => {
    const { engine, user } = await setup();
    await user.click(screen.getByRole('radio', { name: 'S' }));
    expect(body(engine)).toEqual(chartBody('vn-women', 'S'));
    expect((screen.getByRole('radio', { name: 'S' }) as HTMLElement).getAttribute('aria-checked')).toBe('true');
    await user.type(screen.getByRole('textbox', { name: 'Name of the body' }), 'Lan');
    await user.click(screen.getByRole('button', { name: 'Save as my body' }));
    expect(engine.snapshot!.undo).toBe('undo.saveBody');
    expect(engine.snapshot!.project!.bodies).toEqual([{ name: 'Lan', measurements: chartBody('vn-women', 'S') }]);
    await user.click(screen.getByRole('radio', { name: 'XL' }));
    await user.click(screen.getByRole('button', { name: 'Lan' }));
    expect(body(engine)).toEqual(chartBody('vn-women', 'S'));
    await user.click(screen.getByRole('button', { name: 'Delete Lan' }));
    expect(engine.snapshot!.project!.bodies).toEqual([]);
  });

  it('with a design, a change is the design\'s body: its pieces are drafted again in the same undo step', async () => {
    const { engine, user } = await setup({ withDesign: true });
    const width = () => engine.snapshot!.project!.pieces.find((p) => p.name === 'Front')!.width;
    const before = width();
    await type(user, 'Avatar bust', '100');
    const design = shownDesign(engine.snapshot!.project!.designs)!;
    expect(design.size).toMatchObject({ type: 'body', measurements: { bust: 100 } });
    expect(body(engine).bust).toBe(100);
    expect(width()).toBeGreaterThan(before);
    expect(engine.snapshot!.undo).toBe('undo.changeDesignSize');
    await user.click(screen.getByRole('radio', { name: 'L' }));
    expect(shownDesign(engine.snapshot!.project!.designs)!.size).toEqual({ type: 'chart', chart: 'vn-women', size: 'L' });
    engine.dispatch({ type: 'undo' });
    expect(body(engine).bust).toBe(100);
  });

  it('shows what the avatar\'s body measures beside a value it does not meet', async () => {
    const shown = chartBody('vn-women', 'M')!;
    const measured = { ...shown, shoulder: 37.2 };
    const { engine } = await setup({ shown, measured });
    engine.dispatch({ type: 'setMannequin', mannequin: shown });
    flushSync();
    expect(screen.getByText('On the avatar: 37.2 cm')).toBeTruthy();
    expect(screen.getAllByText(/On the avatar/)).toHaveLength(1);
  });
});
