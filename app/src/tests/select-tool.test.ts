import { describe, expect, it } from 'vitest';
import type {
  Command,
  DraftClick,
  DraftSnapshot,
  EditHit,
  HandleEnd,
  NotchId,
  PieceId,
  PointId,
  Run,
} from '../generated/toile_web.js';
import { InputSession, PALM_MS, PointerPolicy, type PolicyClock } from '../input/pointer-policy.svelte.js';
import { Navigation } from '../pattern/navigation.js';
import { patternPointerSink } from '../pattern/pattern-view.svelte.js';
import type { EditCanvas, EditHost } from '../pattern/select-tool.js';
import { DOUBLE_CLICK_TIME } from '../pattern/select-tool.js';
import { Tools, type ToolCanvas, type ToolPointer } from '../pattern/tools.svelte.js';

/** A canvas with point 2 at x = 10, segment 3 at x = 50, a handle at x = 70, piece 1 at x = 90, notch 7 at x = 110, dart 8 at x = 150, pleat 9 at x = 170. */
class FakeCanvas implements ToolCanvas, EditCanvas {
  calls: string[] = [];
  hits = new Map<number, EditHit>([
    [10, { kind: 'point', piece: 1, point: 2 }],
    [50, { kind: 'segment', piece: 1, segment: 3, t: 0.25 }],
    [70, { kind: 'handle', piece: 1, segment: 3, handle: 'start' }],
    [90, { kind: 'piece', piece: 1 }],
    [110, { kind: 'notch', piece: 1, notch: 7 }],
    [150, { kind: 'run', piece: 1, run: { type: 'dart', id: 8 } }],
    [170, { kind: 'run', piece: 1, run: { type: 'pleat', id: 9 } }],
  ]);
  inside: PointId[] = [2, 3];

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
    return 'added';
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
  dragRunStart(run: Run) {
    this.calls.push(`drag ${run.type} ${run.id}`);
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
  selectedRuns: Run[] = [];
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
  selectRuns(runs: Run[], pieces: PieceId[] = []) {
    this.selectedPoints = [];
    this.selectedSegments = [];
    this.selectedNotches = [];
    this.selectedRuns = runs;
    this.selected = runs.length ? [...new Set([...pieces, 1])] : pieces;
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

  it('on the nest, a click on a selected point is still a click on the point (v2 ticket 33)', () => {
    const { tools, host, canvas } = setup();
    // The handle of the size on the avatar is on the point 2 (zero step), and one beside it.
    Object.assign(canvas, { nestHit: (x: number) => (x === 10 || x === 70 ? [2, 1] : undefined) });
    host.selectEdit([2, 5], []);
    click(tools, 10, { shiftKey: true });
    expect(host.selectedPoints).toEqual([5]);
    host.selectEdit([2, 5], []);
    click(tools, 10);
    expect(host.selectedPoints).toEqual([2]);
    click(tools, 70);
    expect(host.selectedPoints, 'a handle beside its point').toEqual([2]);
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

  it('a click selects a dart or a pleat (Shift adds it) and a drag moves it along its edge (ticket 47)', () => {
    const { tools, host, canvas } = setup();
    const dart: Run = { type: 'dart', id: 8 };
    const pleat: Run = { type: 'pleat', id: 9 };
    click(tools, 150);
    expect([host.selectedRuns, host.selected]).toEqual([[dart], [1]]);
    click(tools, 170, { shiftKey: true });
    expect(host.selectedRuns).toEqual([dart, pleat]);
    click(tools, 170, { shiftKey: true });
    expect(host.selectedRuns).toEqual([dart]);
    click(tools, 170);
    expect(host.selectedRuns).toEqual([pleat]);
    tools.pointerDown(mouse(150));
    tools.pointerMove(mouse(160));
    tools.pointerUp(mouse(160));
    expect(canvas.calls).toEqual(['drag dart 8', 'drag end']);
    expect(host.edits).toEqual(['beginGesture', 'move 160', 'commitGesture']);
    expect(host.selectedRuns).toEqual([dart]);
    // Esc puts back the project.
    tools.pointerDown(mouse(170));
    tools.pointerMove(mouse(190));
    tools.keydown(key('Escape'));
    expect(canvas.calls.slice(2)).toEqual(['drag pleat 9', 'drag end']);
    expect(host.edits.slice(3)).toEqual(['beginGesture', 'move 190', 'cancelGesture']);
  });

  it('changing the tool cancels a drag', () => {
    const { tools, host } = setup();
    tools.pointerDown(mouse(10));
    tools.pointerMove(mouse(30));
    tools.setTool('draw');
    expect(host.edits).toEqual(['beginGesture', 'move 30', 'cancelGesture']);
  });
});

describe('Select area (context menu)', () => {
  it('the next drag is a marquee, also from a point; then a drag from a point moves it again', () => {
    const { tools, host, canvas } = setup();
    tools.selectTool!.selectArea();
    expect(tools.selectTool!.selectingArea).toBe(true);
    tools.pointerDown(mouse(10));
    tools.pointerMove(mouse(30, 20));
    tools.pointerUp(mouse(30, 20));
    expect(canvas.calls).toEqual(['marquee 10 0 30 20', 'rect 10 0 30 20', 'clear marquee']);
    expect(host.selectedPoints).toEqual([2, 3]);
    expect(host.edits).toEqual([]);
    expect(tools.selectTool!.selectingArea).toBe(false);
    tools.pointerDown(mouse(10));
    tools.pointerMove(mouse(30));
    tools.pointerUp(mouse(30));
    expect(host.edits).toEqual(['beginGesture', 'move 30', 'commitGesture']);
  });

  it('a press without a drag, Esc or another tool stops it, and changes nothing', () => {
    const { tools, host } = setup();
    const select = tools.selectTool!;
    select.selectArea();
    click(tools, 10);
    expect([select.selectingArea, host.selectedPoints]).toEqual([false, []]);
    select.selectArea();
    expect(tools.keydown(key('Escape'))).toBe(true);
    expect(select.selectingArea).toBe(false);
    expect(tools.keydown(key('Escape')), 'Esc is free again').toBe(false);
    select.selectArea();
    tools.setTool('draw');
    expect(select.selectingArea).toBe(false);
    expect(tools.selectTool, 'only while the Select tool is active').toBeNull();
  });
});

describe('finger edit drags (ticket 23): the pointer policy, navigation and the Select tool as the 2D canvas joins them', () => {
  /** The pattern canvas input of PatternView with fake time: `pans` has what navigation did. */
  function fingers() {
    const edit = setup();
    let time = 0;
    const clock: PolicyClock = { now: () => time, setTimeout: () => 0, clearTimeout: () => {} };
    const pans: string[] = [];
    const navigation = new Navigation({
      panBy: (dx, dy) => void pans.push(`pan ${dx} ${dy}`),
      zoomAt: (_x, _y, factor) => void pans.push(`zoom ${factor}`),
    });
    const sink = patternPointerSink(navigation, edit.tools, (run) => run(), () => void pans.push('menu'));
    const session = new InputSession();
    const policy = new PointerPolicy<ToolPointer>(session, sink, clock);
    /** One finger: down at x, then moves to each x. */
    const drag = (id: number, ...xs: number[]) => {
      policy.down(finger(id, xs[0]!));
      for (const x of xs.slice(1)) policy.move(finger(id, x));
      policy.up(finger(id, xs.at(-1)!));
    };
    return { ...edit, policy, session, pans, drag, later: (ms: number) => (time += ms) };
  }
  const finger = (id: number, x: number, y = 0): ToolPointer => ({ ...mouse(x, y), pointerId: id, pointerType: 'touch' });

  it('a drag from a point moves it as one gesture (one undo step); the view does not pan', () => {
    const { host, pans, drag } = fingers();
    drag(1, 10, 15, 30, 40);
    expect(host.edits).toEqual(['beginGesture', 'move 30', 'move 40', 'commitGesture']);
    expect(host.selectedPoints).toEqual([2]);
    expect(pans).toEqual([]);
  });

  it('a drag from a place that the preview of a pattern change takes moves it, not the view', () => {
    const { tools, pans, drag } = fingers();
    const picked: [number, boolean][] = [];
    tools.picker = (p, moved) => void picked.push([p.x, moved]);
    tools.pickerGrabs = (p) => p.x < 100;
    drag(1, 10, 30, 50);
    expect(picked).toEqual([
      [10, false],
      [30, true],
      [50, true],
    ]);
    expect(pans).toEqual([]);
    drag(2, 200, 230);
    expect(pans).toEqual(['pan 30 0']);
  });

  it('a drag from a curve handle moves it; from a segment only when the segment is selected', () => {
    const { host, canvas, pans, drag } = fingers();
    drag(1, 70, 90);
    expect(canvas.calls).toEqual(['drag handle 3 start', 'drag end']);
    drag(2, 50, 75);
    expect(pans, 'not selected: it pans').toEqual(['pan 25 0']);
    host.selectEdit([], [3]);
    drag(3, 50, 75);
    expect(host.edits).toEqual(['beginGesture', 'move 90', 'commitGesture', 'beginGesture', 'move 75', 'commitGesture']);
    expect(pans).toEqual(['pan 25 0']);
  });

  it('a drag from a notch (ticket 08) moves it along its outline', () => {
    const { host, canvas, pans, drag } = fingers();
    drag(1, 110, 130);
    expect(canvas.calls).toEqual(['drag notch 7', 'drag end']);
    expect(host.edits).toEqual(['beginGesture', 'move 130', 'commitGesture']);
    expect(host.selectedNotches).toEqual([7]);
    expect(pans).toEqual([]);
  });

  it('a drag from a dart or a pleat (ticket 47) moves it along its edge', () => {
    const { host, canvas, pans, drag } = fingers();
    drag(1, 150, 170, 180);
    expect(canvas.calls).toEqual(['drag dart 8', 'drag end']);
    expect(host.edits).toEqual(['beginGesture', 'move 170', 'move 180', 'commitGesture']);
    expect(host.selectedRuns).toEqual([{ type: 'dart', id: 8 }]);
    expect(pans).toEqual([]);
  });

  it('a drag from a piece or empty canvas pans, and changes no selection', () => {
    const { host, pans, drag } = fingers();
    host.selectEdit([2], []);
    drag(1, 90, 120, 130);
    drag(2, 200, 185);
    expect(pans).toEqual(['pan 30 0', 'pan 10 0', 'pan -15 0']);
    expect(host.edits).toEqual([]);
    expect(host.selectedPoints).toEqual([2]);
  });

  it('a tap on a point selects it (a click), with no edit', () => {
    const { host, pans, drag } = fingers();
    drag(1, 10);
    expect(host.selectedPoints).toEqual([2]);
    expect([host.edits, pans]).toEqual([[], []]);
  });

  it('a second finger cancels the edit (cancelGesture); then the two fingers pan and pinch', () => {
    const { host, pans, policy } = fingers();
    policy.down(finger(1, 10));
    policy.move(finger(1, 30));
    expect(host.edits).toEqual(['beginGesture', 'move 30']);
    policy.down(finger(2, 110));
    expect(host.edits).toEqual(['beginGesture', 'move 30', 'cancelGesture']);
    policy.move(finger(2, 130));
    expect(pans).toEqual(['pan 10 0', 'zoom 1.25']);
    policy.up(finger(1, 30));
    policy.up(finger(2, 130));
    expect(host.edits, 'no edit and no tap after the cancel').toEqual(['beginGesture', 'move 30', 'cancelGesture']);
    expect(host.selectedPoints, 'the press selected the point').toEqual([2]);
  });

  it('pen mode: a finger drag on a point pans', () => {
    const { host, pans, policy, drag, later } = fingers();
    policy.down({ ...mouse(200), pointerId: 9, pointerType: 'pen' });
    policy.up({ ...mouse(200), pointerId: 9, pointerType: 'pen' });
    later(PALM_MS);
    drag(1, 10, 40);
    expect(pans).toEqual(['pan 30 0']);
    expect(host.edits).toEqual([]);
  });

  it('the Draw tool: a finger drag on a point pans', () => {
    const { tools, host, pans, drag } = fingers();
    tools.setTool('draw');
    drag(1, 10, 40);
    expect([pans, host.edits]).toEqual([['pan 30 0'], []]);
  });

  it('Select area: the next one-finger drag is a marquee, also from a point; the next one pans again', () => {
    const { tools, host, canvas, pans, drag } = fingers();
    tools.selectTool!.selectArea();
    drag(1, 200, 220);
    expect(canvas.calls).toEqual(['marquee 200 0 220 0', 'rect 200 0 220 0', 'clear marquee']);
    expect(host.selectedPoints).toEqual([2, 3]);
    tools.selectTool!.selectArea();
    drag(2, 10, 30);
    expect(host.edits, 'from a point: a marquee too').toEqual([]);
    drag(3, 200, 230);
    expect(pans).toEqual(['pan 30 0']);
  });
});
