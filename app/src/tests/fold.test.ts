// The fold line of a symmetric piece (ticket 09): the inspector switch and Unfold, the engine's
// full sizes, and the message when an edit removes a fold line.
import { afterEach, describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import { toasts } from '@toile/ui';
import PiecesPanel from '../PiecesPanel.svelte';
import PointPanel from '../PointPanel.svelte';
import { Editor } from '../editor.svelte.js';
import { EngineStore } from '../engine.svelte.js';
import { removedFoldsMessage, segmentFold } from '../fold/fold.js';
import type { Command, Snapshot } from '../generated/toile_web.js';
import { openNodeEngine } from './wasm-node.js';

/** The right half of a 200 × 100 mm piece: points 2 (0, 0), 3 (100, 0), 4 (100, 100), 5 (0, 100). Segment 5 (x = 0) is the centre line. */
const half = [
  { x: 0, y: 0 },
  { x: 100, y: 0 },
  { x: 100, y: 100 },
  { x: 0, y: 100 },
];

async function setup() {
  const engine = new EngineStore();
  await engine.load(async () => openNodeEngine());
  engine.dispatch({ type: 'newProject', name: 'Untitled' });
  engine.dispatch({ type: 'addPiece', name: 'Piece', points: half });
  const editor = new Editor(() => engine);
  render(PointPanel, { props: { editor } });
  render(PiecesPanel, { props: { editor } });
  return { engine, editor, user: userEvent.setup() };
}

const piece = (engine: EngineStore) => engine.snapshot!.project!.pieces[0];
const foldSwitch = () => screen.getByRole('switch', { name: 'Fold line' });
const messages = () => toasts.items.map((t) => t.text);

afterEach(() => toasts.clear());

describe('fold line', () => {
  it('the switch makes a straight segment the fold line: the piece is mirrored, its sizes are the full piece', async () => {
    const { engine, editor, user } = await setup();
    editor.selectEdit([], [5]);
    flushSync();
    expect(foldSwitch().getAttribute('aria-checked')).toBe('false');
    await user.click(foldSwitch());
    expect(piece(engine).fold).toBe(5);
    expect(engine.snapshot?.undo).toBe('undo.setFoldLine');
    expect(foldSwitch().getAttribute('aria-checked')).toBe('true');
    expect([piece(engine).width, piece(engine).area, piece(engine).perimeter]).toEqual([200, 20000, 600]);
    expect(piece(engine).points, 'the drawn half').toHaveLength(4);
    expect(screen.getByTestId('piece-area').textContent).toContain('200');
    expect(screen.getByText('Mirrored on its fold line.')).toBeTruthy();

    // Off again: only the half.
    await user.click(foldSwitch());
    expect(piece(engine).fold).toBeNull();
    expect(engine.snapshot?.undo).toBe('undo.clearFoldLine');
    expect(piece(engine).area).toBe(10000);
  });

  it('a curve cannot be a fold line, and a curve on the fold line removes it with a message', async () => {
    const { engine, editor, user } = await setup();
    editor.convertSegment(3, 'cubic');
    editor.selectEdit([], [3]);
    flushSync();
    expect(foldSwitch().hasAttribute('disabled') || foldSwitch().getAttribute('data-disabled') !== null).toBe(true);
    expect(screen.getByText('Only a straight segment can be a fold line.')).toBeTruthy();
    expect(segmentFold(editor, 3)).toEqual({ on: false, straight: false });

    editor.setFold(5, true);
    expect(piece(engine).fold).toBe(5);
    editor.selectEdit([], [5]);
    flushSync();
    await user.click(screen.getByRole('radio', { name: 'Curve' }));
    expect(piece(engine).fold).toBeNull();
    expect(messages()).toEqual(['Toile removed the fold line. A fold line must be a straight segment.']);
    // Undo puts the fold back (one step), with no message.
    toasts.clear();
    editor.undo();
    expect(piece(engine).fold).toBe(5);
    expect(messages()).toEqual([]);
  });

  it('Unfold makes a normal piece with the full outline, one undo step', async () => {
    const { engine, editor, user } = await setup();
    editor.setFold(5, true);
    editor.select([1]);
    flushSync();
    await user.click(screen.getByRole('button', { name: 'Unfold' }));
    expect(piece(engine).fold).toBeNull();
    expect(piece(engine).pointCount).toBe(6);
    expect(piece(engine).area).toBe(20000);
    expect(engine.snapshot?.undo).toBe('undo.unfold');
    expect(screen.queryByRole('button', { name: 'Unfold' })).toBeNull();
    editor.undo();
    expect(piece(engine).fold).toBe(5);
    expect(piece(engine).pointCount).toBe(4);
  });

  it('a segment of an internal line has no fold switch', async () => {
    const { engine, editor } = await setup();
    engine.dispatch({ type: 'addInternalLine', piece: 1, points: [{ x: 20, y: 20 }, { x: 60, y: 60 }] });
    const line = piece(engine).internalLines[0].segments[0].start;
    expect(segmentFold(editor, line)).toBeNull();
    editor.selectEdit([], [line]);
    flushSync();
    expect(screen.queryByRole('switch', { name: 'Fold line' })).toBeNull();
  });

  it('the removed fold message counts the folded pieces that lost their fold line', () => {
    const snapshot = (folds: (number | null)[]): Snapshot =>
      ({
        revision: 1,
        undo: null,
        redo: null,
        project: { name: 'P', pieceCount: folds.length, seams: [], pieces: folds.map((fold, i) => ({ id: i + 1, fold })) },
      }) as unknown as Snapshot;
    const move: Command = { type: 'deletePoints', points: [2] };
    expect(removedFoldsMessage(move, snapshot([5, 9]), snapshot([5, 9]))).toBeNull();
    expect(removedFoldsMessage(move, snapshot([5, 9]), snapshot([null, null]))).toBe(
      'Toile removed 2 fold lines. A fold line must be a straight segment.',
    );
    expect(removedFoldsMessage(move, snapshot([5]), snapshot([])), 'a deleted piece').toBeNull();
    expect(removedFoldsMessage({ type: 'clearFold', piece: 1 }, snapshot([5]), snapshot([null]))).toBeNull();
    expect(removedFoldsMessage({ type: 'undo' }, snapshot([5]), snapshot([null]))).toBeNull();
  });
});
