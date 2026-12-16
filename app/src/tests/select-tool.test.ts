import { describe, expect, it } from 'vitest';
import type { Command, DraftClick, DraftSnapshot, EditHit, HandleEnd, NotchId, PieceId, PointId } from '../generated/toile_web.js';
import type { EditCanvas, EditHost } from '../pattern/select-tool.js';
import { DOUBLE_CLICK_TIME } from '../pattern/select-tool.js';
import { Tools, type ToolCanvas, type ToolPointer } from '../pattern/tools.svelte.js';

/** A canvas with point 2 at x = 10, segment 3 at x = 50, a handle at x = 70, piece 1 at x = 90, notch 7 at x = 110. */
class FakeCanvas implements ToolCanvas, EditCanvas {
  calls: string[] = [];
  hits = new Map<number, EditHit>([
    [10, { kind: 'point', piece: 1, point: 2 }],
    [50, { kind: 'segment', piece: 1, segment: 3, t: 0.25 }],
    [70, { kind: 'handle', piece: 1, segment: 3, handle: 'start' }],
    [90, { kind: 'piece', piece: 1 }],
    [110, { kind: 'notch', piece: 1, notch: 7 }],
  ]);
  inside: PointId[] = [2, 3];

  setSnap() {}
  pieceAt() {
    return undefined;
  }
  draft(): DraftSnapshot {
    return { pointCount: 0, canClose: false, closing: false };
  }
  draftMove() {
    return this.draft();
  }
  draftLeave() {}
  draftClick(): DraftClick {
    return 'added';
  }
  draftBack() {
    return false;
  }
  draftClear() {}
  draftCommand(): Command | null {
    return null;
  }
  editHit(x: number) {
    return this.hits.get(x) ?? null;
  }
  pointsInRect(x0: number, y0: number, x1: number, y1: number) {
    this.calls.push(`rect ${x0} ${y0} ${x1} ${y1}`);
    return this.inside;
  }
  setMarquee(x0: number, y0: number, x1: number, y1: number) {
    this.calls.push(`marquee ${x0} ${y0} ${x1} ${y1}`);
  }
  clearMarquee() {
    this.calls.push('clear marquee');
  }
  dragPointsStart(points: PointId[], grab: PointId) {
    this.calls.push(`drag points ${points.join(',')} grab ${grab}`);
    return true;
  }
  dragHandleStart(segment: PointId, handle: HandleEnd) {
    this.calls.push(`drag handle ${segment} ${handle}`);
    return true;
  }
  dragNotchStart(notch: NotchId) {
    this.calls.push(`drag notch ${notch}`);
    return true;
  }
  dragTo(x: number, y: number): Command {
    return { type: 'movePoints', points: [2], delta: { x, y } };
  }
  dragEnd() {
    this.calls.push('drag end');
  }
}

class FakeHost implements EditHost {
  canEdit = true;
  selected: PieceId[] = [];
  selectedPoints: PointId[] = [];
  selectedSegments: PointId[] = [];
  selectedNotches: NotchId[] = [];
  edits: string[] = [];
  inserted: [PointId, number][] = [];
  get movingPoints() {
    return [...this.selectedPoints, ...this.selectedSegments];
  }
  select(pieces: PieceId[]) {
    this.selected = pieces;
    this.selectedPoints = [];
    this.selectedSegments = [];
    this.selectedNotches = [];
  }
  selectEdit(points: PointId[], segments: PointId[], pieces: PieceId[] = []) {
    this.selectedPoints = points;
    this.selectedSegments = segments;
    this.selectedNotches = [];
    this.selected = points.length || segments.length ? [...new Set([...pieces, 1])] : pieces;
  }
  selectNotches(notches: NotchId[], pieces: PieceId[] = []) {
    this.selectedPoints = [];
    this.selectedSegments = [];
    this.selectedNotches = notches;
    this.selected = notches.length ? [...new Set([...pieces, 1])] : pieces;
  }
  addPiece() {
    return true;
  }
  liveEdit(command: Command) {
    this.edits.push(command.type === 'movePoints' ? `move ${command.delta.x}` : command.type);
    return true;
  }
  insertPoint(segment: PointId, t: number) {
    this.inserted.push([segment, t]);
    return true;
  }
}

function setup() {
  const host = new FakeHost();
  let time = 1000;
  const tools = new Tools(host, () => time, host);
  const canvas = new FakeCanvas();
  tools.attach(canvas, canvas);
  return { host, tools, canvas, wait: (ms: number) => (time += ms) };
}

const mouse = (x: number, y = 0, extra: Partial<ToolPointer> = {}): ToolPointer => ({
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
const click = (tools: Tools, x: number, extra: Partial<ToolPointer> = {}) => {
  tools.pointerDown(mouse(x, 0, extra));
  tools.pointerUp(mouse(x, 0, extra));
};
const key = (k: string) => new KeyboardEvent('keydown', { key: k });

describe('Select tool: points and segments', () => {
  it('a click selects a point or a segment; Shift adds and removes', () => {
    const { tools, host } = setup();
    click(tools, 10);
    expect(host.selectedPoints).toEqual([2]);
    click(tools, 50, { shiftKey: true });
    expect([host.selectedPoints, host.selectedSegments]).toEqual([[2], [3]]);
    click(tools, 10, { shiftKey: true });
    expect([host.selectedPoints, host.selectedSegments]).toEqual([[], [3]]);
    click(tools, 50);
    expect(host.selectedSegments).toEqual([3]);
    click(tools, 90);
    expect([host.selected, host.selectedSegments]).toEqual([[1], []]);
    click(tools, 200);
    expect(host.selected).toEqual([]);
  });

  it('a drag of a point moves the selection as one gesture', () => {
    const { tools, host, canvas } = setup();
    host.selectEdit([2, 5], []);
    tools.pointerDown(mouse(10));
    tools.pointerMove(mouse(12));
    expect(host.edits, 'not a drag yet').toEqual([]);
    tools.pointerMove(mouse(30));
    tools.pointerMove(mouse(40));
    tools.pointerUp(mouse(40));
    expect(canvas.calls).toEqual(['drag points 2,5 grab 2', 'drag end']);
    expect(host.edits).toEqual(['beginGesture', 'move 30', 'move 40', 'commitGesture']);
    expect(host.selectedPoints, 'the drag keeps the selection').toEqual([2, 5]);
  });

  it('Esc during a drag cancels the gesture', () => {
    const { tools, host } = setup();
    tools.pointerDown(mouse(10));
    tools.pointerMove(mouse(30));
    expect(tools.keydown(key('Delete')), 'other keys wait during a drag').toBe(true);
    expect(tools.keydown(key('Escape'))).toBe(true);
    tools.pointerUp(mouse(30));
    expect(host.edits).toEqual(['beginGesture', 'move 30', 'cancelGesture']);
    expect(tools.keydown(key('Escape')), 'no drag: Esc is free').toBe(false);
  });

  it('a drag of a curve handle moves the handle', () => {
    const { tools, host, canvas } = setup();
    tools.pointerDown(mouse(70));
    tools.pointerMove(mouse(80));
    tools.pointerUp(mouse(80));
    expect(canvas.calls).toEqual(['drag handle 3 start', 'drag end']);
    expect(host.edits).toEqual(['beginGesture', 'move 80', 'commitGesture']);
  });

  it('a drag from empty space selects the points in the marquee; Shift adds them', () => {
    const { tools, host, canvas } = setup();
    host.selectEdit([9], []);
    tools.pointerDown(mouse(200, 0));
    tools.pointerMove(mouse(220, 30));
    tools.pointerUp(mouse(220, 30));
    expect(canvas.calls).toEqual(['marquee 200 0 220 30', 'rect 200 0 220 30', 'clear marquee']);
    expect(host.selectedPoints).toEqual([2, 3]);
    host.selectEdit([9], []);
    tools.pointerDown(mouse(200, 0, { shiftKey: true }));
    tools.pointerMove(mouse(220, 30, { shiftKey: true }));
    tools.pointerUp(mouse(220, 30, { shiftKey: true }));
    expect(host.selectedPoints).toEqual([9, 2, 3]);
    expect(host.edits).toEqual([]);
  });

  it('a double click on a segment adds a point there', () => {
    const { tools, host, wait } = setup();
    click(tools, 50);
    wait(DOUBLE_CLICK_TIME + 1);
    click(tools, 50);
    expect(host.inserted, 'too slow').toEqual([]);
    wait(100);
    click(tools, 50);
    expect(host.inserted).toEqual([[3, 0.25]]);
  });

  it('a click selects a notch (Shift adds and removes it) and a drag moves it along the outline', () => {
    const { tools, host, canvas } = setup();
    click(tools, 10);
    click(tools, 110);
    expect([host.selectedNotches, host.selectedPoints, host.selected]).toEqual([[7], [], [1]]);
    click(tools, 110, { shiftKey: true });
    expect(host.selectedNotches).toEqual([]);
    tools.pointerDown(mouse(110));
    tools.pointerMove(mouse(130));
    tools.pointerUp(mouse(130));
    expect(canvas.calls).toEqual(['drag notch 7', 'drag end']);
    expect(host.edits).toEqual(['beginGesture', 'move 130', 'commitGesture']);
    expect(host.selectedNotches).toEqual([7]);
    // Esc puts back the project.
    tools.pointerDown(mouse(110));
    tools.pointerMove(mouse(140));
    tools.keydown(key('Escape'));
    expect(host.edits.slice(3)).toEqual(['beginGesture', 'move 140', 'cancelGesture']);
  });

  it('changing the tool cancels a drag', () => {
    const { tools, host } = setup();
    tools.pointerDown(mouse(10));
    tools.pointerMove(mouse(30));
    tools.setTool('draw');
    expect(host.edits).toEqual(['beginGesture', 'move 30', 'cancelGesture']);
  });
});
