import { describe, expect, it } from 'vitest';
import type { Command, DraftClick, DraftSnapshot, PieceId } from '../generated/toile_web.js';
import { TAP_SLOP, TAP_TIME, Tools, hitTolerance, type ToolCanvas, type ToolHost, type ToolPointer } from '../pattern/tools.svelte.js';
import { overlayButtons, press } from './fake-canvas.js';

/** A canvas that records the calls. Each click adds a point; a click at x = 0 with 3 points closes. */
class FakeCanvas implements ToolCanvas {
  calls: string[] = [];
  points: { x: number; y: number }[] = [];
  /** The points that draftBack removed, for draftPutBack (Rust also checks the project revision). */
  removed: { x: number; y: number }[] = [];
  snap = true;
  /** The piece at each x (CSS px), for pieceAt. */
  piecesAt = new Map<number, PieceId>();

  setSnap(on: boolean) {
    this.snap = on;
  }
  pieceAt(x: number, _y: number, tolerance: number) {
    this.calls.push(`pieceAt ${x} ${tolerance}`);
    return this.piecesAt.get(x);
  }
  draft(): DraftSnapshot {
    return { pointCount: this.points.length, canClose: this.points.length >= 3, closing: false, canPutBack: this.removed.length > 0 };
  }
  draftMove(x: number, y: number, tolerance: number) {
    this.calls.push(`move ${x} ${y} ${tolerance}`);
    return this.draft();
  }
  draftLeave() {
    this.calls.push('leave');
  }
  draftClick(x: number, y: number, tolerance: number): DraftClick {
    this.calls.push(`click ${x} ${y} ${tolerance}`);
    if (x === 0 && this.points.length >= 3) return 'close';
    this.points.push({ x, y });
    this.removed = [];
    return 'added';
  }
  draftBack() {
    const point = this.points.pop();
    if (point) this.removed.push(point);
    return point !== undefined;
  }
  draftPutBack() {
    const point = this.removed.pop();
    if (point) this.points.push(point);
    return point !== undefined;
  }
  draftClear() {
    this.points = [];
    this.removed = [];
  }
  draftCommand(): Command | null {
    return this.points.length >= 3 ? { type: 'addPiece', name: 'Piece', points: this.points } : null;
  }
}

class FakeHost implements ToolHost {
  canEdit = true;
  selected: PieceId[] = [];
  added: Command[] = [];
  accept = true;
  select(pieces: PieceId[]) {
    this.selected = pieces;
  }
  addPiece(command: Command) {
    if (this.accept) this.added.push(command);
    return this.accept;
  }
}

function setup() {
  const host = new FakeHost();
  let time = 0;
  const tools = new Tools(host, () => time);
  const canvas = new FakeCanvas();
  tools.attach(canvas);
  let frames = 0;
  tools.onchange = () => frames++;
  return {
    host,
    tools,
    canvas,
    frames: () => frames,
    wait: (ms: number) => (time += ms),
  };
}

const mouse = (x: number, y: number, extra: Partial<ToolPointer> = {}): ToolPointer => ({
  pointerId: 1,
  pointerType: 'mouse',
  button: 0,
  x,
  y,
  shiftKey: false,
  ctrlKey: false,
  metaKey: false,
  ...extra,
});
const touch = (id: number, x: number, y: number) => mouse(x, y, { pointerId: id, pointerType: 'touch' });
const key = (k: string, init: KeyboardEventInit = {}) => new KeyboardEvent('keydown', { key: k, ...init });

describe('Draw tool', () => {
  it('a click adds a point; a click on the first point closes and adds the piece', () => {
    const { tools, canvas, host, frames } = setup();
    tools.setTool('draw');
    expect(tools.pointerDown(mouse(10, 10))).toBe(true);
    tools.pointerDown(mouse(50, 10));
    tools.pointerDown(mouse(50, 40));
    expect(tools.draft).toEqual({ pointCount: 3, canClose: true, closing: false, canPutBack: false });
    expect(tools.pointerDown(mouse(0, 0))).toBe(true);
    expect(host.added).toEqual([{ type: 'addPiece', name: 'Piece', points: [{ x: 10, y: 10 }, { x: 50, y: 10 }, { x: 50, y: 40 }] }]);
    expect(tools.draft.pointCount).toBe(0);
    expect(canvas.calls).toContain(`click 10 10 ${hitTolerance('mouse')}`);
    expect(frames()).toBeGreaterThan(0);
  });

  it('keeps the outline when the engine refuses the piece', () => {
    const { tools, host } = setup();
    tools.setTool('draw');
    for (const x of [10, 50, 90]) tools.pointerDown(mouse(x, 10));
    host.accept = false;
    tools.pointerDown(mouse(0, 0));
    expect(tools.draft.pointCount).toBe(3);
    host.accept = true;
    expect(tools.close()).toBe(true);
    expect(tools.draft.pointCount).toBe(0);
  });

  it('Enter closes, Backspace removes the last point, Esc cancels', () => {
    const { tools, host } = setup();
    tools.setTool('draw');
    expect(tools.keydown(key('Enter')), 'no outline: the key is free').toBe(false);
    tools.pointerDown(mouse(10, 10));
    tools.pointerDown(mouse(50, 10));
    expect(tools.keydown(key('Enter'))).toBe(true);
    expect(host.added).toEqual([]);
    expect(tools.keydown(key('Backspace'))).toBe(true);
    expect(tools.draft.pointCount).toBe(1);
    expect(tools.keydown(key('Escape'))).toBe(true);
    expect(tools.draft.pointCount).toBe(0);
    for (const x of [10, 50, 90]) tools.pointerDown(mouse(x, 10));
    expect(tools.keydown(key('z', { ctrlKey: true })), 'Ctrl+Z goes to the editor').toBe(false);
    expect(tools.keydown(key('Enter'))).toBe(true);
    expect(host.added).toHaveLength(1);
  });

  it('the mouse moves the rubber band; leaving the canvas hides it', () => {
    const { tools, canvas } = setup();
    tools.pointerMove(mouse(5, 6));
    expect(canvas.calls, 'not with the Select tool').toEqual([]);
    tools.setTool('draw');
    tools.pointerMove(mouse(5, 6));
    tools.pointerMove(mouse(7, 8), true);
    tools.pointerLeave(mouse(7, 8));
    expect(canvas.calls).toEqual(['leave', 'move 5 6 6', 'leave']);
  });

  it('does nothing without a project', () => {
    const { tools, canvas, host } = setup();
    host.canEdit = false;
    tools.setTool('draw');
    tools.pointerDown(mouse(10, 10));
    tools.pointerMove(mouse(10, 10));
    expect(canvas.points).toEqual([]);
    expect(canvas.calls).toEqual(['leave']);
  });

  it('another tool cancels the outline', () => {
    const { tools, canvas } = setup();
    tools.setTool('draw');
    tools.pointerDown(mouse(10, 10));
    tools.setTool('select');
    expect(canvas.points).toEqual([]);
    expect(tools.draft.pointCount).toBe(0);
  });

  it('only the primary button of the mouse and the pen draws', () => {
    const { tools, canvas } = setup();
    tools.setTool('draw');
    expect(tools.pointerDown(mouse(10, 10, { button: 2 }))).toBe(false);
    expect(tools.pointerDown(mouse(10, 10, { pointerType: 'pen' }))).toBe(true);
    expect(canvas.calls.at(-1)).toBe(`click 10 10 ${hitTolerance('pen')}`);
  });
});

describe('taps', () => {
  it('a short tap without movement is a click', () => {
    const { tools, canvas, wait } = setup();
    tools.setTool('draw');
    expect(tools.pointerDown(touch(5, 100, 100)), 'navigation keeps the finger').toBe(false);
    tools.pointerMove(touch(5, 103, 102), true);
    wait(100);
    tools.pointerUp(touch(5, 103, 102));
    expect(canvas.points).toEqual([{ x: 103, y: 102 }]);
    expect(canvas.calls.at(-1)).toBe(`click 103 102 ${hitTolerance('touch')}`);
  });

  it('a drag, a long press or a second finger is not a tap', () => {
    const { tools, canvas, wait } = setup();
    tools.setTool('draw');
    // Drag (pan).
    tools.pointerDown(touch(1, 100, 100));
    tools.pointerMove(touch(1, 100 + TAP_SLOP + 1, 100), true);
    tools.pointerMove(touch(1, 100, 100), true);
    tools.pointerUp(touch(1, 100, 100));
    // Long press (context menu).
    tools.pointerDown(touch(2, 100, 100));
    wait(TAP_TIME + 1);
    tools.pointerUp(touch(2, 100, 100));
    // Pinch: two fingers.
    tools.pointerDown(touch(3, 100, 100));
    tools.pointerDown(touch(4, 200, 100));
    tools.pointerUp(touch(4, 200, 100));
    tools.pointerUp(touch(3, 100, 100));
    // Cancelled by the browser.
    tools.pointerDown(touch(5, 100, 100));
    tools.pointerCancel(touch(5, 100, 100));
    tools.pointerUp(touch(5, 100, 100));
    expect(canvas.points).toEqual([]);
    // After all that, a tap works.
    tools.pointerDown(touch(6, 10, 10));
    tools.pointerUp(touch(6, 10, 10));
    expect(canvas.points).toEqual([{ x: 10, y: 10 }]);
  });
});

describe('Select tool', () => {
  it('a click selects the piece under the pointer; Ctrl toggles, Shift adds; a click on nothing clears', () => {
    const { tools, canvas, host } = setup();
    canvas.piecesAt.set(10, 1).set(20, 2);
    tools.pointerDown(mouse(10, 0));
    expect(host.selected).toEqual([1]);
    tools.pointerDown(mouse(20, 0, { shiftKey: true }));
    expect(host.selected).toEqual([1, 2]);
    tools.pointerDown(mouse(10, 0, { ctrlKey: true }));
    expect(host.selected).toEqual([2]);
    tools.pointerDown(mouse(99, 0, { metaKey: true }));
    expect(host.selected, 'Cmd on nothing keeps the selection').toEqual([2]);
    tools.pointerDown(mouse(99, 0));
    expect(host.selected).toEqual([]);
  });

  it('a tap selects; the context menu selects the piece under it', () => {
    const { tools, canvas, host } = setup();
    canvas.piecesAt.set(10, 1).set(20, 2);
    tools.pointerDown(touch(1, 10, 0));
    tools.pointerUp(touch(1, 10, 0));
    expect(host.selected).toEqual([1]);
    host.selected = [1, 2];
    tools.contextMenu(20, 0);
    expect(host.selected, 'a selected piece keeps the selection').toEqual([1, 2]);
    host.selected = [1];
    tools.contextMenu(20, 0);
    expect(host.selected).toEqual([2]);
    tools.contextMenu(99, 0);
    expect(host.selected).toEqual([]);
  });
});

describe('snap', () => {
  it('goes to the canvas when it changes and when a canvas attaches', () => {
    const { tools, canvas } = setup();
    expect(canvas.snap).toBe(true);
    tools.setSnap(false);
    expect(canvas.snap).toBe(false);
    const other = new FakeCanvas();
    tools.attach(other);
    expect(other.snap).toBe(false);
  });
});

describe('a draft without a keyboard (ticket 43)', () => {
  it('the overlay buttons: none without points; Remove last point and Cancel; Close piece with 3 points', () => {
    const { tools, canvas, host } = setup();
    tools.setTool('draw');
    expect(overlayButtons(tools)).toBeNull();
    tools.pointerDown(touch(1, 10, 10));
    tools.pointerUp(touch(1, 10, 10));
    expect(overlayButtons(tools)).toEqual(['removeLast', 'cancel']);
    for (const x of [50, 90]) tools.pointerDown(mouse(x, 10));
    expect(overlayButtons(tools)).toEqual(['removeLast', 'cancel', 'finish']);
    expect(tools.activeDraft?.actions.map((a) => [a.label, a.keys, a.shortcut])).toEqual([
      ['draft.removeLast', ['Backspace', 'Delete'], 'Del'],
      ['common.cancel', ['Escape'], 'Esc'],
      ['draft.closePiece', ['Enter'], 'Enter'],
    ]);
    expect(press(tools, 'removeLast')).toBe(true);
    expect(canvas.points).toHaveLength(2);
    expect(press(tools, 'finish'), 'Close piece with 2 points: no button').toBe(false);
    expect(tools.keydown(key('Enter')), 'Enter with 2 points: used, nothing happens').toBe(true);
    expect(host.added).toEqual([]);
    tools.pointerDown(mouse(90, 40));
    expect(press(tools, 'finish')).toBe(true);
    expect(host.added).toHaveLength(1);
    expect(overlayButtons(tools), 'the piece is made: no draft').toBeNull();
    tools.pointerDown(mouse(10, 10));
    expect(press(tools, 'cancel')).toBe(true);
    expect(overlayButtons(tools)).toBeNull();
    tools.pointerDown(mouse(10, 10));
    tools.setTool('select');
    expect(tools.activeDraft, 'another tool cancels the draft; Select has none').toBeNull();
  });

  it('a hover keeps the snapshot; refresh reads the draft only while Redo can put a point back', () => {
    const { tools, canvas } = setup();
    tools.setTool('draw');
    tools.pointerDown(mouse(10, 10));
    const before = tools.draft;
    const draft = tools.activeDraft;
    tools.pointerMove(mouse(20, 20));
    tools.pointerMove(mouse(30, 20));
    expect(tools.draft, 'the same values: the same object').toBe(before);
    expect(tools.activeDraft, 'and the same draft object').toBe(draft);
    let reads = 0;
    const read = canvas.draft.bind(canvas);
    canvas.draft = () => (reads++, read());
    tools.refresh();
    expect(reads, 'nothing to put back: no read').toBe(0);
    tools.activeDraft?.undo();
    reads = 0;
    tools.refresh();
    expect(reads, 'Redo can put a point back: one read').toBe(1);
    tools.setTool('select');
    reads = 0;
    tools.refresh();
    expect(reads, 'not the active tool').toBe(0);
  });

  it('Undo removes the last point, one a press; Redo puts it back until a new point', () => {
    const { tools, canvas } = setup();
    tools.setTool('draw');
    const labels = () => [tools.activeDraft?.undoLabel, tools.activeDraft?.redoLabel];
    expect(labels()).toEqual([null, null]);
    for (const x of [10, 50, 90]) tools.pointerDown(mouse(x, 10));
    expect(labels()).toEqual(['draft.point', null]);
    expect(tools.activeDraft?.undo()).toBe(true);
    expect(tools.activeDraft?.undo()).toBe(true);
    expect(canvas.points.map((p) => p.x)).toEqual([10]);
    expect(labels()).toEqual(['draft.point', 'draft.point']);
    expect(tools.activeDraft?.redo()).toBe(true);
    expect(canvas.points.map((p) => p.x)).toEqual([10, 50]);
    // Backspace (and Remove last point) is the same step.
    expect(tools.keydown(key('Backspace'))).toBe(true);
    expect(labels()[1]).toBe('draft.point');
    // A new point: nothing to put back.
    tools.pointerDown(mouse(70, 70));
    expect(labels()[1]).toBeNull();
    expect(tools.activeDraft?.redo()).toBe(false);
    tools.activeDraft?.undo();
    tools.activeDraft?.undo();
    expect(tools.draft.pointCount).toBe(0);
    expect(labels(), 'no points: Undo is for the commands').toEqual([null, 'draft.point']);
    // Esc ends the draft: nothing to put back.
    tools.pointerDown(mouse(10, 10));
    tools.keydown(key('Escape'));
    expect(labels()).toEqual([null, null]);
  });
});
