import { afterEach, describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import { toasts } from '@toile/ui';
import PlacementPanel from '../PlacementPanel.svelte';
import { Editor } from '../editor.svelte.js';
import { EngineStore } from '../engine.svelte.js';
import { openNodeEngine } from './wasm-node.js';

const square = (x: number) => [
  { x, y: 0 },
  { x: x + 100, y: 0 },
  { x: x + 100, y: 100 },
  { x, y: 100 },
];

/** Two pieces: 1 "Sleeve" and 6. */
async function setup() {
  const engine = new EngineStore();
  await engine.load(async () => openNodeEngine());
  engine.dispatch({ type: 'newProject', name: 'Untitled' });
  engine.dispatch({ type: 'addPiece', name: 'Piece', points: square(0) });
  engine.dispatch({ type: 'renamePiece', piece: 1, name: 'Sleeve' });
  engine.dispatch({ type: 'addPiece', name: 'Piece', points: square(200) });
  const editor = new Editor(() => engine);
  render(PlacementPanel, { props: { editor, engine } });
  return { engine, editor, user: userEvent.setup() };
}

const placement = (engine: EngineStore, index = 0) => engine.snapshot!.project!.pieces[index].placement;

afterEach(() => toasts.clear());

describe('PlacementPanel (ticket 14)', () => {
  it('places the selected piece at the point for its name, changes it, and removes it', async () => {
    const { engine, editor, user } = await setup();
    expect(screen.queryByRole('button', { name: 'Place on avatar' })).toBeNull();
    editor.select([1]);
    flushSync();
    expect(screen.getByText('Not on the avatar')).toBeTruthy();
    expect(screen.queryByRole('spinbutton', { name: 'Offset from the body' })).toBeNull();

    await user.click(screen.getByRole('button', { name: 'Place on avatar' }));
    expect(placement(engine)).toEqual({ point: 'arm-left', offset: 30, shift: { x: 0, y: 0 }, rotation: 0, flip: false });
    expect(engine.snapshot?.undo).toBe('undo.placePiece');
    expect(screen.getByText('Left arm')).toBeTruthy();

    const offset = screen.getByRole('spinbutton', { name: 'Offset from the body' }) as HTMLInputElement;
    expect(offset.value).toBe('30.0');
    await user.clear(offset);
    await user.type(offset, '45{Enter}');
    expect(placement(engine)?.offset).toBe(45);
    expect(engine.snapshot?.undo).toBe('undo.changePlacement');

    const rotation = screen.getByRole('spinbutton', { name: 'Rotation on the avatar' }) as HTMLInputElement;
    await user.clear(rotation);
    await user.type(rotation, '90{Enter}');
    expect(placement(engine)?.rotation).toBe(90);

    await user.click(screen.getByRole('switch', { name: 'Mirror the piece' }));
    expect(placement(engine)?.flip).toBe(true);

    await user.click(screen.getByRole('button', { name: 'Remove from avatar' }));
    expect(placement(engine)).toBeNull();
    expect(engine.snapshot?.undo).toBe('undo.removeFromAvatar');
    expect(screen.getByRole('button', { name: 'Place on avatar' })).toBeTruthy();
  });

  it('with two pieces, Place on avatar places only the pieces that are not on the avatar', async () => {
    const { engine, editor, user } = await setup();
    engine.dispatch({ type: 'placePieces', pieces: [1], point: 'arm-right' });
    editor.select([1, 6]);
    flushSync();
    expect(screen.getByText('1 of 2 pieces are on the avatar.')).toBeTruthy();
    expect(screen.queryByRole('spinbutton', { name: 'Offset from the body' })).toBeNull();
    await user.click(screen.getByRole('button', { name: 'Place on avatar' }));
    expect(placement(engine, 0)?.point).toBe('arm-right');
    expect(placement(engine, 1)?.point).toBe('torso-front');
    expect(screen.getByText('Different points')).toBeTruthy();
    await user.click(screen.getByRole('button', { name: 'Remove from avatar' }));
    expect([placement(engine, 0), placement(engine, 1)]).toEqual([null, null]);
  });
});

describe('The layer in the placement section (ticket 46)', () => {
  it('puts the selected pieces on a layer, one undo step, within 0 to 9', async () => {
    const { engine, editor, user } = await setup();
    editor.select([1, 6]);
    flushSync();
    const field = screen.getByRole('spinbutton', { name: 'Layer of the piece in the cloth' }) as HTMLInputElement;
    expect(field.value).toBe('0');
    await user.clear(field);
    await user.type(field, '2{Enter}');
    expect(engine.snapshot!.project!.pieces.map((p) => p.layer)).toEqual([2, 2]);
    expect(engine.snapshot?.undo).toBe('undo.changeLayer');
    // Above the highest layer: the field keeps it in the range.
    await user.clear(field);
    await user.type(field, '14{Enter}');
    expect(engine.snapshot!.project!.pieces.map((p) => p.layer)).toEqual([9, 9]);
    (document.activeElement as HTMLElement).blur();
    editor.undo();
    flushSync();
    expect(engine.snapshot!.project!.pieces.map((p) => p.layer)).toEqual([2, 2]);
  });
});
