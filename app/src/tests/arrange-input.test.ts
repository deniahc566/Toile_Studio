import { describe, expect, it } from 'vitest';
import type { Command, PieceId, Placement } from '../generated/toile_web.js';
import { ArrangeInput, type ArrangeCanvas, type ArrangeHost, type ArrangePointer } from '../viewport/arrange-input.js';

const placement: Placement = { point: 'torso-front', offset: 30, shift: { x: 0, y: 0 }, rotation: 0, flip: false };

/** A canvas with piece 1 at x < 100 and the point "torso-front" at (50, 50). */
class FakeCanvas implements ArrangeCanvas {
  dragged: PieceId | undefined;
  pieceAt(x: number): PieceId | undefined {
    return x < 100 ? (1 as PieceId) : undefined;
  }
  placementPointAt(x: number, y: number, tolerance: number): string | undefined {
    return Math.hypot(x - 50, y - 50) <= tolerance ? 'torso-front' : undefined;
  }
  beginPlacementDrag(piece: PieceId): boolean {
    this.dragged = piece;
    return true;
  }
  placementDragTo(x: number, y: number): Placement | null {
    return { ...placement, shift: { x, y } };
  }
  draggedPiece(): PieceId | undefined {
    return this.dragged;
  }
  endPlacementDrag(): void {
    this.dragged = undefined;
  }
}

function setup(selected: number[] = [], pointsShown = false) {
  const commands: Command[] = [];
  const hints: string[] = [];
  const state = { selected: selected as PieceId[], pointsShown };
  const host: ArrangeHost = {
    selected: () => state.selected,
    select: (pieces) => (state.selected = pieces),
    pointsShown: () => state.pointsShown,
    dispatch: (command) => (commands.push(command), true),
    tryDispatch: (command) => (commands.push(command), true),
    hint: (text) => hints.push(text),
  };
  return { input: new ArrangeInput(host), canvas: new FakeCanvas(), commands, hints, state };
}

const at = (x: number, y: number, more: Partial<ArrangePointer> = {}): ArrangePointer => ({
  pointerId: 1,
  pointerType: 'mouse',
  button: 0,
  shiftKey: false,
  modKey: false,
  x,
  y,
  ...more,
});

describe('ArrangeInput (ticket 14)', () => {
  it('a tap on a placement point puts the selected pieces there', () => {
    const { input, canvas, commands } = setup([1, 2], true);
    input.tap(canvas, at(55, 52));
    expect(commands).toEqual([{ type: 'placePieces', pieces: [1, 2], point: 'torso-front' }]);
  });

  it('a finger can be farther from the point than a mouse', () => {
    const { input, canvas, commands } = setup([1], true);
    input.tap(canvas, at(200, 50)); // not near: no command
    input.tap(canvas, at(50, 68)); // 18 px: too far for a mouse, a tap on piece 1
    expect(commands).toEqual([]);
    input.tap(canvas, at(50, 68, { pointerType: 'touch' }));
    expect(commands).toEqual([{ type: 'placePieces', pieces: [1], point: 'torso-front' }]);
  });

  it('without a selection, a tap on a point tells what to do', () => {
    const { input, canvas, commands, hints } = setup([], true);
    input.tap(canvas, at(50, 50));
    expect(commands).toEqual([]);
    expect(hints).toEqual(['Select a piece. Then tap a placement point.']);
  });

  it('a tap selects a placed piece; Shift adds or removes it; a tap on the avatar clears the selection', () => {
    const { input, canvas, state } = setup([3]);
    input.tap(canvas, at(50, 50));
    expect(state.selected).toEqual([1]);
    input.tap(canvas, at(50, 50, { shiftKey: true }));
    expect(state.selected).toEqual([]);
    input.tap(canvas, at(50, 50, { modKey: true }));
    expect(state.selected).toEqual([1]);
    input.tap(canvas, at(300, 50));
    expect(state.selected).toEqual([]);
  });

  it('while the points show, a tap next to a point keeps the selection', () => {
    const { input, canvas, state } = setup([3], true);
    input.tap(canvas, at(300, 50));
    expect(state.selected).toEqual([3]);
  });

  it('a drag on a selected placed piece is one gesture of placements', () => {
    const { input, canvas, commands } = setup([1]);
    expect(input.pointerDown(canvas, at(10, 10))).toBe(true);
    expect(input.dragging).toBe(true);
    expect(input.pointerMove(canvas, { pointerId: 2, x: 20, y: 20 })).toBe(false); // another pointer
    expect(input.pointerMove(canvas, { pointerId: 1, x: 20, y: 30 })).toBe(true);
    expect(input.pointerUp(canvas, { pointerId: 1 })).toBe(true);
    expect(input.dragging).toBe(false);
    expect(canvas.dragged).toBeUndefined();
    expect(commands).toEqual([
      { type: 'beginGesture' },
      { type: 'setPlacement', piece: 1, placement: { ...placement, shift: { x: 20, y: 30 } } },
      { type: 'commitGesture' },
    ]);
  });

  it('a drag on a piece that is not selected, or with Shift, or on a shown point, is not a placement drag', () => {
    const { input, canvas, state } = setup([]);
    expect(input.pointerDown(canvas, at(10, 10))).toBe(false);
    state.selected = [1 as PieceId];
    expect(input.pointerDown(canvas, at(10, 10, { shiftKey: true }))).toBe(false);
    expect(input.pointerDown(canvas, at(10, 10, { button: 2 }))).toBe(false);
    state.pointsShown = true;
    expect(input.pointerDown(canvas, at(50, 50))).toBe(false);
    expect(input.pointerDown(canvas, at(10, 10))).toBe(true);
  });

  it('a cancelled drag puts the piece back', () => {
    const { input, canvas, commands } = setup([1]);
    input.pointerDown(canvas, at(10, 10));
    input.pointerMove(canvas, { pointerId: 1, x: 20, y: 30 });
    input.cancel(canvas);
    expect(commands.at(-1)).toEqual({ type: 'cancelGesture' });
    expect(input.dragging).toBe(false);
    input.pointerDown(canvas, at(10, 10));
    expect(input.pointerUp(canvas, { pointerId: 1 }, true)).toBe(true);
    expect(commands.at(-1)).toEqual({ type: 'cancelGesture' });
  });
});
