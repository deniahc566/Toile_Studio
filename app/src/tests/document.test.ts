import { describe, expect, it } from 'vitest';
import { errorText } from '../i18n/i18n.svelte.js';
import { openNodeEngine } from './wasm-node.js';

const triangle = [
  { x: 0, y: 0 },
  { x: 30, y: 0 },
  { x: 0, y: 40 },
];

describe('the project file through the wasm bridge (crates/web)', () => {
  it('save gives the .toile bytes; load opens them in another engine', () => {
    const engine = openNodeEngine();
    expect(engine.save()).toBeUndefined();
    engine.dispatch({ type: 'newProject', name: 'Untitled' });
    engine.dispatch({ type: 'renameProject', name: 'Shirt' });
    engine.dispatch({ type: 'addPiece', name: 'Piece', points: triangle });
    const bytes = engine.save()!;
    expect(bytes).toBeInstanceOf(Uint8Array);
    const file = JSON.parse(new TextDecoder().decode(bytes));
    expect(file).toMatchObject({ format: 'toile', version: 12, nextId: 5, project: { name: 'Shirt' } });

    const copy = openNodeEngine();
    const snapshot = copy.load(bytes);
    expect(snapshot.project).toEqual(engine.snapshot().project);
    expect(snapshot).toMatchObject({ revision: 1, undo: null, redo: null });
    // New IDs continue after the IDs of the file.
    expect(copy.dispatch({ type: 'addPiece', name: 'Piece', points: triangle }).project?.pieces[1].id).toBe(5);
  });

  it('a placement (ticket 14) is saved and opens again', () => {
    const engine = openNodeEngine();
    engine.dispatch({ type: 'newProject', name: 'Untitled' });
    const id = engine.dispatch({ type: 'addPiece', name: 'Piece', points: triangle }).project!.pieces[0].id;
    engine.dispatch({ type: 'placePieces', pieces: [id], point: 'torso-back' });
    const placement = { point: 'torso-back', offset: 42.5, shift: { x: 10, y: -5 }, rotation: 15, flip: true };
    expect(engine.dispatch({ type: 'setPlacement', piece: id, placement }).project?.pieces[0].placement).toEqual(placement);

    const copy = openNodeEngine();
    expect(copy.load(engine.save()!).project?.pieces[0].placement).toEqual(placement);
    expect(copy.dispatch({ type: 'unplacePieces', pieces: [id] }).project?.pieces[0].placement).toBeNull();
    expect(copy.dispatch({ type: 'undo' }).project?.pieces[0].placement).toEqual(placement);
  });

  it('a file that cannot open throws an Error with a message for the user and a detail', () => {
    const engine = openNodeEngine();
    engine.dispatch({ type: 'newProject', name: 'Untitled' });
    const before = engine.snapshot();
    const error = (() => {
      try {
        engine.load(new TextEncoder().encode('{"format":"toile","version":999}'));
      } catch (error) {
        return error as Error & { detail?: string };
      }
    })();
    expect(error).toBeInstanceOf(Error);
    expect(error).toMatchObject({ key: 'load.newerVersion', values: {} });
    expect(errorText(error, 'storage.failed')).toBe('The file is from a newer version of Toile. Update Toile, then open the file again.');
    expect(error?.detail).toBe('file version 999; this engine opens version 12 or older');
    expect(() => engine.load(new Uint8Array([1, 2, 3]))).toThrow(expect.objectContaining({ key: 'load.notToile' }));
    expect(engine.snapshot()).toEqual(before);
  });
});
