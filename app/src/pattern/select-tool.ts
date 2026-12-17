// The Select tool's point editing (ticket 05): select points and segments, drag points, curve
// handles and marquees, and add a point with a double click on a segment.
//
// Hit tests and drag math are in Rust (PatternCanvas: editHit, dragTo …): this class only decides
// what a press, a move and a release mean. A drag is live: each move sends the engine a command
// (movePoints or moveHandle), so the inspector and the 3D view follow the geometry. The commands of
// one drag are between beginGesture and commitGesture, so the drag is one undo step; Esc sends
// cancelGesture and the project is as before the drag.
//
// Selection rules:
// - A press on a point or a segment selects it (Shift, Ctrl or ⌘ adds it, or removes it on release
//   if it was selected). A press on a selected point keeps the selection, so a drag moves the whole
//   selection; a release without a drag then selects only that point.
// - A press inside a piece or on nothing does its work on release: select the piece (Ctrl or ⌘
//   toggles it, Shift adds it) or clear the selection. A drag from there is a marquee: it selects
//   the points in it (Shift, Ctrl or ⌘ adds them).
// - A drag on a point or a segment moves the selected points and the two points of each selected
//   segment; the grabbed point snaps to the grid. A drag on a curve handle moves that handle.
// - A double click (or a double tap) on a segment adds a point there.
// - Internal lines (ticket 08): their points and segments work as those of outlines. A press on a
//   notch selects it (Shift, Ctrl or ⌘ adds it); a drag moves it along its outline.
// - Darts and pleats (ticket 47): a press on a dart's centre line or a pleat's fold lines selects
//   it; a drag moves it along its edge (setDart or setPleat, one undo step). A dart's apex is a
//   point: a drag of it changes the dart's length and angle.
// - Select area (context menu): the next press that drags is a marquee, also from a point or a
//   segment. A press without a drag, Esc or another tool stops it.
// Fingers: a tap is a click (see tools.svelte.ts). Without pen mode, a finger drag that starts where
// dragEditsAt is true (a point or a handle, also of an internal line, a selected segment, a notch)
// comes here as a pen drag (route 'edit' of the pointer policy, ticket 23); any other finger drag
// pans. In pen mode a finger only pans.
import type { Command, DartId, EditHit, HandleEnd, NotchId, PieceId, PleatId, PointId } from '../generated/toile_web.js';
import type { ToolHost, ToolPointer } from './tools.svelte.js';

/** What the Select tool needs from the Rust canvas (PatternCanvas). Positions are CSS px in the canvas. */
export interface EditCanvas {
  editHit(x: number, y: number, tolerance: number): EditHit | null | undefined;
  pointsInRect(x0: number, y0: number, x1: number, y1: number): PointId[];
  setMarquee(x0: number, y0: number, x1: number, y1: number): void;
  clearMarquee(): void;
  dragPointsStart(points: PointId[], grab: PointId, x: number, y: number): boolean;
  dragHandleStart(segment: PointId, handle: HandleEnd, x: number, y: number): boolean;
  dragNotchStart(notch: NotchId): boolean;
  dragDartStart(kind: 'dart' | 'pleat', id: DartId | PleatId, x: number, y: number): boolean;
  dragTo(x: number, y: number): Command | null | undefined;
  dragEnd(): void;
}

/** What the Select tool needs from the app (the Editor). */
export interface EditHost extends ToolHost {
  readonly selectedPoints: PointId[];
  readonly selectedSegments: PointId[];
  /** The points that a drag of the selection moves: the selected points and the two points of each selected segment. */
  readonly movingPoints: PointId[];
  /** Sets the selection. The pieces of the points and segments are selected too. */
  selectEdit(points: PointId[], segments: PointId[], pieces?: PieceId[]): void;
  readonly selectedNotches: NotchId[];
  /** Selects notches (and their pieces); no points or segments. */
  selectNotches(notches: NotchId[], pieces?: PieceId[]): void;
  readonly selectedDarts: DartId[];
  readonly selectedPleats: PleatId[];
  /** Selects darts and pleats (and their pieces); no points, segments or notches (ticket 47). */
  selectDarts(darts: DartId[], pleats: PleatId[], pieces?: PieceId[]): void;
  /** Sends one command of a drag: the engine changes now, and a refused command shows no message. */
  liveEdit(command: Command): boolean;
  /** Adds a point on a segment at the parameter t and selects it. */
  insertPoint(segment: PointId, t: number): boolean;
}

/** A press becomes a drag after this movement, in CSS px. */
export const DRAG_SLOP = 4;
/** The second click of a double click comes within this time, in ms. */
export const DOUBLE_CLICK_TIME = 500;

type Mode = 'press' | 'points' | 'handle' | 'notch' | 'dart' | 'marquee';

interface Press {
  pointerId: number;
  pointerType: string;
  x: number;
  y: number;
  hit: EditHit | null;
  /** Shift, Ctrl or ⌘: add to the selection. */
  additive: boolean;
  /** Select area was on: a drag is a marquee, a release without a drag does nothing. */
  area: boolean;
  mode: Mode;
  /** The selection change that waits for the release (only if there was no drag). */
  onClick: (() => void) | null;
}

export class SelectTool {
  /** Called after a change that the canvas must draw (the marquee). */
  onchange: () => void = () => {};

  #host: EditHost;
  #canvas: EditCanvas | null = null;
  #now: () => number;
  #tolerance: (pointerType: string) => number;
  #press: Press | null = null;
  #lastClick: { time: number; x: number; y: number; segment: PointId } | null = null;
  #area = false;

  constructor(host: EditHost, now: () => number, tolerance: (pointerType: string) => number) {
    this.#host = host;
    this.#now = now;
    this.#tolerance = tolerance;
  }

  get attached(): boolean {
    return this.#canvas !== null;
  }

  /** True while a drag (points, a handle or a marquee) is in progress. */
  get dragging(): boolean {
    return this.#press !== null && this.#press.mode !== 'press';
  }

  /** True after Select area, until the next press, Esc or another tool. */
  get selectingArea(): boolean {
    return this.#area;
  }

  /** Select area: the next press that drags is a marquee, from any place (a finger has no other way to make one). */
  selectArea(): void {
    if (!this.#canvas || !this.#host.canEdit) return;
    this.cancel();
    this.#area = true;
    this.onchange();
  }

  /**
   * True if a drag from `p` edits: a point, a curve handle (of an outline or an internal line), a
   * notch, a dart, a pleat or a selected segment is there (the hit tolerance of `p`), or Select
   * area is on. A finger drag edits only there; elsewhere it pans.
   */
  dragEditsAt(p: ToolPointer): boolean {
    const canvas = this.#canvas;
    if (!canvas || !this.#host.canEdit) return false;
    if (this.#area) return true;
    const hit = canvas.editHit(p.x, p.y, this.#tolerance(p.pointerType));
    switch (hit?.kind) {
      case 'point':
      case 'handle':
      case 'notch':
      case 'dart':
      case 'pleat':
        return true;
      case 'segment':
        return this.#host.selectedSegments.includes(hit.segment);
      default:
        return false;
    }
  }

  attach(canvas: EditCanvas | null): void {
    this.cancel();
    this.#canvas = canvas;
  }

  /** A press of the mouse or the pen (primary button). */
  pointerDown(p: ToolPointer): void {
    const canvas = this.#canvas;
    if (!canvas || !this.#host.canEdit) return;
    const area = this.#area;
    this.cancel();
    const hit = canvas.editHit(p.x, p.y, this.#tolerance(p.pointerType)) ?? null;
    if (!area && hit?.kind === 'segment' && this.#isDoubleClick(p, hit.segment)) {
      this.#lastClick = null;
      this.#host.insertPoint(hit.segment, hit.t);
      return;
    }
    this.#lastClick = hit?.kind === 'segment' ? { time: this.#now(), x: p.x, y: p.y, segment: hit.segment } : null;
    const additive = p.shiftKey || p.ctrlKey || p.metaKey;
    this.#press = {
      pointerId: p.pointerId,
      pointerType: p.pointerType,
      x: p.x,
      y: p.y,
      hit,
      additive,
      area,
      mode: 'press',
      onClick: area ? null : this.#selectOnPress(hit, p),
    };
  }

  /** Returns true if the Select tool used the movement. */
  pointerMove(p: ToolPointer): boolean {
    const press = this.#press;
    const canvas = this.#canvas;
    if (!press || !canvas || press.pointerId !== p.pointerId) return false;
    if (press.mode === 'press') {
      if (Math.hypot(p.x - press.x, p.y - press.y) < DRAG_SLOP) return true;
      press.mode = this.#startDrag(press, canvas);
    }
    if (press.mode === 'marquee') {
      canvas.setMarquee(press.x, press.y, p.x, p.y);
      this.onchange();
    } else {
      const command = canvas.dragTo(p.x, p.y);
      if (command) this.#host.liveEdit(command);
    }
    return true;
  }

  pointerUp(p: Pick<ToolPointer, 'pointerId' | 'x' | 'y'>): void {
    const press = this.#press;
    const canvas = this.#canvas;
    if (!press || !canvas || press.pointerId !== p.pointerId) return;
    this.#press = null;
    switch (press.mode) {
      case 'press':
        press.onClick?.();
        break;
      case 'points':
      case 'handle':
      case 'notch':
      case 'dart':
        canvas.dragEnd();
        this.#host.liveEdit({ type: 'commitGesture' });
        break;
      case 'marquee': {
        const inside = canvas.pointsInRect(press.x, press.y, p.x, p.y);
        canvas.clearMarquee();
        const host = this.#host;
        if (press.additive) host.selectEdit([...host.selectedPoints, ...inside], host.selectedSegments, host.selected);
        else host.selectEdit(inside, []);
        this.onchange();
        break;
      }
    }
  }

  /** pointercancel and lost pointer capture: a drag puts back the project. */
  pointerCancel(p: Pick<ToolPointer, 'pointerId'>): void {
    if (this.#press?.pointerId === p.pointerId) this.cancel();
  }

  /** A tap (finger) is a click: a press and a release at the same place. */
  tap(p: ToolPointer): void {
    this.pointerDown(p);
    this.pointerUp(p);
  }

  /** Stops the press or the drag: a drag puts back the project (Esc, another tool). Also stops Select area. */
  cancel(): void {
    const press = this.#press;
    const canvas = this.#canvas;
    this.#press = null;
    if (this.#area) {
      this.#area = false;
      this.onchange();
    }
    if (!press || !canvas) return;
    if (press.mode === 'points' || press.mode === 'handle' || press.mode === 'notch' || press.mode === 'dart') {
      canvas.dragEnd();
      this.#host.liveEdit({ type: 'cancelGesture' });
    } else if (press.mode === 'marquee') {
      canvas.clearMarquee();
      this.onchange();
    }
  }

  /** During a drag, Esc cancels it and the other keys wait; Esc also stops Select area. Returns true if it used the key. */
  keydown(event: KeyboardEvent): boolean {
    if (this.#area && event.key === 'Escape') {
      this.cancel();
      return true;
    }
    if (!this.dragging) return false;
    if (event.key === 'Escape') this.cancel();
    return true;
  }

  /** Changes the selection at the press, and gives the change that waits for a release without a drag. */
  #selectOnPress(hit: EditHit | null, p: ToolPointer): (() => void) | null {
    const host = this.#host;
    const additive = p.shiftKey || p.ctrlKey || p.metaKey;
    const points = host.selectedPoints;
    const segments = host.selectedSegments;
    switch (hit?.kind) {
      case 'point': {
        const id = hit.point;
        const selected = points.includes(id);
        if (additive) {
          if (!selected) host.selectEdit([...points, id], segments, host.selected);
          return selected ? () => host.selectEdit(without(points, id), segments, host.selected) : null;
        }
        if (!selected) {
          host.selectEdit([id], []);
          return null;
        }
        return () => host.selectEdit([id], []);
      }
      case 'segment': {
        const id = hit.segment;
        const selected = segments.includes(id);
        if (additive) {
          if (!selected) host.selectEdit(points, [...segments, id], host.selected);
          return selected ? () => host.selectEdit(points, without(segments, id), host.selected) : null;
        }
        if (!selected) {
          host.selectEdit([], [id]);
          return null;
        }
        return () => host.selectEdit([], [id]);
      }
      case 'handle':
        return null;
      case 'notch': {
        const id = hit.notch;
        const notches = host.selectedNotches;
        const selected = notches.includes(id);
        if (additive) {
          if (!selected) host.selectNotches([...notches, id], host.selected);
          return selected ? () => host.selectNotches(without(notches, id), host.selected) : null;
        }
        if (!selected) {
          host.selectNotches([id]);
          return null;
        }
        return () => host.selectNotches([id]);
      }
      case 'dart':
      case 'pleat': {
        const darts = host.selectedDarts;
        const pleats = host.selectedPleats;
        const isDart = hit.kind === 'dart';
        const id = isDart ? hit.dart : hit.pleat;
        const selected = (isDart ? darts : pleats).includes(id);
        const toggled = (on: boolean) => {
          const list = isDart ? darts : pleats;
          const next = on ? [...list, id] : without(list, id);
          if (isDart) host.selectDarts(next, pleats, host.selected);
          else host.selectDarts(darts, next, host.selected);
        };
        if (additive) {
          if (!selected) toggled(true);
          return selected ? () => toggled(false) : null;
        }
        const only = () => host.selectDarts(isDart ? [id] : [], isDart ? [] : [id]);
        if (!selected) {
          only();
          return null;
        }
        return only;
      }
      case 'piece': {
        const piece = hit.piece;
        const pieces = host.selected;
        if (p.ctrlKey || p.metaKey) {
          return () =>
            host.select(pieces.includes(piece) ? pieces.filter((id) => id !== piece) : [...pieces, piece]);
        }
        if (p.shiftKey) return () => host.select([...pieces, piece]);
        return () => host.selectEdit([], [], [piece]);
      }
      default:
        return additive ? null : () => host.selectEdit([], [], []);
    }
  }

  /** Starts the drag of a press that moved. */
  #startDrag(press: Press, canvas: EditCanvas): Mode {
    const hit = press.hit;
    const host = this.#host;
    if (press.area) return 'marquee';
    if (hit?.kind === 'handle' && canvas.dragHandleStart(hit.segment, hit.handle, press.x, press.y)) {
      host.liveEdit({ type: 'beginGesture' });
      return 'handle';
    }
    if (hit?.kind === 'notch' && canvas.dragNotchStart(hit.notch)) {
      host.liveEdit({ type: 'beginGesture' });
      return 'notch';
    }
    if (
      (hit?.kind === 'dart' && canvas.dragDartStart('dart', hit.dart, press.x, press.y)) ||
      (hit?.kind === 'pleat' && canvas.dragDartStart('pleat', hit.pleat, press.x, press.y))
    ) {
      host.liveEdit({ type: 'beginGesture' });
      return 'dart';
    }
    if (hit?.kind === 'point' || hit?.kind === 'segment') {
      const grab = hit.kind === 'point' ? hit.point : hit.segment;
      if (canvas.dragPointsStart(host.movingPoints, grab, press.x, press.y)) {
        host.liveEdit({ type: 'beginGesture' });
        return 'points';
      }
    }
    return 'marquee';
  }

  #isDoubleClick(p: ToolPointer, segment: PointId): boolean {
    const last = this.#lastClick;
    return (
      last !== null &&
      last.segment === segment &&
      this.#now() - last.time <= DOUBLE_CLICK_TIME &&
      Math.hypot(p.x - last.x, p.y - last.y) <= this.#tolerance(p.pointerType)
    );
  }
}

function without<T>(list: T[], item: T): T[] {
  return list.filter((value) => value !== item);
}
