// Camera gestures of the 3D view. It reads pointer, wheel and Safari gesture input and tells a
// target to orbit, pan or zoom; the camera math is in Rust (toile-render OrbitCamera). No DOM
// access, so tests can give it plain objects.
//
// - Mouse, trackpad, pen: drag orbits; Shift + drag, the right or the middle button pans.
// - Wheel: zoom toward the pointer. Trackpad pinch arrives as ctrl + wheel (Chrome, Edge,
//   Firefox) or as Safari gesture events.
// - Touch: one finger orbits; two fingers pan (midpoint) and zoom (pinch).
// It gets only the presses that move the camera: the pointer policy and ViewportInput (ticket 17)
// decide first (pen mode, palms, a drag that starts on the cloth takes the cloth).

export interface OrbitTarget {
  /** Turns the camera by a pointer movement in CSS px. */
  orbitBy(dx: number, dy: number): void;
  /** Moves the scene with the pointer, CSS px. */
  panBy(dx: number, dy: number): void;
  /** Moves the camera closer (factor > 1); the point at (x, y) (CSS px in the canvas) stays there. */
  zoomAt(x: number, y: number, factor: number): void;
}

/** A pointer event; x and y are CSS px from the top-left corner of the canvas. */
export interface OrbitPointer {
  pointerId: number;
  pointerType: string;
  button: number;
  shiftKey: boolean;
  x: number;
  y: number;
}

export interface OrbitWheel {
  x: number;
  y: number;
  deltaY: number;
  /** 0 pixels, 1 lines, 2 pages (WheelEvent.deltaMode). */
  deltaMode: number;
  ctrlKey: boolean;
}

export type OrbitMode = 'orbit' | 'pan';

/** The same speeds as the 2D canvas: about 18 % per wheel notch, Chrome's pinch rate. */
const WHEEL_SPEED = 0.002;
const PINCH_SPEED = 0.01;
const LINE_PIXELS = 16;
const PAGE_PIXELS = 400;
const MAX_WHEEL_STEP = 1;

export class OrbitNavigation {
  #target: OrbitTarget;
  /** The pointers that move the camera now, with their last positions and what they do. */
  #pointers = new Map<number, { x: number; y: number; type: string; mode: OrbitMode }>();
  #gestureScale: number | null = null;

  constructor(target: OrbitTarget) {
    this.#target = target;
  }

  /** What a drag does now, or null (for the cursor). */
  get mode(): OrbitMode | null {
    const pointers = [...this.#pointers.values()];
    if (pointers.length === 0) return null;
    return pointers.length > 1 ? 'pan' : pointers[0]!.mode;
  }

  /** Returns true if the camera takes this pointer: then capture it and prevent the default. */
  pointerDown(p: OrbitPointer): boolean {
    if (p.pointerType === 'touch') {
      // Palm rejection: while the pen touches the canvas, fingers do nothing.
      if (this.#has('pen')) return false;
      this.#pointers.set(p.pointerId, { x: p.x, y: p.y, type: 'touch', mode: 'orbit' });
      return true;
    }
    // The pen wins over the palm that touched first.
    if (p.pointerType === 'pen') {
      for (const [id, pointer] of this.#pointers) if (pointer.type === 'touch') this.#pointers.delete(id);
    }
    // One mouse or pen drag at a time.
    if (this.#pointers.size > 0) return false;
    const mode: OrbitMode | null =
      p.button === 0 ? (p.shiftKey ? 'pan' : 'orbit') : p.button === 1 || p.button === 2 ? 'pan' : null;
    if (!mode) return false;
    this.#pointers.set(p.pointerId, { x: p.x, y: p.y, type: p.pointerType, mode });
    return true;
  }

  /** Returns true if the movement moved the camera. */
  pointerMove(p: Pick<OrbitPointer, 'pointerId' | 'x' | 'y'>): boolean {
    const pointer = this.#pointers.get(p.pointerId);
    if (!pointer) return false;
    const [first, second] = [...this.#pointers.values()];
    if (second && (pointer === first || pointer === second)) {
      // Two fingers: the midpoint pans, the distance zooms around the new midpoint.
      const other = pointer === first ? second : first!;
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
    if (pointer.mode === 'pan') this.#target.panBy(dx, dy);
    else this.#target.orbitBy(dx, dy);
    return true;
  }

  /** pointerup, pointercancel, lostpointercapture. */
  pointerUp(p: Pick<OrbitPointer, 'pointerId'>): void {
    this.#pointers.delete(p.pointerId);
  }

  /** Returns true if the wheel event zoomed (then prevent its default). */
  wheel(w: OrbitWheel): boolean {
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
    if (this.#has('touch')) return false;
    this.#gestureScale = 1;
    return true;
  }

  /** Safari gesturechange: `scale` is relative to the gesture start. */
  gestureChange(scale: number, x: number, y: number): boolean {
    if (this.#gestureScale === null || this.#has('touch')) return false;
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
  }

  #has(type: string): boolean {
    return [...this.#pointers.values()].some((p) => p.type === type);
  }
}

function pinchOf(a: { x: number; y: number }, b: { x: number; y: number }) {
  return { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2, distance: Math.hypot(a.x - b.x, a.y - b.y) };
}

/** Arrow keys on the focused 3D canvas: orbit (Shift: pan), in CSS px of pointer movement. */
export const KEY_ORBIT_STEP = 32;
export const KEY_PAN_STEP = 24;
/** + and − on the focused 3D canvas. */
export const KEY_ZOOM_STEP = Math.SQRT2;

export type KeyAction =
  | { kind: 'orbit' | 'pan'; dx: number; dy: number }
  | { kind: 'zoom'; factor: number }
  | null;

/** What a key does on the focused 3D canvas, or null. Arrows turn the avatar the way they point. */
export function keyAction(event: Pick<KeyboardEvent, 'key' | 'shiftKey' | 'ctrlKey' | 'metaKey' | 'altKey'>): KeyAction {
  if (event.ctrlKey || event.metaKey || event.altKey) return null;
  const arrows: Record<string, [number, number]> = {
    ArrowLeft: [-1, 0],
    ArrowRight: [1, 0],
    ArrowUp: [0, -1],
    ArrowDown: [0, 1],
  };
  const arrow = arrows[event.key];
  if (arrow) {
    const step = event.shiftKey ? KEY_PAN_STEP : KEY_ORBIT_STEP;
    return { kind: event.shiftKey ? 'pan' : 'orbit', dx: arrow[0] * step, dy: arrow[1] * step };
  }
  if (event.key === '+' || event.key === '=') return { kind: 'zoom', factor: KEY_ZOOM_STEP };
  if (event.key === '-' || event.key === '_') return { kind: 'zoom', factor: 1 / KEY_ZOOM_STEP };
  return null;
}
