// The design editor's toolbar subject (v2, ticket 03) and the template cards: nothing selected, the
// design's options (until ticket 01: the fabric of all the pieces); pieces selected, theirs. A
// fabric choice is one command; a library fabric goes on as the project's copy if it has one.
import { afterEach, describe, expect, it } from 'vitest';
import type { EngineCore } from '../engine.svelte.js';
import { defaultFabricPreset, designTemplates, fabricPresets, sizeCharts, type Command, type ProjectSnapshot } from '../generated/toile_web.js';
import { addDesign, setDetail, shownDesign } from '../design/design.js';
import type { ChoiceOption, NumberOption } from './../studio/toolbar.js';
import { setLocale } from '../i18n/i18n.svelte.js';
import { TEMPLATE_CARDS, startTemplate } from '../home/templates.js';
import { studioSubject, type OptionsHost } from '../studio/options.js';
import type { SelectOption } from '../studio/toolbar.js';
import { openNodeEngine } from './wasm-node.js';

afterEach(() => setLocale('en', null));

/** The sample bodice (Front, Back) in a node engine, and the commands that the toolbar sends. */
function bodice() {
  const core: EngineCore = openNodeEngine();
  core.load(core.sample('bodice', { project: 'Bodice', front: 'Front', back: 'Back' })!);
  const sent: Command[] = [];
  const host = (selected: string[] = []): OptionsHost => {
    const project = core.snapshot().project as ProjectSnapshot;
    return {
      project,
      selected: project.pieces.filter((piece) => selected.includes(piece.name)),
      presets: fabricPresets(),
      defaultPreset: defaultFabricPreset(),
      dispatch: (command) => {
        sent.push(command);
        return core.dispatch(command);
      },
    };
  };
  return { core, sent, host };
}

const fabric = (host: OptionsHost) => studioSubject(host).options.find((option) => option.id === 'fabric') as SelectOption;

describe("the design editor's toolbar (v2, ticket 03)", () => {
  it("nothing selected: the design's options, the fabric of all its pieces (the default fabric)", () => {
    const { host } = bodice();
    const subject = studioSubject(host());
    expect([subject.kind, subject.title]).toEqual(['design', 'Design']);
    const option = fabric(host());
    expect(option.kind).toBe('select');
    expect(option.label).toBe('Fabric');
    expect(option.value).toBe(defaultFabricPreset());
    // The library, by fabric type; with a heading per type.
    expect(option.items.length).toBe(fabricPresets().length);
    expect(new Set(option.items.map((item) => item.group))).toEqual(new Set(['Light wovens', 'Medium wovens', 'Knits', 'Suiting and wool', 'Heavy wovens', 'Leather and quilted cloth']));
  });

  it('a library fabric goes on all the pieces as one copy; a second choice of it uses that copy; the default fabric is no fabric', () => {
    const { core, sent, host } = bodice();
    const other = fabricPresets().find((preset) => preset.key !== defaultFabricPreset())!;
    fabric(host()).onchange(other.key);
    expect(sent.at(-1)).toMatchObject({ type: 'addFabric', preset: other.key });
    let project = core.snapshot().project!;
    expect(project.fabrics).toHaveLength(1);
    expect(project.pieces.map((piece) => piece.fabric)).toEqual([project.fabrics[0].id, project.fabrics[0].id]);
    // The design shows the project's fabric now, under "In this project".
    const option = fabric(host());
    expect(option.value).toBe(`project:${project.fabrics[0].id}`);
    expect(option.items[0]).toEqual({ value: `project:${project.fabrics[0].id}`, label: project.fabrics[0].name, group: 'In this project' });
    fabric(host()).onchange(defaultFabricPreset());
    expect(sent.at(-1)).toMatchObject({ type: 'setPieceFabric', fabric: null });
    fabric(host()).onchange(other.key);
    expect(sent.at(-1)).toMatchObject({ type: 'setPieceFabric', fabric: project.fabrics[0].id });
    project = core.snapshot().project!;
    expect(project.fabrics).toHaveLength(1);
  });

  it('a selected piece is the subject: its name and its fabric; two pieces with different fabrics show "Different fabrics"', () => {
    const { core, host } = bodice();
    const other = fabricPresets().find((preset) => preset.key !== defaultFabricPreset())!;
    const front = studioSubject(host(['Front']));
    expect([front.kind, front.title]).toEqual(['part', 'Front']);
    fabric(host(['Front'])).onchange(other.key);
    const project = core.snapshot().project!;
    expect(project.pieces.map((piece) => piece.fabric)).toEqual([project.fabrics[0].id, null]);
    const both = studioSubject(host(['Front', 'Back']));
    expect(both.title).toBe('2 pieces');
    expect([fabric(host(['Front', 'Back'])).value, fabric(host(['Front', 'Back'])).placeholder]).toEqual(['', 'Different fabrics']);
  });

  it("a T-shirt design (ticket 01): its size and its template's options, then the fabric; each change is one command that makes the pieces again", () => {
    const core: EngineCore = openNodeEngine();
    core.dispatch({ type: 'newProject', name: 'T-shirt' });
    core.dispatch(addDesign(designTemplates().find((t) => t.id === 't-shirt')!, sizeCharts()[0], 'Cotton jersey'));
    const sent: Command[] = [];
    const host = (): OptionsHost => ({
      project: core.snapshot().project as ProjectSnapshot,
      selected: [],
      presets: fabricPresets(),
      defaultPreset: defaultFabricPreset(),
      sizeCharts: sizeCharts(),
      dispatch: (command) => (sent.push(command), core.dispatch(command)),
    });
    const subject = studioSubject(host());
    expect(subject.options.map((o) => [o.id, o.label, o.kind])).toEqual([
      ['size', 'Size', 'choice'],
      ['option:fit', 'Fit', 'choice'],
      // The trims that its template offers (v2 ticket 17): trim-options.test.ts.
      ['trims', 'Trims', 'group'],
      ['option:length', 'Body length', 'number'],
      ['detail:neckline:neckDepth', 'Neck depth', 'number'],
      ['detail:neckline:bandWidth', 'Neckband width', 'number'],
      ['detail:armhole:sleeveLength', 'Sleeve length', 'number'],
      ['fabric', 'Fabric', 'select'],
    ]);
    const size = subject.options[0] as ChoiceOption;
    expect([size.value, size.items.map((i) => i.label)]).toEqual(['M', ['S', 'M', 'L', 'XL']]);
    size.onchange('L');
    expect(sent.at(-1)).toMatchObject({ type: 'setDesignSize', size: { type: 'chart', chart: 'vn-women', size: 'L' } });
    (studioSubject(host()).options[1] as ChoiceOption).onchange('loose');
    (studioSubject(host()).options[3] as NumberOption).onchange(70);
    expect(sent.slice(-2)).toMatchObject([
      { type: 'setDesignOption', option: 'fit', value: 'loose' },
      { type: 'setDesignOption', option: 'length', value: 70 },
    ]);
    expect(core.snapshot().undo).toBe('undo.changeDesignOption');
    expect((studioSubject(host()).options[3] as NumberOption).value).toBe(70);
    // The options of the details (v2 ticket 05): one command each, with the attach point.
    (studioSubject(host()).options[4] as NumberOption).onchange(12);
    (studioSubject(host()).options[6] as NumberOption).onchange(25);
    expect(sent.slice(-2)).toMatchObject([
      { type: 'setDetailOption', attach: 'neckline', option: 'neckDepth', value: 12 },
      { type: 'setDetailOption', attach: 'armhole', option: 'sleeveLength', value: 25 },
    ]);
    expect(core.snapshot().undo).toBe('undo.changeDetailOption');
    // A detail with other options changes the toolbar: a boat neck has a width and a facing.
    core.dispatch(setDetail(shownDesign(core.snapshot().project!.designs)!, 'neckline', 'neckline-boat'));
    expect(studioSubject(host()).options.map((o) => o.id)).toEqual([
      'size',
      'option:fit',
      'trims',
      'option:length',
      'detail:neckline:neckHalfWidth',
      'detail:neckline:neckDepth',
      'detail:neckline:facingWidth',
      'detail:armhole:sleeveLength',
      'fabric',
    ]);
  });

  it('shows the subject in Vietnamese', () => {
    setLocale('vi', null);
    const { host } = bodice();
    expect(studioSubject(host()).title).toBe('Thiết kế');
    expect(fabric(host()).label).toBe('Vải');
    expect(studioSubject(host(['Front', 'Back'])).title).toBe('2 chi tiết');
  });
});

describe('the template cards (v2, ticket 03)', () => {
  it('the garment templates (tickets 01, 06 and 07) and the sample bodice open in the design editor; the blank pattern in the advanced editor', () => {
    expect(TEMPLATE_CARDS.map((card) => [card.id, card.soon ?? false, card.opens])).toEqual([
      ['tshirt', false, 'design'],
      ['shirt', false, 'design'],
      ['a-line-skirt', false, 'design'],
      ['shift-dress', false, 'design'],
      ['leggings', false, 'design'],
      ['waistcoat', false, 'design'],
      ['jacket', false, 'design'],
      ['sample-bodice', false, 'design'],
      ['blank', false, 'advanced'],
    ]);
    const calls: string[] = [];
    const host = {
      newFromTemplate: (template: string) => (calls.push(`template:${template}`), true),
      openSample: (key: string) => (calls.push(`sample:${key}`), true),
      newProject: () => (calls.push('new'), true),
    };
    expect(TEMPLATE_CARDS.map((card) => startTemplate(card, host))).toEqual([true, true, true, true, true, true, true, true, true]);
    expect(calls).toEqual(['template:t-shirt', 'template:shirt', 'template:a-line-skirt', 'template:shift-dress', 'template:leggings', 'template:waistcoat', 'template:jacket', 'sample:bodice', 'new']);
  });

  it("each number option has a slider that sets it, a detail's option with its attach point (v2 ticket 04)", () => {
    const core: EngineCore = openNodeEngine();
    core.dispatch({ type: 'newProject', name: 'T' });
    core.dispatch(addDesign(designTemplates().find((t) => t.id === 't-shirt')!, sizeCharts()[0], 'Cotton jersey'));
    const project = core.snapshot().project as ProjectSnapshot;
    const moves: (Command | null)[] = [];
    const slider = { input: (c: Command | null) => moves.push(c), commit: (c: Command | null) => moves.push(c) };
    const options = studioSubject({
      project,
      selected: [],
      presets: fabricPresets(),
      defaultPreset: defaultFabricPreset(),
      sizeCharts: sizeCharts(),
      dispatch: () => true,
      slider: slider as never,
    }).options.filter((option) => option.kind === 'number') as NumberOption[];
    expect(options.length).toBeGreaterThan(3);
    expect(options.every((option) => option.slide)).toBe(true);
    const sleeve = options.find((option) => option.id === 'detail:armhole:sleeveLength')!;
    sleeve.slide!.input(20);
    sleeve.slide!.commit(sleeve.value);
    expect(moves).toEqual([{ type: 'setDetailOption', design: shownDesign(project.designs)!.id, attach: 'armhole', option: 'sleeveLength', value: 20 }, null]);
  });
});
