import { afterEach, describe, expect, it } from 'vitest';
import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import { toasts } from '@toile/ui';
import { addDesign } from '../design/design.js';
import { EngineStore } from '../engine.svelte.js';
import { designTemplates, sizeCharts } from '../generated/toile_web.js';
import DesignStripHarness from './DesignStripHarness.svelte';
import { openNodeEngine } from './wasm-node.js';

async function setup() {
  const engine = new EngineStore();
  await engine.load(async () => openNodeEngine());
  engine.dispatch({ type: 'newProject', name: 'T-shirt' });
  const template = designTemplates().find((t) => t.id === 't-shirt')!;
  const chart = sizeCharts().find((c) => c.id === 'vn-women')!;
  engine.dispatch(addDesign(template, chart, 'Cotton jersey'));
  render(DesignStripHarness, { props: { engine } });
  return { engine, user: userEvent.setup() };
}

const project = (engine: EngineStore) => engine.snapshot!.project!;
const names = (engine: EngineStore) => project(engine).designs.map((design) => design.name);
const shown = (engine: EngineStore) => project(engine).designs.find((design) => design.shown)!.name;
/** The open menu is gone: a click before that is lost. */
const closed = () => waitFor(() => expect(screen.queryByRole('menu', { hidden: true })).toBeNull());

/** Opens a menu by its button and picks a command. jsdom cannot place floating content. */
async function pick(user: ReturnType<typeof userEvent.setup>, button: string, command: string) {
  await user.click(screen.getByRole('button', { name: button }));
  const menu = within(await screen.findByRole('menu', { hidden: true }));
  const item = menu.getAllByRole('menuitem', { hidden: true }).find((element) => element.textContent?.trim() === command);
  expect(item, command).toBeTruthy();
  await user.click(item!);
  await closed();
  flushSync();
}

afterEach(() => toasts.clear());

describe('DesignStrip (v2 ticket 12)', () => {
  it('adds a template to the project, shows a design on a click and duplicates one as a variant', async () => {
    const { engine, user } = await setup();
    // One design: nothing to move or to delete.
    expect(screen.queryByRole('button', { name: 'Move T-shirt' })).toBeNull();
    await pick(user, 'Add design', 'A-line skirt');
    expect(names(engine)).toEqual(['T-shirt', 'A-line skirt']);
    expect(shown(engine)).toBe('A-line skirt');
    expect(engine.snapshot!.undo).toBe('undo.addDesign');

    await user.click(screen.getByRole('button', { name: 'T-shirt' }));
    expect(shown(engine)).toBe('T-shirt');
    expect(engine.snapshot!.undo).toBe('undo.addDesign');
    flushSync();

    await pick(user, 'Commands for T-shirt', 'Duplicate design');
    expect(names(engine)).toEqual(['T-shirt', 'T-shirt 2', 'A-line skirt']);
    expect(shown(engine)).toBe('T-shirt 2');
    expect(engine.snapshot!.undo).toBe('undo.duplicateDesign');
  });

  it('renames a design, moves it with the arrow keys and deletes it; Undo brings it back', async () => {
    const { engine, user } = await setup();
    await pick(user, 'Add design', 'A-line skirt');
    await pick(user, 'Commands for A-line skirt', 'Rename design…');
    const dialog = within(await screen.findByRole('dialog'));
    const field = dialog.getByRole('textbox', { name: 'Name' });
    await user.clear(field);
    expect(dialog.getByRole('button', { name: 'Rename' })).toHaveProperty('disabled', true);
    await user.type(field, 'Skirt{Enter}');
    expect(names(engine)).toEqual(['T-shirt', 'Skirt']);
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());

    const grip = screen.getByRole('button', { name: 'Move Skirt' });
    grip.focus();
    await user.keyboard('{ArrowLeft}');
    expect(names(engine)).toEqual(['Skirt', 'T-shirt']);
    await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Move Skirt' })));
    expect(screen.getByRole('status').textContent).toBe('Skirt is design 1 of 2.');
    // At the end of the row: no step.
    await user.keyboard('{ArrowLeft}');
    expect(names(engine)).toEqual(['Skirt', 'T-shirt']);

    await pick(user, 'Commands for Skirt', 'Delete design');
    expect(names(engine)).toEqual(['T-shirt']);
    expect(shown(engine)).toBe('T-shirt');
    expect(toasts.items.map((item) => item.text)).toContain('Toile deleted the design "Skirt".');
    engine.dispatch({ type: 'undo' });
    expect(names(engine)).toEqual(['Skirt', 'T-shirt']);
    expect(shown(engine)).toBe('Skirt');
  });
});
