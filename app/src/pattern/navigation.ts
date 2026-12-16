// Zoom and pan gestures of the 2D canvas. It reads pointer, wheel and Safari gesture input and
// tells a target to pan or zoom; the view math is in Rust (toile-render View). No DOM access, so
// tests can give it plain objects.
//
// - Mouse wheel: zoom around the pointer. Trackpad pinch (Chrome, Firefox, Edge) arrives as a
//   wheel event with ctrlKey; Safari sends gesture events instead.
// - Space + drag (mouse or pen), or the middle mouse button: pan.
// - Touch: one finger pans, two fingers pan and pinch-zoom.
// Ticket 03 gives the other pointers (primary button, pen, one finger) to the tools. The pointer
// policy (input/pointer-policy.svelte.ts) decides before: in pen mode fingers only come here, palms
// go nowhere, and without pen mode a one-finger drag from a point goes to the Select tool (ticket 23).

export interface NavigationTarget {
  /** Moves the pattern by a pointer movement in CSS px. */
  panBy(dx: number, dy: number): void;
  /** Zooms by `factor`; the pattern point at (x, y) (CSS px in the canvas) stays there. */
  zoomAt(x: number, y: number, factor: number): void;
}

/** A pointer event; x and y are CSS px from the top-left corner of the canvas. */
export interface PointerInput {
  pointerId: number;
  pointerType: string;
  button: number;
  x: number;
  y: number;
}

export interface WheelInput {
  x: number;
  y: number;
  deltaY: number;
  /** 0 pixels, 1 lines, 2 pages (WheelEvent.deltaMode). */
  deltaMode: number;
  ctrlKey: boolean;
}

/** Wheel zoom speed per pixel of deltaY: about 18 % per mouse wheel notch (100 px). */
const WHEEL_SPEED = 0.002;
/** Pinch zoom speed per pixel of deltaY (ctrl + wheel): Chrome's own page zoom rate. */
const PINCH_SPEED = 0.01;
const LINE_PIXELS = 16;
const PAGE_PIXELS = 400;

/** The largest zoom change of one wheel event (a factor of e). */
const MAX_WHEEL_STEP = 1;

export class Navigation {
  /** True while Space is down: then a primary-button drag pans. */
  spaceHeld = false;
  #target: NavigationTarget;
  /** The pointers that pan or pinch now, and their last positions. */
  #pointers = new Map<number, { x: number; y: number; type: string }>();
  /** The scale of the last Safari gesture event, or null if no gesture is in progress. */
  #gestureScale: number | null = null;

  constructor(target: NavigationTarget) {
    this.#target = target;
  }

  /** True while a pointer pans or pinches. */
  get active(): boolean {
    return this.#pointers.size > 0;
  }

  /** Returns true if navigation takes this pointer: then capture it and prevent the default. */
  pointerDown(p: PointerInput): boolean {
    const pans = p.pointerType === 'touch' || p.button === 1 || (p.button === 0 && this.spaceHeld);
    if (!pans) return false;
    this.#pointers.set(p.pointerId, { x: p.x, y: p.y, type: p.pointerType });
    return true;
  }

  /** Returns true if the movement panned or zoomed. */
  pointerMove(p: PointerInput): boolean {
    const pointer = this.#pointers.get(p.pointerId);
    if (!pointer) return false;
    const [first, second] = [...this.#pointers.values()];
    if (second && (pointer === first || pointer === second)) {
      // Pinch: the midpoint pans, the distance zooms around the new midpoint.
      const other = pointer === first ? second : first;
      const before = pinchOf(pointer, other);
      pointer.x = p.x;
      pointer.y = p.y;
      const after = pinchOf(pointer, other);
      this.#target.panBy(after.x - before.x, after.y - before.y);
      if (before.distance > 0 && after.distance > 0) {
        this.#target.zoomAt(after.x, after.y, after.distance / before.distance);
      }
      return true;
    }
    if (second) return false; // a third finger does nothing
    const dx = p.x - pointer.x;
    const dy = p.y - pointer.y;
    pointer.x = p.x;
    pointer.y = p.y;
    if (dx === 0 && dy === 0) return false;
    this.#target.panBy(dx, dy);
    return true;
  }

  /** pointerup and pointercancel. */
  pointerUp(p: Pick<PointerInput, 'pointerId'>): void {
    this.#pointers.delete(p.pointerId);
  }

  /** Returns true if the wheel event zoomed (then prevent its default). */
  wheel(w: WheelInput): boolean {
    // Safari can send both a gesture and ctrl + wheel for one pinch; the gesture wins.
    if (this.#gestureScale !== null) return true;
    const pixels = w.deltaY * (w.deltaMode === 1 ? LINE_PIXELS : w.deltaMode === 2 ? PAGE_PIXELS : 1);
    const step = pixels * (w.ctrlKey ? PINCH_SPEED : WHEEL_SPEED);
    if (!Number.isFinite(step) || step === 0) return false;
    const clamped = Math.max(-MAX_WHEEL_STEP, Math.min(MAX_WHEEL_STEP, step));
    this.#target.zoomAt(w.x, w.y, Math.exp(-clamped));
    return true;
  }

  /** Safari trackpad pinch (gesturestart). Ignored while fingers touch the canvas: the pointers pinch. */
  gestureStart(): boolean {
    if (this.#hasTouch()) return false;
    this.#gestureScale = 1;
    return true;
  }

  /** Safari gesturechange: `scale` is relative to the gesture start; x, y as for pointers. */
  gestureChange(scale: number, x: number, y: number): boolean {
    if (this.#gestureScale === null || this.#hasTouch()) return false;
    if (scale > 0 && Number.isFinite(scale)) {
      this.#target.zoomAt(x, y, scale / this.#gestureScale);
      this.#gestureScale = scale;
    }
    return true;
  }

  gestureEnd(): void {
    this.#gestureScale = null;
  }

  /** Stops all gestures (window blur, canvas removed). */
  reset(): void {
    this.#pointers.clear();
    this.#gestureScale = null;
    this.spaceHeld = false;
  }

  #hasTouch(): boolean {
    return [...this.#pointers.values()].some((p) => p.type === 'touch');
  }
}

function pinchOf(a: { x: number; y: number }, b: { x: number; y: number }) {
  return { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2, distance: Math.hypot(a.x - b.x, a.y - b.y) };
}
