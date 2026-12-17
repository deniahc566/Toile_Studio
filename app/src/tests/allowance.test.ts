// The seam allowance (ticket 07): the piece's width and a segment's own width in the inspector,
// the reason a piece has no cutting line, and the wire shapes of the commands and the snapshot.
import { afterEach, describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import { toasts } from '@toile/ui';
import PiecesPanel from '../PiecesPanel.svelte';
import PointPanel from '../PointPanel.svelte';
import { Editor } from '../editor.svelte.js';
import { EngineStore } from '../engine.svelte.js';
import { segmentAllowance } from '../allowance/allowance.js';
import { openNodeEngine } from './wasm-node.js';
import type { Engine } from '../generated/toile_web.js';

/** A 100 × 50 mm rectangle: points 2 (0, 0), 3 (100, 0), 4 (100, 50), 5 (0, 50). */
const rectangle = [
  { x: 0, y: 0 },
  { x: 100, y: 0 },
  { x: 100, y: 50 },
  { x: 0, y: 50 },
];

async function setup() {
  const engine = new EngineStore();
  await engine.load(async () => openNodeEngine());
  engine.dispatch({ type: 'newProject', name: 'Untitled' });
  engine.dispatch({ type: 'addPiece', name: 'Piece', points: rectangle });
  const editor = new Editor(() => engine);
  render(PiecesPanel, { props: { editor } });
  render(PointPanel, { props: { editor } });
  return { engine, editor, user: userEvent.setup() };
}

const piece = (engine: EngineStore) => engine.snapshot!.project!.pieces[0];
const field = (name: string) => screen.getByRole('spinbutton', { name }) as HTMLInputElement;

afterEach(() => toasts.clear());

describe('seam allowance', () => {
  it('a new piece has 10 mm; the Piece section changes it in one undo step, 0 is none', async () => {
    const { engine, editor, user } = await setup();
    expect(piece(engine).allowance).toEqual({ width: 10, segments: [], error: null });
    editor.select([1]);
    flushSync();
    expect(field('Seam allowance').value).toBe('10.0');
    await user.clear(field('Seam allowance'));
    await user.type(field('Seam allowance'), '1.5cm{Enter}');
    expect(piece(engine).allowance.width).toBe(15);
    expect(engine.snapshot?.undo).toBe('undo.changeSeamAllowance');
    await user.clear(field('Seam allowance'));
    await user.type(field('Seam allowance'), '0{Enter}');
    expect(piece(engine).allowance.width).toBe(0);
    field('Seam allowance').blur();
    expect(editor.undo()).toBe(true);
    flushSync();
    expect(piece(engine).allowance.width).toBe(15);
    expect(field('Seam allowance').value).toBe('15.0');
  });

  it('the field keeps to 0 to 100 mm', async () => {
    const { engine, editor, user } = await setup();
    editor.select([1]);
    flushSync();
    await user.clear(field('Seam allowance'));
    await user.type(field('Seam allowance'), '250{Enter}');
    expect(piece(engine).allowance.width).toBe(100);
  });

  it('a segment gets a width of its own, and "Use piece value" gives it the piece width again', async () => {
    const { engine, editor, user } = await setup();
    editor.selectEdit([], [3]);
    flushSync();
    expect(field('Segment seam allowance').value).toBe('10.0');
    expect(screen.getByText("The piece's value.")).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Use piece value' })).toBeNull();
    await user.clear(field('Segment seam allowance'));
    await user.type(field('Segment seam allowance'), '25{Enter}');
    expect(piece(engine).allowance.segments).toEqual([{ segment: 3, width: 25 }]);
    expect(engine.snapshot?.undo).toBe('undo.changeSegmentAllowance');
    expect(segmentAllowance(editor, 3)).toEqual({ piece: 1, width: 25, own: true });
    expect(segmentAllowance(editor, 2)).toEqual({ piece: 1, width: 10, own: false });

    // The piece width does not change the segment's own width.
    editor.setAllowance([1], 5);
    flushSync();
    expect(field('Segment seam allowance').value).toBe('25.0');

    await user.click(screen.getByRole('button', { name: 'Use piece value' }));
    expect(piece(engine).allowance.segments).toEqual([]);
    expect(engine.snapshot?.undo).toBe('undo.resetSegmentAllowance');
    expect(field('Segment seam allowance').value).toBe('5.0');
  });

  it('a segment of an internal line and the fold line have no allowance field', async () => {
    const { engine, editor } = await setup();
    engine.dispatch({
      type: 'addInternalLine',
      piece: 1,
      points: [
        { x: 20, y: 10 },
        { x: 20, y: 40 },
      ],
    });
    const line = piece(engine).internalLines[0];
    editor.selectEdit([], [line.segments[0].start]);
    flushSync();
    expect(screen.queryByRole('spinbutton', { name: 'Segment seam allowance' })).toBeNull();
    expect(segmentAllowance(editor, line.segments[0].start)).toBeNull();

    engine.dispatch({ type: 'setFold', segment: 5 });
    editor.selectEdit([], [5]);
    flushSync();
    expect(screen.queryByRole('spinbutton', { name: 'Segment seam allowance' })).toBeNull();
    expect(editor.setSegmentAllowance([5], 4), 'the engine refuses it').toBe(false);
  });

  it('a piece whose outline crosses itself says why it has no cutting line', async () => {
    const { engine, editor } = await setup();
    editor.movePoint(4, -50, 50);
    editor.select([1]);
    flushSync();
    const error = piece(engine).allowance.error;
    expect(error).toBe('allowance.outlineCrosses');
    expect(screen.getByRole('status').textContent).toContain('The outline crosses itself');
  });

  it('cuttingOutline gives the cutting line in mm for an export', async () => {
    const { engine } = await setup();
    // The wasm Engine itself: cuttingOutline is not part of EngineCore (the app does not use it yet).
    const core = openNodeEngine() as Engine;
    core.dispatch({ type: 'newProject', name: 'Untitled' });
    core.dispatch({ type: 'addPiece', name: 'Piece', points: rectangle });
    expect(core.cuttingOutline(1)).toEqual([
      { x: -10, y: -10 },
      { x: 110, y: -10 },
      { x: 110, y: 60 },
      { x: -10, y: 60 },
    ]);
    expect(core.cuttingOutline(99)).toBeNull();
    expect(engine.snapshot?.project?.pieces[0].allowance.width).toBe(10);
  });
});
