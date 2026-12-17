// Test helpers for the 2D tools: a fake of the Rust canvas for the Draw tool, and the buttons of
// the draft overlay (ticket 43).
import type { Command, DraftClick, DraftSnapshot, PieceId } from '../generated/toile_web.js';
import type { DraftAction, ToolCanvas, Tools } from '../pattern/tools.svelte.js';

/**
 * The Draw tool's part of PatternCanvas. Each click adds a point; a click at x = 0 with 3 or more
 * points closes. draftBack keeps the point for draftPutBack. When Redo may put it back is Rust's
 * rule (RedoStack, tested in crates/engine/src/redo.rs), not this fake's: a test sets
 * `refusePutBack` for what Rust answers after a change of the project.
 */
export class FakeToolCanvas implements ToolCanvas {
  calls: string[] = [];
  points: { x: number; y: number }[] = [];
  removed: { x: number; y: number }[] = [];
  refusePutBack = false;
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
    const n = this.points.length;
    return { pointCount: n, canClose: n >= 3, closing: false, canPutBack: this.removed.length > 0 && !this.refusePutBack };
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
    const point = this.refusePutBack ? undefined : this.removed.pop();
    if (point) this.points.push(point);
    return point !== undefined;
  }
  draftClear() {
    this.points = [];
    this.removed = [];
  }
  draftCommand(name: string): Command | null {
    return this.points.length >= 3 ? { type: 'addPiece', name, points: this.points } : null;
  }
}

/** The ids of the overlay's buttons now (the enabled actions of the open draft), or null without one. */
export function overlayButtons(tools: Tools): DraftAction['id'][] | null {
  const draft = tools.activeDraft;
  return draft?.open ? draft.actions.filter((action) => action.enabled).map((action) => action.id) : null;
}

/** Presses a button of the overlay. False if it is not there. */
export function press(tools: Tools, id: DraftAction['id']): boolean {
  const action = tools.activeDraft?.actions.find((a) => a.id === id && a.enabled);
  action?.run();
  return action !== undefined;
}
