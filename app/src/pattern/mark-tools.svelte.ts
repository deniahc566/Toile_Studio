// The tools of the marks of a piece (ticket 08): Internal line (I), Notch (N) and Grainline (G).
//
// As for the Draw tool, the logic that needs the pattern is in Rust (PatternCanvas: lineClick,
// notchCommand, grainTo …); this class decides what a press, a move and a release mean.
// - Internal line: each click adds a point inside the piece of the first point (or on its
//   outline; near the outline it snaps to it). Enter, or a click on the last point (a double
//   click), adds the line: one command (addInternalLine), one undo step; the second click of a
//   double click on the last point adds nothing. Esc cancels, Backspace removes the last point
//   (Undo too, and Redo puts it back: ticket 43). A click outside the piece adds nothing and says why.
// - Notch: a click or a tap on an outline adds a notch at the nearest place (addNotch).
// - Grainline: a drag on a piece draws its grainline from the press to the pointer (setGrainline);
//   the angle snaps to 15° steps when snap is on. The drag is live and one undo step (a gesture);
//   Esc cancels it. Fingers pan, so this tool needs the mouse or the pen.
import type { MessageKey } from '../i18n/i18n.svelte.js';
import type { Command, LineClick, LineDraftSnapshot, PieceId } from '../generated/toile_web.js';
import { sameFields } from './same.js';
import { DOUBLE_CLICK_TIME } from './select-tool.js';
import type { ToolPointer } from './tools.svelte.js';

export type MarkToolId = 'line' | 'cut' | 'notch' | 'grain';

export function isMarkTool(tool: string): tool is MarkToolId {
  return tool === 'line' || tool === 'cut' || tool === 'notch' || tool === 'grain';
}

/** What the mark tools need from the Rust canvas (PatternCanvas). Positions are CSS px in the canvas. */
export interface MarkCanvas {
  lineDraft(): LineDraftSnapshot;
  lineMove(x: number, y: number, tolerance: number, cut: boolean): LineDraftSnapshot;
  lineLeave(): void;
  lineClick(x: number, y: number, tolerance: number, cut: boolean): LineClick;
  lineBack(): boolean;
  /** Puts back the last point that lineBack removed (Redo, ticket 43). False if a point was added or the project changed since. */
  linePutBack(): boolean;
  lineClear(): void;
  lineCommand(): Command | null | undefined;
  notchCommand(x: number, y: number, tolerance: number): Command | null | undefined;
  grainStart(x: number, y: number, tolerance: number): PieceId | undefined;
  grainTo(x: number, y: number): Command | null | undefined;
  grainEnd(): void;
}

/** What the mark tools need from the app (the Editor). */
export interface MarkHost {
  /** True if a project is open. */
  readonly canEdit: boolean;
  /**
   * Sends addInternalLine or addNotch (one undo step). False if the engine refused it (it shows
   * why) or if it waits for an answer (v2 ticket 15): `later` runs when it is added after a yes.
   */
  addMark(command: Command, later?: () => void): boolean;
  /** Sends the Cut tool's cutPiece (v2 ticket 28); as addMark. */
  cut(command: Command, later?: () => void): boolean;
  /** Sends one command of a drag: the engine changes now, and a refused command shows no message. */
  liveEdit(command: Command): boolean;
  /** Says why a click did nothing (a key of the catalogs). */
  warn(key: MessageKey): void;
}

export const NO_LINE: LineDraftSnapshot = { pointCount: 0, canFinish: false, finishing: false, piece: null, canPutBack: false, foldNote: null };

export const LINE_OUTSIDE: MessageKey = 'mark.lineOutside';
export const LINE_NO_PIECE: MessageKey = 'mark.lineNoPiece';
export const CUT_OUTSIDE: MessageKey = 'mark.cutOutside';
export const CUT_NO_PIECE: MessageKey = 'mark.cutNoPiece';
export const NOTCH_NOT_ON_OUTLINE: MessageKey = 'mark.notchNotOnOutline';
export const GRAIN_NO_PIECE: MessageKey = 'mark.grainNoPiece';

export class MarkTools {
  /** The internal line that the user draws now, as the canvas has it. */
  line: LineDraftSnapshot = $state.raw(NO_LINE);
  /** Called after a change that the canvas must draw. */
  onchange: () => void = () => {};

  #host: MarkHost;
  #canvas: MarkCanvas | null = null;
  #tolerance: (pointerType: string) => number;
  #now: () => number;
  /** The pointer of the Grainline tool's drag, and true once it sent a command. */
  #grain: { pointerId: number; moved: boolean } | null = null;
  /** Where and when a click finished a line: the second click of that double click adds nothing. */
  #finished: { time: number; x: number; y: number } | null = null;

  constructor(host: MarkHost, tolerance: (pointerType: string) => number, now: () => number = () => performance.now()) {
    this.#host = host;
    this.#tolerance = tolerance;
    this.#now = now;
  }

  get attached(): boolean {
    return this.#canvas !== null;
  }

  attach(canvas: MarkCanvas | null): void {
    this.cancel();
    this.#canvas = canvas;
    this.#setLine(canvas?.lineDraft() ?? NO_LINE);
  }

  /** Removes the points of the internal line and stops a grainline drag (Esc, another tool, another project). */
  cancel(): void {
    this.#cancelGrain();
    if (!this.#canvas) return;
    this.#canvas.lineClear();
    this.#update();
  }

  /**
   * Adds the internal line, or (the Cut tool, v2 ticket 28) cuts the piece along it (Enter, or a
   * click on its last point). False if it is not possible now.
   */
  finish(cut = false): boolean {
    const canvas = this.#canvas;
    const line = canvas?.lineCommand();
    if (!canvas || !line) return false;
    const command: Command =
      cut && line.type === 'addInternalLine' ? { type: 'cutPiece', piece: line.piece, points: line.points } : line;
    const clear = () => {
      canvas.lineClear();
      this.#update();
    };
    const added = command.type === 'cutPiece' ? this.#host.cut(command, clear) : this.#host.addMark(command, clear);
    if (added) canvas.lineClear();
    this.#update();
    return added;
  }

  /** Removes the last point of the internal line (Backspace, Remove last point, Undo). False if there was none. */
  removeLast(): boolean {
    const removed = this.#canvas?.lineBack() ?? false;
    this.#update();
    return removed;
  }

  /** Puts back the last point that removeLast removed (Redo). False if a point was added or the project changed since. */
  putBack(): boolean {
    const back = this.#canvas?.linePutBack() ?? false;
    this.#update();
    return back;
  }

  /** Reads the internal line again (after a change of the project). */
  refresh(): void {
    this.#update();
  }

  /** A press of the mouse or the pen with a mark tool. Returns true if the tool takes the pointer. */
  pointerDown(tool: MarkToolId, p: ToolPointer): boolean {
    if (!this.#canvas || !this.#host.canEdit) return false;
    if (tool === 'grain') {
      this.#cancelGrain();
      const piece = this.#canvas.grainStart(p.x, p.y, this.#tolerance(p.pointerType));
      if (piece === undefined) {
        this.#host.warn(GRAIN_NO_PIECE);
        return true;
      }
      this.#grain = { pointerId: p.pointerId, moved: false };
      return true;
    }
    this.click(tool, p);
    return true;
  }

  /** Returns true if a mark tool used the movement. */
  pointerMove(tool: MarkToolId, p: ToolPointer): boolean {
    const canvas = this.#canvas;
    if (!canvas || !this.#host.canEdit) return false;
    const grain = this.#grain;
    if (grain) {
      if (grain.pointerId !== p.pointerId) return true;
      const command = canvas.grainTo(p.x, p.y);
      if (command) {
        if (!grain.moved) this.#host.liveEdit({ type: 'beginGesture' });
        grain.moved = true;
        this.#host.liveEdit(command);
      }
      return true;
    }
    if (tool !== 'line' && tool !== 'cut') return false;
    this.#setLine(canvas.lineMove(p.x, p.y, this.#tolerance(p.pointerType), tool === 'cut'));
    this.onchange();
    return true;
  }

  pointerUp(p: Pick<ToolPointer, 'pointerId'>): void {
    const grain = this.#grain;
    if (!grain || grain.pointerId !== p.pointerId) return;
    this.#grain = null;
    this.#canvas?.grainEnd();
    if (grain.moved) this.#host.liveEdit({ type: 'commitGesture' });
  }

  /** pointercancel and lost pointer capture: a grainline drag puts back the project. */
  pointerCancel(p: Pick<ToolPointer, 'pointerId'>): void {
    if (this.#grain?.pointerId === p.pointerId) this.#cancelGrain();
  }

  /** The mouse or the pen left the canvas: no line to the pointer. */
  leave(): void {
    if (!this.#canvas) return;
    this.#canvas.lineLeave();
    this.#update();
  }

  /** A click or a tap with the Internal line or the Notch tool. */
  click(tool: MarkToolId, p: ToolPointer): void {
    const canvas = this.#canvas;
    if (!canvas || !this.#host.canEdit) return;
    const tolerance = this.#tolerance(p.pointerType);
    if (tool === 'notch') {
      const command = canvas.notchCommand(p.x, p.y, tolerance);
      if (command) this.#host.addMark(command);
      else this.#host.warn(NOTCH_NOT_ON_OUTLINE);
      return;
    }
    if (tool !== 'line' && tool !== 'cut') return;
    const finished = this.#finished;
    this.#finished = null;
    if (finished && this.#now() - finished.time <= DOUBLE_CLICK_TIME && Math.hypot(p.x - finished.x, p.y - finished.y) <= tolerance) {
      return;
    }
    const result = canvas.lineClick(p.x, p.y, tolerance, tool === 'cut');
    if (result === 'finish') {
      if (this.finish(tool === 'cut')) this.#finished = { time: this.#now(), x: p.x, y: p.y };
      return;
    }
    if (result === 'outside') this.#host.warn(tool === 'cut' ? CUT_OUTSIDE : LINE_OUTSIDE);
    else if (result === 'noPiece') this.#host.warn(tool === 'cut' ? CUT_NO_PIECE : LINE_NO_PIECE);
    this.#update();
  }

  /** A grainline drag takes every key; Esc cancels it. (The internal line's keys are its draft's actions: Tools.activeDraft.) Returns true if it used the key. */
  keydown(event: KeyboardEvent): boolean {
    if (!this.#grain) return false;
    if (event.key === 'Escape') this.#cancelGrain();
    return true;
  }

  #cancelGrain() {
    const grain = this.#grain;
    this.#grain = null;
    if (!grain) return;
    this.#canvas?.grainEnd();
    if (grain.moved) this.#host.liveEdit({ type: 'cancelGesture' });
  }

  #update() {
    this.#setLine(this.#canvas?.lineDraft() ?? NO_LINE);
    this.onchange();
  }

  /** A hover changes at most `finishing`: the state changes only when a value does. */
  #setLine(next: LineDraftSnapshot) {
    if (!sameFields(next, this.line)) this.line = next;
  }
}
