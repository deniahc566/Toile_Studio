import { afterEach, describe, expect, it } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { createRawSnippet, flushSync } from 'svelte';
import { ToileProvider, toasts } from '@toile/ui';
import PiecesPanel from '../PiecesPanel.svelte';
import { Editor } from '../editor.svelte.js';
import { EngineStore } from '../engine.svelte.js';
import { pieceFabricLook } from '../fabric/fabric.js';
import { openNodeEngine } from './wasm-node.js';

const square = (x: number) => [
  { x, y: 0 },
  { x: x + 100, y: 0 },
  { x: x + 100, y: 100 },
  { x, y: 100 },
];

/** Two pieces (1 and 6). */
async function setup() {
  const engine = new EngineStore();
  await engine.load(async () => openNodeEngine());
  engine.dispatch({ type: 'newProject', name: 'Untitled' });
  engine.dispatch({ type: 'addPiece', name: 'Piece', points: square(0) });
  engine.dispatch({ type: 'addPiece', name: 'Piece', points: square(200) });
  const editor = new Editor(() => engine);
  render(ToileProvider, {
    props: {
      toaster: false,
      children: createRawSnippet(() => ({ render: () => '<div id="host"></div>' })),
    },
  });
  render(PiecesPanel, { props: { editor }, target: document.getElementById('host') as HTMLElement });
  return { engine, editor, user: userEvent.setup() };
}

const rows = () => screen.getAllByRole('treeitem');
const contextmenu = (el: Element) =>
  el.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: 10, clientY: 10, button: 2 }));
/** jsdom takes the submenu for hidden until Bits UI places it: find its items by text. */
const items = () => [
  ...screen.queryAllByRole('menuitemcheckbox', { hidden: true }),
  ...screen.queryAllByRole('menuitem', { hidden: true }),
];
/** The first item with this text: the fabrics of the project come before the library. */
const item = (text: string) => items().find((el) => el.textContent?.trim() === text) as HTMLElement;

afterEach(() => toasts.clear());

describe('pieceFabricLook', () => {
  it('uses the fabric of the project, or the default', () => {
    const fabrics = [{ id: 3, name: 'Denim', color: '#34425e' }] as never;
    const fallback = { color: '#f3f1ea', name: 'Cotton poplin' };
    expect(pieceFabricLook(3, fabrics, fallback)).toEqual({ color: '#34425e', name: 'Denim' });
    expect(pieceFabricLook(null, fabrics, fallback)).toEqual(fallback);
    expect(pieceFabricLook(null, fabrics, undefined)).toBeNull();
  });
});

describe('Fabric from the pieces list (ticket 37)', () => {
  it('shows the fabric in the row name and a swatch of its color', async () => {
    const { engine, editor } = await setup();
    flushSync();
    expect(rows().map((r) => r.getAttribute('aria-label'))).toEqual(['Piece 1, Cotton poplin', 'Piece 2, Cotton poplin']);
    editor.select([1]);
    engine.dispatch({ type: 'addFabric', preset: 'denim', name: 'Denim', pieces: [1] });
    flushSync();
    expect(rows()[0].getAttribute('aria-label')).toMatch(/, Denim$/);
    expect(rows()[1].getAttribute('aria-label')).toMatch(/, Cotton poplin$/);
    const swatch = rows()[0].querySelector('.tl-tree__swatch') as HTMLElement;
    expect(swatch.style.backgroundColor).not.toBe('');
  });

  it('puts a library fabric on all selected pieces in one undo step', async () => {
    const { engine, editor, user } = await setup();
    const pieces = engine.snapshot!.project!.pieces;
    editor.select(pieces.map((p) => p.id));
    flushSync();
    contextmenu(rows()[1]);
    await user.click(await screen.findByRole('menuitem', { name: 'Fabric' }));
    // Ticket 45: one submenu per family of the library, in the library's order.
    await waitFor(() => expect(item('Heavy wovens')).toBeTruthy());
    expect(item('Default fabric (Cotton poplin)')).toBeTruthy();
    const families = ['Light wovens', 'Medium wovens', 'Knits', 'Suiting and wool', 'Heavy wovens'];
    expect(items().map((el) => el.textContent?.trim()).filter((text) => families.includes(text ?? ''))).toEqual(families);
    await user.click(item('Heavy wovens'));
    await waitFor(() => expect(item('Denim')).toBeTruthy());
    // A click without a pointer move: jsdom has no layout, so a move to the inner submenu reads
    // as leaving it (Bits UI's pointer grace) and can close it first.
    fireEvent.click(item('Denim'));
    flushSync();
    const after = engine.snapshot!.project!;
    expect(after.fabrics.map((f) => f.name)).toEqual(['Denim']);
    expect(after.pieces.map((p) => p.fabric)).toEqual([after.fabrics[0].id, after.fabrics[0].id]);
    expect(engine.snapshot!.undo).toMatch(/fabric/i);
    editor.undo();
    flushSync();
    expect(engine.snapshot!.project!.pieces.map((p) => p.fabric ?? null)).toEqual([null, null]);
  });

  it('puts a fabric of the project, or the default fabric, on the selection', async () => {
    const { engine, editor, user } = await setup();
    const ids = engine.snapshot!.project!.pieces.map((p) => p.id);
    engine.dispatch({ type: 'addFabric', preset: 'denim', name: 'Denim', pieces: [ids[0]] });
    const denim = engine.snapshot!.project!.fabrics[0].id;
    editor.select(ids);
    flushSync();
    contextmenu(rows()[0]);
    await user.click(await screen.findByRole('menuitem', { name: 'Fabric' }));
    await waitFor(() => expect(item('Denim')).toBeTruthy());
    await user.click(item('Denim'));
    flushSync();
    expect(engine.snapshot!.project!.pieces.map((p) => p.fabric)).toEqual([denim, denim]);
    contextmenu(rows()[0]);
    await user.click(await screen.findByRole('menuitem', { name: 'Fabric' }));
    await waitFor(() => expect(item('Default fabric (Cotton poplin)')).toBeTruthy());
    await user.click(item('Default fabric (Cotton poplin)'));
    flushSync();
    expect(engine.snapshot!.project!.pieces.map((p) => p.fabric ?? null)).toEqual([null, null]);
  });
});

describe('Layer from the pieces list (ticket 46)', () => {
  it('puts the selected pieces on a layer in one undo step; the layer they are on has the check mark', async () => {
    const { engine, editor, user } = await setup();
    const ids = engine.snapshot!.project!.pieces.map((p) => p.id);
    editor.select(ids);
    flushSync();
    contextmenu(rows()[1]);
    await user.click(await screen.findByRole('menuitem', { name: 'Layer' }));
    await waitFor(() => expect(item('Layer 2')).toBeTruthy());
    expect(item('Layer 0').getAttribute('aria-checked')).toBe('true');
    await user.click(item('Layer 2'));
    flushSync();
    expect(engine.snapshot!.project!.pieces.map((p) => p.layer)).toEqual([2, 2]);
    expect(engine.snapshot!.undo).toBe('undo.changeLayer');
    editor.undo();
    flushSync();
    expect(engine.snapshot!.project!.pieces.map((p) => p.layer)).toEqual([0, 0]);
  });
});
