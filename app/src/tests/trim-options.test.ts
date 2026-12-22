// The trims of the design editor's toolbar (v2 ticket 17): the design's "Trims" button switches the
// trims that its template offers, and the settings of each are one command (one undo step); a
// selected part shows the trims on it.
import { render, screen, waitFor } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import { addDesign, shownDesign } from '../design/design.js';
import type { EngineCore } from '../engine.svelte.js';
import { defaultFabricPreset, designTemplates, fabricPresets, sizeCharts, type Command, type ProjectSnapshot } from '../generated/toile_web.js';
import { setLocale } from '../i18n/i18n.svelte.js';
import { studioSubject, type OptionsHost } from '../studio/options.js';
import type { ChoiceOption, ColorOption, GroupOption, NumberOption, ToolbarOption } from '../studio/toolbar.js';
import TrimsToolbarHarness from './TrimsToolbarHarness.svelte';
import { openNodeEngine } from './wasm-node.js';

afterEach(() => setLocale('en', null));

/** A T-shirt, and the toolbar's host for it. */
function tShirt() {
  const core: EngineCore = openNodeEngine();
  core.load(core.sample('bodice', { project: 'Top', front: 'Front', back: 'Back' })!);
  core.dispatch({ type: 'newProject', name: 'Untitled' });
  core.dispatch(addDesign(designTemplates().find((t) => t.id === 't-shirt')!, sizeCharts()[0], 'Cotton jersey'));
  const sent: Command[] = [];
  const project = () => core.snapshot().project as ProjectSnapshot;
  const host = (selected: string[] = []): OptionsHost => ({
    project: project(),
    selected: project().pieces.filter((piece) => selected.includes(piece.name)),
    presets: fabricPresets(),
    defaultPreset: defaultFabricPreset(),
    sizeCharts: sizeCharts(),
    dispatch: (command) => {
      sent.push(command);
      return core.dispatch(command);
    },
  });
  return { core, sent, host, project };
}

const trims = (host: OptionsHost) => studioSubject(host).options.find((option) => option.id === 'trims') as GroupOption | undefined;
const section = (host: OptionsHost, id: string) => trims(host)!.sections.find((s) => s.id === id)!;
const named = <T extends ToolbarOption>(options: ToolbarOption[], name: string) => options.find((o) => o.id.endsWith(`:${name}`)) as T;

describe('the trims of the toolbar (v2 ticket 17)', () => {
  it('the design offers the trims of its template; a switch puts one on, and its settings are one command each', () => {
    const { sent, host, project } = tShirt();
    expect(trims(host())!.label).toBe('Trims');
    expect(trims(host())!.sections.map((s) => [s.title, s.toggle?.checked, s.options.length])).toEqual([
      ['Front buttons', false, 0],
      ['Topstitched hems', false, 0],
    ]);
    section(host(), 'frontButtons').toggle!.onchange(true);
    expect(sent.at(-1)).toMatchObject({ type: 'setDesignTrim', key: 'frontButtons', on: true });
    let options = section(host(), 'frontButtons').options;
    expect(options.map((o) => o.label)).toEqual(['Button size', 'Set by', 'Buttons', 'Color']);
    named<NumberOption>(options, 'count').onchange(7);
    expect(sent.at(-1)).toMatchObject({ type: 'setTrim', spec: { kind: 'buttons', row: { count: 7 } } });
    named<ChoiceOption>(section(host(), 'frontButtons').options, 'place').onchange('spacing');
    options = section(host(), 'frontButtons').options;
    expect(named<NumberOption>(options, 'spacing').value).toBe(80);
    named<NumberOption>(options, 'size').onchange(18);
    named<ColorOption>(section(host(), 'frontButtons').options, 'color').onchange('#1f2a44');
    expect(project().trims).toHaveLength(1);
    expect(project().trims[0]).toMatchObject({ key: 'frontButtons', color: '#1f2a44', spec: { size: 18, row: { spacing: 80 } } });

    // No trim takes the design off its template, and a new size keeps them.
    expect(shownDesign(project().designs)!.live).toBe(true);
    const size = studioSubject(host()).options.find((o) => o.id === 'size') as ChoiceOption;
    size.onchange('L');
    expect(project().trims[0]).toMatchObject({ color: '#1f2a44', spec: { size: 18 } });

    section(host(), 'hemStitch').toggle!.onchange(true);
    const stitch = section(host(), 'hemStitch').options;
    expect(stitch.map((o) => o.label)).toEqual(['From edge', 'Rows', 'Color']);
    named<ChoiceOption>(stitch, 'rows').onchange('1');
    expect(sent.at(-1)).toMatchObject({ type: 'setTrim', spec: { kind: 'topstitch', rows: 1 } });
    section(host(), 'frontButtons').toggle!.onchange(false);
    expect(project().trims.map((t) => t.key)).toEqual(['hemStitch']);
  });

  it('a selected piece shows the trims on it, with Remove trim; a piece without any has no Trims button', () => {
    const { sent, host, project } = tShirt();
    section(host(), 'frontButtons').toggle!.onchange(true);
    expect(trims(host(['Back']))).toBeUndefined();
    expect(studioSubject(host(['Back'])).kind).toBe('part');
    const part = trims(host(['Front']))!;
    expect(part.sections.map((s) => [s.title, s.toggle])).toEqual([['Front buttons', undefined]]);
    const remove = part.sections[0].options.at(-1)!;
    expect(remove.label).toBe('Remove trim');
    if (remove.kind === 'button') remove.onclick();
    expect(sent.at(-1)).toMatchObject({ type: 'deleteTrims' });
    expect(project().trims).toEqual([]);
  });

  it('the Trims button opens a panel with the switches, and the colors of a trim that is on', async () => {
    const { host } = tShirt();
    section(host(), 'frontButtons').toggle!.onchange(true);
    const user = userEvent.setup();
    render(TrimsToolbarHarness, { props: { subject: studioSubject(host()) } });
    await user.click(screen.getByRole('button', { name: 'Trims' }));
    // jsdom has no layout, so the popover is never placed and stays `visibility: hidden`.
    const panel = await waitFor(() => {
      const found = document.querySelector<HTMLElement>('[role="dialog"][aria-label="Trims"]');
      if (!found) throw new Error('no Trims panel');
      return found;
    });
    expect([...panel.querySelectorAll('[data-section]')].map((s) => (s as HTMLElement).dataset.section)).toEqual(['frontButtons', 'hemStitch']);
    expect(panel.querySelectorAll('[role="switch"]')).toHaveLength(2);
    expect(panel.querySelector('[aria-label="Navy #1f2a44"]')).not.toBeNull();
    expect(panel.querySelector<HTMLInputElement>('input[aria-label="Button size"]')!.value).toBe('14');
  });
});
