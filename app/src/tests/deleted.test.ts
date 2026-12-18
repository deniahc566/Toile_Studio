// Ticket 62: every delete says what went, with Undo (deleted.ts, from the engine store).
import { afterEach, describe, expect, it } from 'vitest';
import { toasts } from '@toile/ui';
import { EngineStore } from '../engine.svelte.js';
import { openNodeEngine } from './wasm-node.js';

const square = [
  { x: 0, y: 0 },
  { x: 100, y: 0 },
  { x: 100, y: 100 },
  { x: 0, y: 100 },
];

async function setup() {
  const engine = new EngineStore();
  await engine.load(async () => openNodeEngine());
  engine.dispatch({ type: 'newProject', name: 'Untitled' });
  engine.dispatch({ type: 'addPiece', name: 'Piece', points: square });
  toasts.clear();
  return { engine, piece: () => engine.snapshot!.project!.pieces[0] };
}

const messages = () => toasts.items.map((item) => [item.text, item.action?.label]);

describe('the message after a delete', () => {
  afterEach(() => toasts.clear());

  it('says what went, and its Undo puts it back', async () => {
    const { engine, piece } = await setup();
    engine.dispatch({ type: 'deletePoints', points: [piece().points[3].id] });
    expect(piece().points).toHaveLength(3);
    expect(messages()).toEqual([['Toile deleted 1 point.', 'Undo']]);
    toasts.items[0].action!.run();
    expect(piece().points).toHaveLength(4);
  });

  it('its Undo does nothing after another change', async () => {
    const { engine, piece } = await setup();
    engine.dispatch({ type: 'deletePoints', points: [piece().points[3].id] });
    const undo = toasts.items[0].action!;
    engine.dispatch({ type: 'renamePiece', piece: piece().id, name: 'Front' });
    undo.run();
    expect(piece()).toMatchObject({ name: 'Front' });
    expect(piece().points).toHaveLength(3);
  });

  it('a command that is not a delete has no message', async () => {
    const { engine, piece } = await setup();
    engine.dispatch({ type: 'renamePiece', piece: piece().id, name: 'Front' });
    expect(messages()).toEqual([]);
  });
});
