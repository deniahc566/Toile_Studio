import { describe, expect, it } from 'vitest';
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
    const snapshot = engine.dispatch({ type: 'newProject' });
    expect(snapshot).toEqual({
      revision: 1,
      project: { name: 'Untitled', pieceCount: 0, pieces: [] },
      undo: null,
      redo: null,
    });
    expect(engine.snapshot()).toEqual(snapshot);
  });

  it('adds, renames and deletes a piece, with undo and redo', () => {
    const engine = openNodeEngine();
    engine.dispatch({ type: 'newProject' });
    const added = engine.dispatch({ type: 'addPiece', points: square });
    expect(added.project?.pieces).toEqual([
      { id: 1, name: 'Piece 1', pointCount: 4, width: 100, height: 100, area: 10000, perimeter: 400 },
    ]);
    expect(added.undo).toBe('Add piece');
    const id = added.project!.pieces[0].id;
    expect(engine.dispatch({ type: 'renamePiece', piece: id, name: 'Front' }).project?.pieces[0].name).toBe('Front');
    expect(engine.dispatch({ type: 'deletePieces', pieces: [id] }).project?.pieceCount).toBe(0);
    expect(engine.dispatch({ type: 'undo' }).project?.pieces[0]).toMatchObject({ id, name: 'Front' });
    expect(engine.dispatch({ type: 'undo' }).project?.pieces[0].name).toBe('Piece 1');
    const redone = engine.dispatch({ type: 'redo' });
    expect(redone.project?.pieces[0].name).toBe('Front');
    expect(redone.redo).toBe('Delete piece');
  });

  it('throws an Error for an unknown command and keeps the state', () => {
    const engine = openNodeEngine();
    engine.dispatch({ type: 'newProject' });
    expect(() => engine.dispatch({ type: 'makeCoffee' } as unknown as Command)).toThrow(/cannot read the command/);
    expect(engine.snapshot().revision).toBe(1);
  });

  it('throws an Error with a message for the user for a command that the engine refuses', () => {
    const engine = openNodeEngine();
    expect(() => engine.dispatch({ type: 'addPiece', points: square })).toThrow('No project is open. Start a new project.');
    engine.dispatch({ type: 'newProject' });
    expect(() => engine.dispatch({ type: 'addPiece', points: square.slice(0, 2) })).toThrow(
      'A piece needs 3 or more points.',
    );
    expect(() => engine.dispatch({ type: 'renamePiece', piece: 42, name: 'Back' })).toThrow('Piece 42 is not in the project.');
    expect(engine.snapshot().revision).toBe(1);
  });
});
