// The Sew tool (ticket 10): pick side A, then side B; the seam is one addSeam command (one undo
// step). The picking rules and the hit tests are in Rust (PatternCanvas.sewClick, pattern_sew.rs):
// - A click or a tap on a segment picks it. A click on a point, then on another point of the same
//   piece, picks the outline between them (the shorter way).
// - While side A is picked, a click on the segment just before or after it, or a Shift-click on a
//   segment of the same piece, adds segments to side A.
// - The next side is side B: the seam is made at once. Esc cancels side A.
// - Undo steps back one click that changed side A or the first point, Redo steps forward again
//   (ticket 43; the steps are in Rust, SewState).
// Side A and the edge under the mouse or the pen show in the canvas overlay; nothing depends on
// hover (a pen without hover and a finger work the same).
import { t } from '../i18n/i18n.svelte.js';
import { isShortcutBlocked } from '@toile/ui';
import { formatLength } from '../format.js';
import type { Command, SewClick, SewSnapshot } from '../generated/toile_web.js';
import type { ToolPointer } from './tools.svelte.js';

/** What the Sew tool needs from the Rust canvas (PatternCanvas). Positions are CSS px in the canvas. */
export interface SewCanvas {
  sewClick(x: number, y: number, tolerance: number, extend: boolean): SewClick;
  sewHover(x: number, y: number, tolerance: number): void;
  sewLeave(): void;
  sewCancel(): boolean;
  /** Steps back the last click that changed side A or the first point (Undo, ticket 43). */
  sewUndo(): boolean;
  /** Steps forward again after sewUndo (Redo). False if a click or the project changed since. */
  sewRedo(): boolean;
  sewState(): SewSnapshot;
}

/** What the Sew tool needs from the app (Seams). */
export interface SewHost {
  /** True if a project is open. */
  readonly canEdit: boolean;
  /** Sends the addSeam command and selects the new seam. False if the engine refused it (it shows why). */
  sew(command: Command): boolean;
}

export const NO_SEW: SewSnapshot = { side: 'a', point: false, length: null, segments: 0, tag: 'S1', undo: null, redo: null };

/** The hint over the canvas for the Sew tool's state. `keys`: name Esc, else the Cancel button (ticket 43, hints.ts). */
export function sewHint(state: SewSnapshot, keys = true): string {
  if (state.point) return t(keys ? 'sew.hintLast' : 'sew.hintLastTouch', { side: state.side.toUpperCase() });
  if (state.side === 'a') return t('sew.hintA');
  const length = state.length === null ? '' : `, ${formatLength(state.length)}`;
  return t(keys ? 'sew.hintB' : 'sew.hintBTouch', { count: state.segments, length });
}

export class SewTool {
  /** The tool's state, as the canvas has it. */
  state: SewSnapshot = $state.raw(NO_SEW);
  /** Called after a change that the canvas must draw. */
  onchange: () => void = () => {};

  #host: SewHost;
  #canvas: SewCanvas | null = null;
  #tolerance: (pointerType: string) => number;

  constructor(host: SewHost, tolerance: (pointerType: string) => number) {
    this.#host = host;
    this.#tolerance = tolerance;
  }

  attach(canvas: SewCanvas | null): void {
    this.#canvas = canvas;
    this.refresh();
  }

  /** A click (mouse, pen) or a tap (finger). Shift adds the segment to side A. */
  tap(p: ToolPointer): void {
    const canvas = this.#canvas;
    if (!canvas || !this.#host.canEdit) return;
    const result = canvas.sewClick(p.x, p.y, this.#tolerance(p.pointerType), p.shiftKey);
    if (result.kind === 'sew') this.#host.sew(result.command);
    this.refresh();
  }

  /** The mouse or the pen moved (hover, or a press that did not move yet). */
  hover(p: ToolPointer): void {
    if (!this.#canvas || !this.#host.canEdit) return;
    this.#canvas.sewHover(p.x, p.y, this.#tolerance(p.pointerType));
    this.onchange();
  }

  leave(): void {
    if (!this.#canvas) return;
    this.#canvas.sewLeave();
    this.onchange();
  }

  /** Forgets side A and the first point (Esc, another tool). */
  cancel(): void {
    if (!this.#canvas) return;
    this.#canvas.sewCancel();
    this.#canvas.sewLeave();
    this.refresh();
  }

  /** Undo on side A: steps back the last click that changed it or the first point. */
  undo(): boolean {
    const done = this.#canvas?.sewUndo() ?? false;
    this.refresh();
    return done;
  }

  /** Redo on side A: steps forward again after undo(). False if a click or the project changed since. */
  redo(): boolean {
    const done = this.#canvas?.sewRedo() ?? false;
    this.refresh();
    return done;
  }

  /** Esc cancels side A or the first point. Returns true if it used the key. */
  keydown(event: KeyboardEvent): boolean {
    if (event.defaultPrevented || event.repeat || isShortcutBlocked(event.target)) return false;
    if (event.key !== 'Escape' || event.ctrlKey || event.metaKey || event.altKey) return false;
    if (this.state.side === 'a' && !this.state.point) return false;
    this.cancel();
    return true;
  }

  /** Reads the state again (after a change of the project: undo can remove side A). */
  refresh(): void {
    this.state = this.#canvas?.sewState() ?? NO_SEW;
    this.onchange();
  }
}
