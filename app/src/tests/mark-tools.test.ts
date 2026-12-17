import { describe, expect, it } from 'vitest';
import type { Command, DraftClick, DraftSnapshot, LineClick, LineDraftSnapshot, PieceId } from '../generated/toile_web.js';
import { areaHint, drawHint, markHint } from '../pattern/hints.js';
import {
  GRAIN_NO_PIECE,
  LINE_NO_PIECE,
  LINE_OUTSIDE,
  NOTCH_NOT_ON_OUTLINE,
  type MarkCanvas,
  type MarkHost,
} from '../pattern/mark-tools.svelte.js';
import { Tools, type ToolCanvas, type ToolHost, type ToolPointer } from '../pattern/tools.svelte.js';
import { overlayButtons, press } from './fake-canvas.js';

/**
 * A canvas for the mark tools. Piece 1 is from x = 0 to x = 100; a line click at x > 100 is
 * outside; a click at x = 999 is on no piece; a click on the last point finishes. The outline
 * is at x = 0 (for notches).
 */
class FakeCanvas implements ToolCanvas, MarkCanvas {
  calls: string[] = [];
  points: number[] = [];
  /** The points that lineBack removed, for linePutBack (Rust also checks the project revision). */
  removed: number[] = [];
  grain: { piece: PieceId; x: number } | null = null;

  setSnap() {}
  pieceAt() {
    return undefined;
  }
  draft(): DraftSnapshot {
    return { pointCount: 0, canClose: false, closing: false, canPutBack: false };
  }
  draftMove() {
    return this.draft();
  }
  draftLeave() {}
  draftClick(): DraftClick {
    return 'ignored';
  }
  draftBack() {
    return false;
  }
  draftPutBack() {
    return false;
  }
  draftClear() {}
  draftCommand(): Command | null {
    return null;
  }
  lineDraft(): LineDraftSnapshot {
    return {
      pointCount: this.points.length,
      canFinish: this.points.length >= 2,
      finishing: false,
      piece: this.points.length ? 1 : null,
      canPutBack: this.removed.length > 0,
    };
  }
  lineMove(x: number) {
    this.calls.push(`line move ${x}`);
    return this.lineDraft();
  }
  lineLeave() {
    this.calls.push('line leave');
  }
  lineClick(x: number, _y: number, tolerance: number): LineClick {
    this.calls.push(`line click ${x} ${tolerance}`);
    if (x === 999 && this.points.length === 0) return 'noPiece';
    if (x > 100) return 'outside';
    if (this.points.length >= 2 && this.points[this.points.length - 1] === x) return 'finish';
    this.points.push(x);
    this.removed = [];
    return 'added';
  }
  lineBack() {
    const point = this.points.pop();
    if (point !== undefined) this.removed.push(point);
    return point !== undefined;
  }
  linePutBack() {
    const point = this.removed.pop();
    if (point !== undefined) this.points.push(point);
    return point !== undefined;
  }
  lineClear() {
    this.points = [];
    this.removed = [];
  }
  lineCommand(): Command | null {
    return this.points.length >= 2 ? { type: 'addInternalLine', piece: 1, points: this.points.map((x) => ({ x, y: 0 })) } : null;
  }
  notchCommand(x: number): Command | null {
    return x === 0 ? { type: 'addNotch', segment: 2, fraction: 0.5 } : null;
  }
  grainStart(x: number): PieceId | undefined {
    if (x > 100) return undefined;
    this.grain = { piece: 1, x };
    return 1;
  }
  grainTo(x: number): Command | null {
    const grain = this.grain;
    if (!grain || Math.abs(x - grain.x) < 2) return null;
    return { type: 'setGrainline', piece: grain.piece, angle: 90, placement: { center: { x: (x + grain.x) / 2, y: 0 }, length: Math.abs(x - grain.x) } };
  }
  grainEnd() {
    this.grain = null;
    this.calls.push('grain end');
  }
}

class FakeHost implements ToolHost, MarkHost {
  canEdit = true;
  selected: PieceId[] = [];
  marks: Command[] = [];
  edits: string[] = [];
  warnings: string[] = [];
  accept = true;
  select(pieces: PieceId[]) {
    this.selected = pieces;
  }
  addPiece() {
    return true;
  }
  addMark(command: Command) {
    if (this.accept) this.marks.push(command);
    return this.accept;
  }
  liveEdit(command: Command) {
    this.edits.push(command.type === 'setGrainline' ? `grain ${command.placement?.length}` : command.type);
    return true;
  }
  warn(message: string) {
    this.warnings.push(message);
  }
}

function setup() {
  const host = new FakeHost();
  let time = 0;
  const tools = new Tools(host, () => time, null, host);
  const canvas = new FakeCanvas();
  tools.attach(canvas, null, canvas);
  return { host, tools, canvas, wait: (ms: number) => (time += ms) };
}

const pointer = (x: number, extra: Partial<ToolPointer> = {}): ToolPointer => ({
  pointerId: 1,
  pointerType: 'mouse',
  button: 0,
  x,
  y: 0,
  shiftKey: false,
  ctrlKey: false,
  metaKey: false,
  ...extra,
});
const click = (tools: Tools, x: number, extra: Partial<ToolPointer> = {}) => {
  tools.pointerDown(pointer(x, extra));
  tools.pointerUp(pointer(x, extra));
};
const key = (k: string) => new KeyboardEvent('keydown', { key: k });

describe('Internal line tool', () => {
  it('clicks add points; Enter adds the line; a click outside says why', () => {
    const { tools, host, canvas } = setup();
    tools.setTool('line');
    click(tools, 999);
    expect(host.warnings).toEqual([LINE_NO_PIECE]);
    click(tools, 10);
    click(tools, 150);
    expect(host.warnings).toEqual([LINE_NO_PIECE, LINE_OUTSIDE]);
    click(tools, 50);
    expect(tools.line).toMatchObject({ pointCount: 2, canFinish: true });
    tools.pointerMove(pointer(60));
    expect(canvas.calls).toContain('line move 60');
    expect(tools.keydown(key('Enter'))).toBe(true);
    expect(host.marks).toEqual([
      {
        type: 'addInternalLine',
        piece: 1,
        points: [
          { x: 10, y: 0 },
          { x: 50, y: 0 },
        ],
      },
    ]);
    expect(tools.line.pointCount).toBe(0);
  });

  it('a click on the last point (a double click) finishes; Backspace and Esc edit the draft', () => {
    const { tools, host, wait } = setup();
    tools.setTool('line');
    click(tools, 10);
    click(tools, 20);
    click(tools, 30);
    expect(tools.keydown(key('Backspace'))).toBe(true);
    expect(tools.line.pointCount).toBe(2);
    click(tools, 20);
    expect(host.marks).toHaveLength(1);
    // The second click of the double click does not start a new line.
    click(tools, 20);
    expect(tools.line.pointCount).toBe(0);
    wait(1000);
    click(tools, 10);
    expect(tools.keydown(key('Escape'))).toBe(true);
    expect(tools.line.pointCount).toBe(0);
    expect(tools.keydown(key('Escape')), 'no draft: Esc is free').toBe(false);
  });

  it('a refused line stays, a tap adds a point, and another tool clears the draft', () => {
    const { tools, host } = setup();
    tools.setTool('line');
    host.accept = false;
    click(tools, 10);
    click(tools, 20);
    tools.keydown(key('Enter'));
    expect(tools.line.pointCount).toBe(2);
    const finger = { pointerType: 'touch', pointerId: 5 };
    tools.pointerDown(pointer(30, finger));
    tools.pointerUp(pointer(30, finger));
    expect(tools.line.pointCount).toBe(3);
    tools.setTool('select');
    expect(tools.line.pointCount).toBe(0);
  });

  it('without a keyboard (ticket 43): the overlay buttons, Undo removes a point and Redo puts it back', () => {
    const { tools, host, canvas } = setup();
    tools.setTool('line');
    expect(overlayButtons(tools)).toBeNull();
    click(tools, 10);
    expect(overlayButtons(tools)).toEqual(['removeLast', 'cancel']);
    click(tools, 20);
    click(tools, 30);
    expect(overlayButtons(tools)).toEqual(['removeLast', 'cancel', 'finish']);
    expect(tools.activeDraft?.undoLabel).toBe('draft.point');
    expect(tools.activeDraft?.undo()).toBe(true);
    expect(canvas.points).toEqual([10, 20]);
    expect(press(tools, 'removeLast')).toBe(true);
    expect(canvas.points).toEqual([10]);
    expect(tools.activeDraft?.redoLabel).toBe('draft.point');
    expect(tools.activeDraft?.redo()).toBe(true);
    expect(tools.activeDraft?.redo()).toBe(true);
    expect(canvas.points).toEqual([10, 20, 30]);
    expect(tools.activeDraft?.redoLabel).toBeNull();
    expect(press(tools, 'finish'), 'Add internal line').toBe(true);
    expect(host.marks).toHaveLength(1);
    expect(overlayButtons(tools)).toBeNull();
    click(tools, 10);
    press(tools, 'cancel');
    expect([overlayButtons(tools), tools.activeDraft?.undoLabel, tools.activeDraft?.redoLabel]).toEqual([null, null, null]);
  });
});

describe('Notch tool', () => {
  it('a click on an outline adds a notch; elsewhere it says why', () => {
    const { tools, host } = setup();
    tools.setTool('notch');
    click(tools, 0);
    click(tools, 50);
    expect(host.marks).toEqual([{ type: 'addNotch', segment: 2, fraction: 0.5 }]);
    expect(host.warnings).toEqual([NOTCH_NOT_ON_OUTLINE]);
  });
});

describe('Grainline tool', () => {
  it('a drag on a piece draws the grainline as one gesture', () => {
    const { tools, host, canvas } = setup();
    tools.setTool('grain');
    tools.pointerDown(pointer(10));
    tools.pointerMove(pointer(11));
    expect(host.edits, 'too short: nothing yet').toEqual([]);
    tools.pointerMove(pointer(40));
    tools.pointerMove(pointer(60));
    tools.pointerUp(pointer(60));
    expect(host.edits).toEqual(['beginGesture', 'grain 30', 'grain 50', 'commitGesture']);
    expect(canvas.calls).toContain('grain end');
  });

  it('Esc cancels the drag; a press outside a piece says why; a click does nothing', () => {
    const { tools, host } = setup();
    tools.setTool('grain');
    tools.pointerDown(pointer(10));
    tools.pointerMove(pointer(40));
    expect(tools.keydown(key('Escape'))).toBe(true);
    tools.pointerUp(pointer(40));
    expect(host.edits).toEqual(['beginGesture', 'grain 30', 'cancelGesture']);
    click(tools, 200);
    expect(host.warnings).toEqual([GRAIN_NO_PIECE]);
    click(tools, 10);
    expect(host.edits).toHaveLength(3);
  });
});

describe('Hints', () => {
  it('each mark tool has a hint', () => {
    const none: LineDraftSnapshot = { pointCount: 0, canFinish: false, finishing: false, piece: null, canPutBack: false };
    expect(markHint('line', none)).toContain('start an internal line');
    expect(markHint('line', { ...none, pointCount: 1, piece: 1 })).toContain('2 or more points');
    expect(markHint('line', { ...none, pointCount: 2, canFinish: true, piece: 1 })).toContain('Enter');
    expect(markHint('notch', none)).toContain('outline');
    expect(markHint('grain', none)).toContain('Drag');
    expect(markHint('select', none)).toBeNull();
  });

  it('without a keyboard (ticket 43) they name the buttons, not the keys', () => {
    const none: LineDraftSnapshot = { pointCount: 0, canFinish: false, finishing: false, piece: null, canPutBack: false };
    const one = { ...none, pointCount: 1, piece: 1 };
    const two = { ...none, pointCount: 2, canFinish: true, piece: 1 };
    expect(markHint('line', one, false)).toBe('Tap to add points inside the piece. A line needs 2 or more points. Select Cancel to stop.');
    expect(markHint('line', two, false)).toBe('Tap the last point or select Add internal line. Select Cancel to stop.');
    expect(markHint('line', none, false)).toBe(markHint('line', none));
    const draft: DraftSnapshot = { pointCount: 0, canClose: false, closing: false, canPutBack: false };
    expect(drawHint(draft, false)).toBe('Click or tap to add the first point of a piece.');
    expect(drawHint({ ...draft, pointCount: 2 }, false)).toBe('Tap to add points. A piece needs 3 or more points. Select Cancel to stop.');
    expect(drawHint({ ...draft, pointCount: 3, canClose: true }, false)).toBe('Tap the first point or select Close piece. Select Cancel to stop.');
    expect(drawHint({ ...draft, pointCount: 3, canClose: true })).toBe('Click the first point or use Enter to close the piece. Esc cancels.');
    expect(areaHint(false)).toBe('Drag to select the points in an area. A tap cancels.');
    expect(areaHint()).toContain('Esc');
    for (const text of [markHint('line', one, false), markHint('line', two, false), drawHint({ ...draft, pointCount: 3, canClose: true }, false), areaHint(false)]) {
      expect(text).not.toMatch(/Esc|Enter|Backspace|press/);
    }
  });
});
