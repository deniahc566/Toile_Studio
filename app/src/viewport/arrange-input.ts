// Taps and drags on the 3D canvas for the placement of pieces on the avatar (ticket 14). The
// math is in Rust (crates/web/src/viewport_pieces.rs): picking a placed piece or a placement point
// with the camera ray, and the placement under the pointer during a drag. No DOM access, so tests
// can give it plain objects. The camera gestures stay in OrbitNavigation:
//
// - A tap on a placement point (shown while "Show placement points" is on, or while the
//   selected pieces are not on the avatar) puts the selected pieces there: one undo step.
// - A tap on a placed piece selects it (Shift, Ctrl or ⌘ adds or removes it); a tap on the avatar
//   or the ground clears the selection (not while the points show: the next tap can be on a point).
// - A drag that starts on a selected placed piece moves it on its wrap cylinder: one undo step
//   (a gesture). Any other drag orbits or pans.
import { t } from '../i18n/i18n.svelte.js';
import type { Command, PieceId, Placement } from '../generated/toile_web.js';

/** What the canvas (ViewportCanvas) answers. x and y are CSS px from its top-left corner. */
export interface ArrangeCanvas {
  pieceAt(x: number, y: number): PieceId | undefined;
  placementPointAt(x: number, y: number, tolerance: number): string | undefined;
  beginPlacementDrag(piece: PieceId, x: number, y: number): boolean;
  placementDragTo(x: number, y: number): Placement | null;
  draggedPiece(): PieceId | undefined;
  endPlacementDrag(): void;
}

/** The app side: the selection and the engine. */
export interface ArrangeHost {
  selected(): PieceId[];
  select(pieces: PieceId[]): void;
  /** True while the placement points show on the canvas. */
  pointsShown(): boolean;
  /** A command from a tap (a refused one shows its message). */
  dispatch(command: Command): boolean;
  /** A live edit during a drag (no message). */
  tryDispatch(command: Command): boolean;
  /** A short message for the person: why a tap did nothing. */
  hint(message: string): void;
  /** The selection after a tap on a piece, if a tap selects parts (v2 ticket 08, design/parts.ts). */
  tapSelection?(piece: PieceId, add: boolean): PieceId[];
}

export interface ArrangePointer {
  pointerId: number;
  pointerType: string;
  button: number;
  shiftKey: boolean;
  /** Ctrl or ⌘. */
  modKey: boolean;
  x: number;
  y: number;
}

/** How far a placement point can be from a tap, CSS px. */
export function pointTolerance(pointerType: string): number {
  return pointerType === 'touch' ? 22 : pointerType === 'pen' ? 12 : 10;
}

export class ArrangeInput {
  #host: ArrangeHost;
  /** The pointer that drags a piece now. */
  #drag: { pointerId: number; piece: PieceId } | null = null;

  constructor(host: ArrangeHost) {
    this.#host = host;
  }

  get dragging(): boolean {
    return this.#drag !== null;
  }

  /** Returns true if the pointer starts a drag of a selected placed piece (then it is not a camera gesture). */
  pointerDown(canvas: ArrangeCanvas, p: ArrangePointer): boolean {
    if (this.#drag || p.button !== 0 || p.shiftKey) return false;
    // A placement point in front of the piece: the press is a tap on the point.
    if (this.#host.pointsShown() && canvas.placementPointAt(p.x, p.y, pointTolerance(p.pointerType)) !== undefined) {
      return false;
    }
    const piece = canvas.pieceAt(p.x, p.y);
    if (piece === undefined || !this.#host.selected().includes(piece)) return false;
    if (!canvas.beginPlacementDrag(piece, p.x, p.y)) return false;
    this.#drag = { pointerId: p.pointerId, piece };
    this.#host.tryDispatch({ type: 'beginGesture' });
    return true;
  }

  /** Returns true if the pointer drags a piece. */
  pointerMove(canvas: ArrangeCanvas, p: Pick<ArrangePointer, 'pointerId' | 'x' | 'y'>): boolean {
    if (!this.#drag || this.#drag.pointerId !== p.pointerId) return false;
    const placement = canvas.placementDragTo(p.x, p.y);
    if (placement) this.#host.tryDispatch({ type: 'setPlacement', piece: this.#drag.piece, placement });
    return true;
  }

  /** pointerup (commits the drag) or pointercancel (puts the piece back). Returns true if it ended a drag. */
  pointerUp(canvas: ArrangeCanvas, p: Pick<ArrangePointer, 'pointerId'>, cancelled = false): boolean {
    if (!this.#drag || this.#drag.pointerId !== p.pointerId) return false;
    this.#drag = null;
    canvas.endPlacementDrag();
    this.#host.tryDispatch({ type: cancelled ? 'cancelGesture' : 'commitGesture' });
    return true;
  }

  /** Stops a drag and puts the piece back (Esc, window blur, canvas removed). */
  cancel(canvas: ArrangeCanvas | null): void {
    if (!this.#drag) return;
    this.#drag = null;
    canvas?.endPlacementDrag();
    this.#host.tryDispatch({ type: 'cancelGesture' });
  }

  /** A tap (a press without a drag). */
  tap(canvas: ArrangeCanvas, p: ArrangePointer): void {
    if (this.#host.pointsShown()) {
      const point = canvas.placementPointAt(p.x, p.y, pointTolerance(p.pointerType));
      if (point !== undefined) {
        const pieces = this.#host.selected();
        if (pieces.length === 0) this.#host.hint(t('viewport.pointsHintSelect'));
        else this.#host.dispatch({ type: 'placePieces', pieces, point });
        return;
      }
    }
    const piece = canvas.pieceAt(p.x, p.y);
    const selected = this.#host.selected();
    if (piece === undefined) {
      // While the points show, a tap next to a point keeps the selection for the next tap.
      if (!this.#host.pointsShown() && !p.shiftKey && !p.modKey && selected.length > 0) this.#host.select([]);
      return;
    }
    this.tapPiece(piece, p);
  }

  /** A tap on a piece (also on the cloth of one, v2 ticket 08): selects it, or its part. */
  tapPiece(piece: PieceId, p: Pick<ArrangePointer, 'shiftKey' | 'modKey'>): void {
    const selected = this.#host.selected();
    if (this.#host.tapSelection) {
      this.#host.select(this.#host.tapSelection(piece, p.shiftKey || p.modKey));
    } else if (p.shiftKey || p.modKey) {
      this.#host.select(selected.includes(piece) ? selected.filter((id) => id !== piece) : [...selected, piece]);
    } else {
      this.#host.select([piece]);
    }
  }
}
