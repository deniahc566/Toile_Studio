import { afterEach, describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import { toasts } from '@toile/ui';
import DesignPanel from '../design/DesignPanel.svelte';
import { addDesign, setDetail, shownDesign } from '../design/design.js';
import { Editor } from '../editor.svelte.js';
import { EngineStore } from '../engine.svelte.js';
import { designTemplates, sizeCharts } from '../generated/toile_web.js';
import { en } from '../i18n/en.js';
import { openNodeEngine } from './wasm-node.js';

async function setup() {
  const engine = new EngineStore();
  await engine.load(async () => openNodeEngine());
  engine.dispatch({ type: 'newProject', name: 'T-shirt' });
  const template = designTemplates().find((t) => t.id === 't-shirt')!;
  const chart = sizeCharts().find((c) => c.id === 'vn-women')!;
  expect(engine.dispatch(addDesign(template, chart, 'Cotton jersey'))).toBe(true);
  const editor = new Editor(() => engine);
  render(DesignPanel, { props: { editor, engine } });
  return { engine, editor, user: userEvent.setup() };
}

const design = (engine: EngineStore) => shownDesign(engine.snapshot!.project!.designs)!;
const frontWidth = (engine: EngineStore) => engine.snapshot!.project!.pieces.find((p) => p.name === 'Front')!.width;

afterEach(() => toasts.clear());

describe('DesignPanel (v2 ticket 01)', () => {
  it('New from template gives the T-shirt with its pieces in the language of the user', async () => {
    const { engine } = await setup();
    const project = engine.snapshot!.project!;
    expect(project.pieces.map((p) => p.name)).toEqual(['Back', 'Front', 'Front neckband', 'Back neckband', 'Left sleeve', 'Right sleeve']);
    expect(project.fabrics.map((f) => f.name)).toEqual(['Cotton jersey']);
    expect(design(engine)).toMatchObject({ template: 't-shirt', live: true, size: { type: 'chart', chart: 'vn-women', size: 'M' } });
    expect(engine.snapshot!.undo).toBe('undo.addDesign');
  });

  it('says that box pleats do not hold in a soft fabric (v2 ticket 24)', async () => {
    const engine = new EngineStore();
    await engine.load(async () => openNodeEngine());
    engine.dispatch({ type: 'newProject', name: 'Skirt' });
    const template = designTemplates().find((t) => t.id === 'a-line-skirt')!;
    expect(engine.dispatch(addDesign(template, sizeCharts()[0], 'Cotton jersey'))).toBe(true);
    const pieces = engine.snapshot!.project!.pieces.map((p) => p.id);
    engine.dispatch({ type: 'addFabric', preset: 'cotton-jersey', name: 'Jersey', pieces });
    render(DesignPanel, { props: { editor: new Editor(() => engine), engine } });
    expect(screen.getByText(en['details.softForPleats'])).toBeTruthy();
  });

  it('the size and each option make the pieces again in one undo step', async () => {
    const { engine, editor, user } = await setup();
    expect(screen.getByRole('heading', { name: 'Design' })).toBeTruthy();
    expect(screen.getByTestId('design-template').textContent).toBe('T-shirt');
    const m = frontWidth(engine);

    await user.click(screen.getByRole('radio', { name: 'XL' }));
    expect(design(engine).size).toEqual({ type: 'chart', chart: 'vn-women', size: 'XL' });
    expect(frontWidth(engine)).toBeGreaterThan(m);
    expect(engine.snapshot!.undo).toBe('undo.changeDesignSize');

    // The sleeve is a detail (v2 ticket 05): a list on its attach point.
    expect(screen.getByRole('combobox', { name: 'Sleeves' }).textContent).toContain('Short sleeve');
    engine.dispatch(setDetail(design(engine), 'armhole', 'sleeve-long'));
    flushSync();
    expect(screen.getByRole('combobox', { name: 'Sleeves' }).textContent).toContain('Long sleeve');
    expect(design(engine).attach.find((a) => a.kind === 'armhole')?.detail).toBe('sleeve-long');
    expect(engine.snapshot!.undo).toBe('undo.setDesignDetail');
    const length = screen.getByRole('spinbutton', { name: 'Body length' }) as HTMLInputElement;
    await user.clear(length);
    await user.type(length, '70{Enter}');
    flushSync();
    expect(design(engine).options.find((o) => o.name === 'length')?.value).toBe(70);

    // Undo goes back one change at a time.
    engine.dispatch({ type: 'undo' });
    expect(design(engine).options.find((o) => o.name === 'length')?.set).toBe(false);
    engine.dispatch({ type: 'undo' });
    expect(design(engine).attach.find((a) => a.kind === 'armhole')?.detail).toBe('sleeve-short');
    engine.dispatch({ type: 'undo' });
    expect(frontWidth(engine)).toBe(m);

    // With a piece selected, the piece's sections have the inspector.
    editor.select([engine.snapshot!.project!.pieces[0].id]);
    flushSync();
    expect(screen.queryByRole('heading', { name: 'Design' })).toBeNull();
  });

  it('a design whose pieces were edited is detached: no fields', async () => {
    const { engine } = await setup();
    const front = engine.snapshot!.project!.pieces[1];
    // v2 ticket 15: the edit waits for "leave the template?".
    expect(engine.dispatch({ type: 'movePoints', points: [front.points[1].id], delta: { x: 5, y: 0 } })).toBe(false);
    expect(design(engine).live).toBe(true);
    engine.detach.confirm();
    flushSync();
    expect(design(engine).live).toBe(false);
    expect(screen.getByText('Its pattern was edited: it does not follow the template now.')).toBeTruthy();
    expect(screen.queryByRole('radio', { name: 'XL' })).toBeNull();
  });
});

describe('the lining (v2 ticket 27)', () => {
  it('is added, changed and taken away from the keyboard, each in one undo step', async () => {
    const engine = new EngineStore();
    await engine.load(async () => openNodeEngine());
    engine.dispatch({ type: 'newProject', name: 'Skirt' });
    const template = designTemplates().find((t) => t.id === 'a-line-skirt')!;
    const chart = sizeCharts().find((c) => c.id === 'vn-women')!;
    engine.dispatch(addDesign(template, chart, 'Cotton'));
    render(DesignPanel, { props: { editor: new Editor(() => engine), engine } });
    const user = userEvent.setup();
    const names = () => engine.snapshot!.project!.pieces.map((p) => p.name);
    const plain = names();

    screen.getByRole('button', { name: 'Add lining' }).focus();
    await user.keyboard('{Enter}');
    flushSync();
    expect(engine.snapshot!.undo).toBe('undo.addLining');
    expect(names()).toContain('Skirt front lining');
    expect(engine.snapshot!.project!.fabrics.map((f) => f.name)).toContain('Lining');

    const above = screen.getByRole('spinbutton', { name: 'Lining above the hem' }) as HTMLInputElement;
    await user.clear(above);
    await user.type(above, '5{Enter}');
    flushSync();
    expect(design(engine).lining).toEqual({ shorter: 50 });
    expect(engine.snapshot!.undo).toBe('undo.changeLining');

    await user.click(screen.getByRole('button', { name: 'Remove lining' }));
    expect(names()).toEqual(plain);
  });
});
