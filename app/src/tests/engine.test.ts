import { describe, expect, it } from 'vitest';
import { errorText } from '../i18n/i18n.svelte.js';
import type { Command } from '../engine.svelte.js';
import { openNodeEngine } from './wasm-node.js';

const square = [
  { x: 0, y: 0 },
  { x: 100, y: 0 },
  { x: 100, y: 100 },
  { x: 0, y: 100 },
];

describe('the wasm engine bridge (crates/web)', () => {
  it('starts with no project', () => {
    expect(openNodeEngine().snapshot()).toEqual({ revision: 0, project: null, undo: null, redo: null });
  });

  it('gives an empty project for newProject', () => {
    const engine = openNodeEngine();
    const snapshot = engine.dispatch({ type: 'newProject', name: 'Untitled' });
    expect(snapshot).toEqual({
      revision: 1,
      project: { name: 'Untitled', pieceCount: 0, pieces: [], seams: [], fabrics: [], mannequin: { kind: 'female', height: 175, bust: 88, waist: 70, hip: 96, neck: 39.4, shoulder: 35.6, backLength: 44.5, armLength: 59.1, underBust: 75.9, upperArm: 26.1, thigh: 50.8, crotchHeight: 70.6 }, clothCollision: false, designs: [], outfit: [], bodies: [], images: [], imageBytes: 0, prints: [], logos: [], colorways: [], trims: [] },
      undo: null,
      redo: null,
    });
    expect(engine.snapshot()).toEqual(snapshot);
  });

  it('adds, renames and deletes a piece, with undo and redo', () => {
    const engine = openNodeEngine();
    engine.dispatch({ type: 'newProject', name: 'Untitled' });
    const added = engine.dispatch({ type: 'addPiece', name: 'Piece', points: square });
    expect(added.project?.pieces).toMatchObject([
      { id: 1, name: 'Piece 1', pointCount: 4, width: 100, height: 100, area: 10000, perimeter: 400 },
    ]);
    expect(added.project?.pieces[0].points).toEqual([
      { id: 2, x: 0, y: 0 },
      { id: 3, x: 100, y: 0 },
      { id: 4, x: 100, y: 100 },
      { id: 5, x: 0, y: 100 },
    ]);
    expect(added.project?.pieces[0].segments[0]).toEqual({
      start: 2,
      end: 3,
      kind: 'line',
      ctrl1: null,
      ctrl2: null,
      length: 100,
    });
    expect(added.undo).toBe('undo.addPiece');
    const id = added.project!.pieces[0].id;
    expect(engine.dispatch({ type: 'renamePiece', piece: id, name: 'Front' }).project?.pieces[0].name).toBe('Front');
    expect(engine.dispatch({ type: 'deletePieces', pieces: [id] }).project?.pieceCount).toBe(0);
    expect(engine.dispatch({ type: 'undo' }).project?.pieces[0]).toMatchObject({ id, name: 'Front' });
    expect(engine.dispatch({ type: 'undo' }).project?.pieces[0].name).toBe('Piece 1');
    const redone = engine.dispatch({ type: 'redo' });
    expect(redone.project?.pieces[0].name).toBe('Front');
    expect(redone.redo).toBe('undo.deletePiece');
  });

  it('edits points and curves, and records a whole gesture as one undo step', () => {
    const engine = openNodeEngine();
    engine.dispatch({ type: 'newProject', name: 'Untitled' });
    engine.dispatch({ type: 'addPiece', name: 'Piece', points: square });
    engine.dispatch({ type: 'beginGesture' });
    engine.dispatch({ type: 'movePoints', points: [3], delta: { x: 10, y: 0 } });
    engine.dispatch({ type: 'movePoints', points: [3], delta: { x: 10, y: 5 } });
    const moved = engine.dispatch({ type: 'commitGesture' });
    expect(moved.project?.pieces[0].points[1]).toEqual({ id: 3, x: 120, y: 5 });
    expect(moved.undo).toBe('undo.movePoint');
    expect(engine.dispatch({ type: 'undo' }).project?.pieces[0].points[1]).toEqual({ id: 3, x: 100, y: 0 });
    expect(engine.snapshot().undo).toBe('undo.addPiece');

    const curve = engine.dispatch({ type: 'convertSegment', segment: 2, kind: 'cubic' });
    const first = curve.project?.pieces[0].segments[0];
    expect(first?.kind).toBe('cubic');
    expect(first?.ctrl1?.x).toBeCloseTo(100 / 3, 9);
    expect(first?.ctrl2?.x).toBeCloseTo(200 / 3, 9);
    const inserted = engine.dispatch({ type: 'insertPoint', segment: 2, t: 0.5 });
    expect(inserted.project?.pieces[0].pointCount).toBe(5);
    expect(inserted.project?.pieces[0].points[1]).toMatchObject({ x: 50, y: 0 });
    const resized = engine.dispatch({ type: 'setSegmentLength', segment: 4, length: 150 });
    expect(resized.project?.pieces[0].segments.find((s) => s.start === 4)?.length).toBeCloseTo(150, 9);
    expect(refusal(() => engine.dispatch({ type: 'deletePoints', points: [2, 3, 4] }))).toBe(
      'A piece needs 3 or more points. Delete fewer points, or delete the piece.',
    );
  });

  it('throws an Error for an unknown command and keeps the state', () => {
    const engine = openNodeEngine();
    engine.dispatch({ type: 'newProject', name: 'Untitled' });
    expect(() => engine.dispatch({ type: 'makeCoffee' } as unknown as Command)).toThrow(/cannot read the command/);
    expect(engine.snapshot().revision).toBe(1);
  });

  it('throws an Error with a message for the user (a key and values, ticket 39) for a command that the engine refuses', () => {
    const engine = openNodeEngine();
    expect(refusal(() => engine.dispatch({ type: 'addPiece', name: 'Piece', points: square }))).toBe('No project is open. Start a new project.');
    engine.dispatch({ type: 'newProject', name: 'Untitled' });
    expect(refusal(() => engine.dispatch({ type: 'addPiece', name: 'Piece', points: square.slice(0, 2) }))).toBe(
      'A piece needs 3 or more points.',
    );
    expect(() => engine.dispatch({ type: 'renamePiece', piece: 42, name: 'Back' })).toThrow(
      expect.objectContaining({ key: 'error.pieceNotFound', values: { piece: 42 }, message: 'error.pieceNotFound { piece: 42 }' }),
    );
    expect(refusal(() => engine.dispatch({ type: 'renamePiece', piece: 42, name: 'Back' }))).toBe('Piece 42 is not in the project.');
    expect(engine.snapshot().revision).toBe(1);
  });
});

/** The message for the user of the error that `run` throws (ticket 39: the engine gives a key and values). */
function refusal(run: () => unknown): string | null {
  try {
    run();
  } catch (error) {
    return errorText(error, 'engine.refused');
  }
  return null;
}
