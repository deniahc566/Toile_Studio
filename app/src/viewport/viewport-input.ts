// Where the 3D canvas sends what the pointer policy passes on (ticket 17). The policy
// (input/pointer-policy.svelte.ts) decides first, as on the 2D canvas: pen mode, palms, and a
// finger or the pen tip held until it is a tap, a drag or a gesture (the 3D view has no context
// menu, so no long press). Then, for each press:
//
// - A drag that starts on a selected placed piece moves it on the avatar (ArrangeInput, ticket 14).
// - While the simulation runs (or the cloth is at rest), a press with the primary button (a mouse
//   without Shift, a finger, the pen tip) asks the canvas for the cloth under it: the canvas
//   reads the cloth's positions back once (never in each frame), and some frames later says if
//   the press is on the cloth. Yes: the drag takes the nearest vertex and moves it in the view
//   plane; the release lets it go, and the cloth falls back. No: the press orbits from where it
//   went down (the moves that came meanwhile catch up), as before.
// - Any other press orbits or pans (OrbitNavigation): one finger orbits, two fingers pan and
//   pinch, a finger in pen mode only moves the camera (route 'navigate'). A press that does not
//   move is a tap (ArrangeInput.tap).
// - Another pointer that goes down lets the cloth go: a second finger then pinches with the first
//   one; the pen makes the finger a palm.
//
// Tap or drag (v2 ticket 08, where a tap selects a part of the garment: tapSelects, the design
// editor). One rule for the mouse, a finger and the pen: a press that stays within the slop of
// where it went down (5 CSS px; a finger 10), with no second pointer, is a tap; it selects the part
// under it, or clears the selection where there is none. A press that moves farther is a drag:
// from the cloth it pulls the cloth, from beside it it turns the camera. So a press on the cloth
// waits for one or the other before it takes the cloth: a tap leaves the drape as it is.
//
// No DOM: tests give plain objects.
import type { PointerRoute, PointerSink } from '../input/pointer-policy.svelte.js';
import type { ArrangeCanvas, ArrangeInput, ArrangePointer } from './arrange-input.js';
import type { OrbitMode, OrbitNavigation } from './orbit-navigation.js';

/** The cloth drag of the wasm ViewportCanvas (crates/web/src/cloth_drag.rs). */
export interface ClothDragCanvas {
  /** Reads the cloth back once; resolves when it is back (then takeCloth). */
  pickCloth(x: number, y: number, tolerance: number): Promise<void>;
  /** True if the cloth is under the last pickCloth point: the drag starts. */
  takeCloth(): boolean;
  /** The piece of the cloth under the last pickCloth point, without taking it (v2 ticket 08). */
  clothHit(): number | null | undefined;
  dragClothTo(x: number, y: number): boolean;
  releaseCloth(): void;
}

/** A pointer on the 3D canvas: CSS px from its top-left corner. */
export type ViewportPointer = ArrangePointer;

/** What the canvas does now with a drag (for the cursor). */
export type ViewportDrag = OrbitMode | 'cloth';

/** The 3D view's side (ViewportView). */
export interface ViewportInputHost {
  canvas(): (ArrangeCanvas & ClothDragCanvas) | null;
  arrange(): ArrangeInput | null;
  /** True while a press can take the cloth (Simulate is on). */
  clothDraggable(): boolean;
  /** The cloth was taken, moved or let go: simulate (also after it came to rest) and draw. */
  clothMoved(): void;
  /** Runs a call to the canvas (an error stops the canvas). */
  guard(run: () => void): void;
  /** What a drag does changed (the cursor). */
  changed(): void;
  /** True where a tap on the cloth selects (the design editor, v2 ticket 08). */
  tapSelects?(): boolean;
}

/** How far (CSS px) the cloth can be from a press that is just beside it. */
export function clothTolerance(pointerType: string): number {
  return pointerType === 'touch' ? 16 : pointerType === 'pen' ? 8 : 6;
}

/** A press that moves more than this (CSS px) is not a tap: mouse and pen, then touch. */
const TAP_SLOP = 5;
const TOUCH_TAP_SLOP = 10;

/**
 * What a press does. pick: the canvas reads the cloth back to say if the press is on it.
 * none: nothing (a palm, a press after Esc); its moves go nowhere.
 */
type Mode = 'arrange' | 'pick' | 'cloth' | 'camera' | 'none';

interface Press {
  down: ViewportPointer;
  last: ViewportPointer;
  mode: Mode;
  /** It moved more than the tap slop, or another pointer went down: not a tap. */
  moved: boolean;
  /** On the cloth of this piece, not taken yet: a tap selects it, a drag takes the cloth. */
  hit?: number;
  /** The up of a tap whose pick is not back yet. */
  tapped?: ViewportPointer;
}

export class ViewportInput implements PointerSink<ViewportPointer> {
  #host: ViewportInputHost;
  #navigation: OrbitNavigation;
  #presses = new Map<number, Press>();

  constructor(navigation: OrbitNavigation, host: ViewportInputHost) {
    this.#navigation = navigation;
    this.#host = host;
  }

  /** What a drag does now, or null. */
  get dragging(): ViewportDrag | null {
    const presses = [...this.#presses.values()];
    if (presses.some((p) => p.mode === 'cloth')) return 'cloth';
    if (this.#host.arrange()?.dragging) return 'pan';
    return this.#navigation.mode;
  }

  down(p: ViewportPointer, route: PointerRoute): boolean {
    const canvas = this.#host.canvas();
    for (const other of this.#presses.values()) {
      other.moved = true; // a gesture: not a tap
      if (other.mode === 'cloth' || other.mode === 'pick') this.#letGo(other, p);
    }
    // A finger that the pen made a palm does not count: the pen is the first press then.
    const others = [...this.#presses.values()].filter((press) => press.mode !== 'none');
    const press: Press = { down: p, last: p, mode: 'none', moved: others.length > 0 };
    const first = others.length === 0 && route !== 'navigate' && canvas !== null;
    if (first && this.#arrangeDown(canvas, p)) {
      press.mode = 'arrange';
    } else if (first && p.button === 0 && !p.shiftKey && this.#host.clothDraggable()) {
      press.mode = 'pick';
      this.#pick(press, canvas);
    } else if (this.#navigation.pointerDown(p)) {
      press.mode = 'camera';
    }
    if (press.mode === 'none') return false;
    this.#presses.set(p.pointerId, press);
    this.#host.changed();
    return true;
  }

  move(p: ViewportPointer, _route: PointerRoute): void {
    const press = this.#presses.get(p.pointerId);
    if (!press) return; // a hover: nothing in 3D
    press.last = p;
    const slop = p.pointerType === 'touch' ? TOUCH_TAP_SLOP : TAP_SLOP;
    if (!press.moved && Math.hypot(p.x - press.down.x, p.y - press.down.y) > slop) press.moved = true;
    const canvas = this.#host.canvas();
    if (press.mode === 'pick' && press.hit !== undefined && press.moved && canvas) {
      // Not a tap: the drag takes the cloth where the press went down.
      press.hit = undefined;
      this.#take(press, canvas);
      this.#host.changed();
    } else if (press.mode === 'camera') {
      this.#navigation.pointerMove(p);
    } else if (press.mode === 'cloth' && canvas) {
      this.#host.guard(() => void canvas.dragClothTo(p.x, p.y));
      this.#host.clothMoved();
    } else if (press.mode === 'arrange' && canvas) {
      this.#host.guard(() => void this.#host.arrange()?.pointerMove(canvas, p));
    }
  }

  up(p: ViewportPointer, _route: PointerRoute): void {
    this.#end(p, false);
  }

  cancel(p: ViewportPointer, _route: PointerRoute): void {
    this.#end(p, true);
  }

  /** Esc: lets the cloth go, and puts a dragged placed piece back. Returns true if it did something. */
  escape(): boolean {
    let done = false;
    for (const press of this.#presses.values()) {
      if (press.mode === 'cloth' || press.mode === 'pick' || press.mode === 'arrange') {
        this.#stop(press);
        done = true;
      }
    }
    if (done) this.#host.changed();
    return done;
  }

  /** Forgets all presses (window blur, canvas removed): lets the cloth go, puts a dragged piece back. */
  reset(): void {
    for (const press of this.#presses.values()) this.#stop(press);
    this.#presses.clear();
    this.#navigation.reset();
    this.#host.changed();
  }

  #arrangeDown(canvas: ArrangeCanvas, p: ViewportPointer): boolean {
    let taken = false;
    this.#host.guard(() => (taken = this.#host.arrange()?.pointerDown(canvas, p) ?? false));
    return taken;
  }

  /** The press ends: an up, or the browser stopped it. */
  #end(p: ViewportPointer, cancelled: boolean) {
    const press = this.#presses.get(p.pointerId);
    if (!press) return;
    this.#presses.delete(p.pointerId);
    const canvas = this.#host.canvas();
    if (press.mode === 'arrange') {
      if (canvas) this.#host.guard(() => void this.#host.arrange()?.pointerUp(canvas, p, cancelled));
    } else if (press.mode === 'cloth') {
      if (canvas) this.#host.guard(() => canvas.releaseCloth());
      this.#host.clothMoved();
    } else if (press.mode === 'camera') {
      this.#navigation.pointerUp(p);
    }
    // A pick on its way decides when it comes back (see #picked). A press that did not move is a tap.
    if (!cancelled && !press.moved && canvas && (press.mode === 'camera' || press.mode === 'pick')) {
      if (press.mode === 'pick' && this.#selects()) {
        if (press.hit !== undefined) this.#tapCloth(canvas, press.hit, p);
        else press.tapped = p; // the piece is known when the pick is back
      } else {
        this.#host.guard(() => this.#host.arrange()?.tap(canvas, p));
      }
    }
    if (cancelled && press.mode === 'pick') press.mode = 'none';
    this.#host.changed();
  }

  /** Another pointer went down while `press` held the cloth (or waited for its pick). */
  #letGo(press: Press, other: ViewportPointer) {
    this.#stop(press);
    // Two fingers pinch; the pen makes a finger a palm.
    if (press.down.pointerType === 'touch' && other.pointerType === 'touch' && this.#navigation.pointerDown(press.last)) {
      press.mode = 'camera';
    }
  }

  /** Lets the cloth go, or puts a dragged piece back; the press does nothing more. */
  #stop(press: Press) {
    const canvas = this.#host.canvas();
    if (press.mode === 'cloth' || press.mode === 'pick') {
      if (canvas) this.#host.guard(() => canvas.releaseCloth());
      if (press.mode === 'cloth') this.#host.clothMoved();
    } else if (press.mode === 'arrange') {
      this.#host.guard(() => this.#host.arrange()?.cancel(canvas));
    } else if (press.mode === 'camera') {
      this.#navigation.pointerUp(press.down);
    }
    press.mode = 'none';
  }

  /** Asks the canvas for the cloth under the press. */
  #pick(press: Press, canvas: ArrangeCanvas & ClothDragCanvas) {
    const reads: Promise<void>[] = [];
    this.#host.guard(() => void reads.push(canvas.pickCloth(press.down.x, press.down.y, clothTolerance(press.down.pointerType))));
    const read = reads[0];
    if (!read) {
      // The canvas failed: the press moves the camera.
      press.mode = this.#navigation.pointerDown(press.down) ? 'camera' : 'none';
      return;
    }
    const done = () => this.#picked(press, canvas);
    read.then(done, done);
  }

  /** The press on a pick that is back takes the cloth, or moves the camera. */
  #take(press: Press, canvas: ArrangeCanvas & ClothDragCanvas) {
    const moved = press.last.x !== press.down.x || press.last.y !== press.down.y;
    let taken = false;
    this.#host.guard(() => (taken = canvas.takeCloth()));
    if (taken) {
      press.mode = 'cloth';
      if (moved) this.#host.guard(() => void canvas.dragClothTo(press.last.x, press.last.y));
      this.#host.clothMoved();
    } else if (this.#navigation.pointerDown(press.down)) {
      press.mode = 'camera';
      if (moved) this.#navigation.pointerMove(press.last);
    } else {
      press.mode = 'none';
    }
  }

  #selects(): boolean {
    return this.#host.tapSelects?.() ?? false;
  }

  /** The piece of the cloth under the pick, or null. */
  #clothHit(canvas: ClothDragCanvas): number | null {
    let hit: number | null | undefined;
    this.#host.guard(() => (hit = canvas.clothHit()));
    return typeof hit === 'number' ? hit : null;
  }

  /** A tap on the cloth of `piece`: the pick is over. */
  #tapCloth(canvas: ArrangeCanvas & ClothDragCanvas, piece: number, p: ViewportPointer) {
    this.#host.guard(() => canvas.releaseCloth());
    this.#host.guard(() => this.#host.arrange()?.tapPiece(piece, p));
  }

  /** The cloth came back from the GPU: the press takes it, or moves the camera. */
  #picked(press: Press, canvas: ArrangeCanvas & ClothDragCanvas) {
    // Let go meanwhile (another pointer, Esc), or the canvas changed.
    if (press.mode !== 'pick' || this.#host.canvas() !== canvas) return;
    const current = this.#presses.get(press.down.pointerId) === press;
    if (current) {
      const hit = this.#selects() && !press.moved ? this.#clothHit(canvas) : null;
      if (hit !== null) press.hit = hit;
      else this.#take(press, canvas);
    } else {
      // It ended before the answer came. A quick drag beside the cloth still orbits; on the cloth
      // it is over. (With another press now, the canvas's pick may be that press's: leave it.)
      press.mode = 'none';
      if (this.#presses.size === 0) {
        if (press.tapped) {
          const hit = this.#clothHit(canvas);
          if (hit !== null) this.#tapCloth(canvas, hit, press.tapped);
          else this.#host.guard(() => this.#host.arrange()?.tap(canvas, press.tapped!));
          this.#host.changed();
          return;
        }
        let taken = false;
        this.#host.guard(() => (taken = canvas.takeCloth()));
        if (taken) {
          this.#host.guard(() => canvas.releaseCloth());
        } else if (press.moved && this.#navigation.pointerDown(press.down)) {
          this.#navigation.pointerMove(press.last);
          this.#navigation.pointerUp(press.last);
        }
      }
    }
    this.#host.changed();
  }
}
