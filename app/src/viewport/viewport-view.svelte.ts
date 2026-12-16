// The 3D view as the UI sees it. Rust (ViewportCanvas in crates/web) owns the camera and draws;
// this class connects it to the DOM: canvas size, input, the avatar file, and one
// requestAnimationFrame only when something changed (no render loop, for the iPad battery).
// `camera` is a copy of the camera for the UI and the tests. Camera moves are UI state, not commands.
// The canvas also draws the engine's placed pieces (ticket 14); `arrange` gets taps and piece drags.
import {
  ViewportCanvas,
  type CameraSnapshot,
  type Engine,
  type Gpu,
  type PieceId,
  type PointMarker,
  type ViewPreset,
} from '../generated/toile_web.js';
import { observeCanvasSize } from '../pattern/canvas-size.js';
import type { ArrangeInput } from './arrange-input.js';
import { KEY_ZOOM_STEP, OrbitNavigation, keyAction, type OrbitMode } from './orbit-navigation.js';

/** A press that moves less than this (CSS px) is a tap: mouse and pen, then touch. */
const TAP_SLOP = 5;
const TOUCH_TAP_SLOP = 10;

export type ViewportStatus = 'idle' | 'ready' | 'failed';
export type AvatarStatus = 'idle' | 'loading' | 'ready' | 'failed';
/** The avatar's collision field (ticket 15). "none": it could not be made; the cloth does not collide. */
export type BodyStatus = 'idle' | 'loading' | 'ready' | 'none';

export class ViewportView {
  /** The last camera, or null while no canvas draws. */
  camera: CameraSnapshot | null = $state.raw(null);
  status: ViewportStatus = $state('idle');
  avatar: AvatarStatus = $state('idle');
  body: BodyStatus = $state('idle');
  /** What a drag does now (for the cursor). */
  dragging: OrbitMode | null = $state(null);
  /** Called with an error that stopped the canvas (a WebAssembly.RuntimeError is a Rust panic). */
  onerror: (error: unknown) => void = (error) => console.error(error);
  /** The placement points where the canvas shows them, while they are shown (ticket 14). */
  markers: PointMarker[] = $state.raw([]);
  /** The placed pieces that the last frame drew. */
  placedCount = $state(0);
  /** Taps on placement points and pieces, and piece drags (ticket 14); set by the pane. */
  arrange: ArrangeInput | null = null;
  /**
   * Called in each frame before drawing (the simulation steps the cloth, ticket 13). `draw`: the
   * scene changed; `more`: call again in the next frame.
   */
  beforeFrame: (() => { draw: boolean; more: boolean }) | null = null;

  #canvas: ViewportCanvas | null = null;
  #frame = 0;
  /** Something changed since the last drawing. */
  #dirty = false;
  #loadAvatar: () => Promise<Uint8Array>;
  #avatarFile: Promise<Uint8Array> | null = null;
  #loadBody: (() => Promise<Uint8Array>) | null;
  #bodyField: Promise<Uint8Array> | null = null;
  #selection: PieceId[] = [];
  #showPoints = false;

  /**
   * `loadAvatar` gets the avatar glTF binary file; it is called once (again after a failure).
   * `loadBody` makes the avatar's collision field (ticket 15, in a worker), once; without it the
   * cloth does not collide.
   */
  constructor(loadAvatar: () => Promise<Uint8Array>, loadBody: (() => Promise<Uint8Array>) | null = null) {
    this.#loadAvatar = loadAvatar;
    this.#loadBody = loadBody;
  }

  /** Draws the 3D scene on `element` with the shared device. Returns a function that stops it. */
  attach(element: HTMLCanvasElement, gpu: Gpu, engine: Engine): () => void {
    let canvas: ViewportCanvas;
    try {
      canvas = new ViewportCanvas(gpu, engine, element);
      canvas.setSelection(this.#selection);
    } catch (error) {
      this.#fail(error);
      return () => {};
    }
    this.#canvas = canvas;
    this.status = 'ready';

    const stopSize = observeCanvasSize(element, (size) => {
      if (this.#canvas !== canvas) return;
      canvas.resize(size.width, size.height, size.pixelWidth, size.pixelHeight);
      this.#changed();
    });
    const stopInput = this.#listen(element);
    void this.#showAvatar(canvas);

    return () => {
      stopSize();
      stopInput();
      cancelAnimationFrame(this.#frame);
      this.#frame = 0;
      this.arrange?.cancel(canvas);
      if (this.#canvas === canvas) {
        this.#canvas = null;
        this.camera = null;
        this.markers = [];
        if (this.status === 'ready') this.status = 'idle';
      }
      canvas.free();
    };
  }

  get canMove(): boolean {
    return this.camera !== null;
  }

  /** The wasm canvas while one draws (the simulation uses its cloth methods). */
  get wasm(): ViewportCanvas | null {
    return this.#canvas;
  }

  /** Draws again in the next frame. */
  requestFrame(): void {
    this.#request();
  }

  orbitBy(dx: number, dy: number): void {
    this.#canvas?.orbitBy(dx, dy);
    this.#changed();
  }

  panBy(dx: number, dy: number): void {
    this.#canvas?.panBy(dx, dy);
    this.#changed();
  }

  zoomAt(x: number, y: number, factor: number): void {
    this.#canvas?.zoomAt(x, y, factor);
    this.#changed();
  }

  /** Zooms toward the center of the canvas. */
  zoomBy(factor: number): void {
    if (this.camera) this.zoomAt(this.camera.width / 2, this.camera.height / 2, factor);
  }

  zoomIn(): void {
    this.zoomBy(KEY_ZOOM_STEP);
  }

  zoomOut(): void {
    this.zoomBy(1 / KEY_ZOOM_STEP);
  }

  resetCamera(): void {
    this.#canvas?.resetCamera();
    this.#changed();
  }

  setView(preset: ViewPreset): void {
    this.#canvas?.setView(preset);
    this.#changed();
  }

  /** The project, its meshes or the selection changed: draw again. */
  invalidate(): void {
    this.#request();
  }

  /** The selected pieces (the 2D selection): highlighted in 3D. */
  setSelection(pieces: PieceId[]): void {
    this.#selection = pieces;
    this.#call((canvas) => canvas.setSelection(pieces));
    this.#request();
  }

  /** Shows the placement points as markers over the canvas (`markers`). */
  setShowPoints(show: boolean): void {
    if (this.#showPoints === show) return;
    this.#showPoints = show;
    this.#updateMarkers();
  }

  #updateMarkers() {
    const canvas = this.#canvas;
    if (!this.#showPoints || !canvas) {
      if (this.markers.length > 0) this.markers = [];
      return;
    }
    this.#call((c) => (this.markers = c.pointMarkers()));
  }

  /** Calls the canvas; an error stops it (a Rust panic stops the engine too). */
  #call(run: (canvas: ViewportCanvas) => void) {
    const canvas = this.#canvas;
    if (!canvas) return;
    try {
      run(canvas);
    } catch (error) {
      this.#fail(error);
    }
  }

  async #showAvatar(canvas: ViewportCanvas) {
    this.avatar = 'loading';
    let file: Uint8Array;
    try {
      this.#avatarFile ??= this.#loadAvatar();
      file = await this.#avatarFile;
    } catch (error) {
      this.#avatarFile = null;
      if (this.#canvas === canvas) this.avatar = 'failed';
      console.warn(error);
      return;
    }
    if (this.#canvas !== canvas) return;
    try {
      canvas.setAvatar(file);
      this.avatar = 'ready';
    } catch (error) {
      if (error instanceof WebAssembly.RuntimeError) {
        this.#fail(error);
        return;
      }
      this.avatar = 'failed';
      console.warn(error);
    }
    this.#changed();
    if (this.avatar === 'ready') void this.#setBody(canvas);
  }

  /** Gives the canvas the avatar's collision field; the simulation waits for it (a frame wakes it). */
  async #setBody(canvas: ViewportCanvas) {
    this.body = 'loading';
    let field: Uint8Array | undefined;
    if (this.#loadBody) {
      try {
        this.#bodyField ??= this.#loadBody();
        field = await this.#bodyField;
      } catch (error) {
        this.#bodyField = null;
        console.warn('The avatar collision field could not be made:', error);
      }
    }
    if (this.#canvas !== canvas) return;
    try {
      canvas.setBody(field);
    } catch (error) {
      if (error instanceof WebAssembly.RuntimeError) {
        this.#fail(error);
        return;
      }
      console.warn(error);
      field = undefined;
      canvas.setBody(undefined);
    }
    this.body = field ? 'ready' : 'none';
    this.#changed();
  }

  #changed() {
    if (!this.#canvas) return;
    try {
      this.camera = this.#canvas.camera();
    } catch (error) {
      this.#fail(error);
      return;
    }
    this.#updateMarkers();
    this.#request();
  }

  /** Draws in the next frame. */
  #request() {
    this.#dirty = true;
    this.#schedule();
  }

  /** One animation frame: the simulation steps (`beforeFrame`), and the canvas draws if something changed. */
  #schedule() {
    if (this.#frame || !this.#canvas) return;
    this.#frame = requestAnimationFrame(() => {
      this.#frame = 0;
      const canvas = this.#canvas;
      if (!canvas) return;
      try {
        const frame = this.beforeFrame?.() ?? { draw: false, more: false };
        const draw = this.#dirty || frame.draw;
        this.#dirty = false;
        // false: the surface was not ready (it is configured again); try in the next frame.
        if (draw && !canvas.render()) this.#dirty = true;
        const placed = canvas.placedPieceCount();
        if (placed !== this.placedCount) this.placedCount = placed;
        if (this.#dirty || frame.more) this.#schedule();
      } catch (error) {
        this.#fail(error);
      }
    });
  }

  #fail(error: unknown) {
    this.#canvas = null;
    this.camera = null;
    this.markers = [];
    this.status = 'failed';
    this.onerror(error);
  }

  /** Pointer, wheel, Safari gesture and key input on the canvas. Returns a function that removes it. */
  #listen(element: HTMLCanvasElement): () => void {
    const navigation = new OrbitNavigation(this);
    const position = (event: { clientX: number; clientY: number }) => {
      const rect = element.getBoundingClientRect();
      return { x: event.clientX - rect.left, y: event.clientY - rect.top };
    };
    const pointer = (event: PointerEvent) => ({
      pointerId: event.pointerId,
      pointerType: event.pointerType,
      button: event.button,
      shiftKey: event.shiftKey,
      ...position(event),
    });
    const updateCursor = () => (this.dragging = this.arrange?.dragging ? 'pan' : navigation.mode);
    // Taps (ticket 14): presses that do not move, one pointer at a time.
    const presses = new Map<number, { x: number; y: number; moved: boolean }>();
    const arrangePointer = (event: PointerEvent) => ({
      ...pointer(event),
      modKey: event.ctrlKey || event.metaKey,
    });

    const onPointerDown = (event: PointerEvent) => {
      const canvas = this.#canvas;
      const p = arrangePointer(event);
      let taken = false;
      try {
        taken = canvas !== null && presses.size === 0 && (this.arrange?.pointerDown(canvas, p) ?? false);
      } catch (error) {
        this.#fail(error);
        return;
      }
      if (!taken && !navigation.pointerDown(p)) return;
      for (const press of presses.values()) press.moved = true; // a second pointer: a gesture
      presses.set(event.pointerId, { x: p.x, y: p.y, moved: presses.size > 0 });
      event.preventDefault();
      element.setPointerCapture(event.pointerId);
      if (document.activeElement !== element) element.focus({ preventScroll: true });
      updateCursor();
    };
    const onPointerMove = (event: PointerEvent) => {
      const p = pointer(event);
      const press = presses.get(event.pointerId);
      const slop = event.pointerType === 'touch' ? TOUCH_TAP_SLOP : TAP_SLOP;
      if (press && !press.moved && Math.hypot(p.x - press.x, p.y - press.y) > slop) press.moved = true;
      const canvas = this.#canvas;
      try {
        if (canvas && this.arrange?.pointerMove(canvas, p)) {
          event.preventDefault();
          return;
        }
      } catch (error) {
        this.#fail(error);
        return;
      }
      if (navigation.pointerMove(p)) event.preventDefault();
    };
    const onPointerUp = (event: PointerEvent) => {
      const press = presses.get(event.pointerId);
      presses.delete(event.pointerId);
      const canvas = this.#canvas;
      try {
        const cancelled = event.type !== 'pointerup';
        if (canvas && this.arrange?.pointerUp(canvas, event, cancelled)) {
          updateCursor();
          return;
        }
        navigation.pointerUp(event);
        if (canvas && press && !press.moved && event.type === 'pointerup' && this.arrange) {
          this.arrange.tap(canvas, arrangePointer(event));
        }
      } catch (error) {
        this.#fail(error);
      }
      updateCursor();
    };
    // The middle button must not start the browser's autoscroll; the right button pans.
    const onMouseDown = (event: MouseEvent) => {
      if (event.button === 1) event.preventDefault();
    };
    const onContextMenu = (event: Event) => event.preventDefault();
    const onWheel = (event: WheelEvent) => {
      const { x, y } = position(event);
      const input = { x, y, deltaY: event.deltaY, deltaMode: event.deltaMode, ctrlKey: event.ctrlKey };
      if (navigation.wheel(input)) event.preventDefault();
    };
    const onGestureStart = (event: Event) => {
      if (navigation.gestureStart()) event.preventDefault();
    };
    const onGestureChange = (event: Event) => {
      const gesture = event as Event & { scale: number; clientX: number; clientY: number };
      const { x, y } = position(gesture);
      if (navigation.gestureChange(gesture.scale, x, y)) event.preventDefault();
    };
    const onGestureEnd = () => navigation.gestureEnd();
    // Arrow keys and + − on the focused canvas. They repeat while held, like scrolling.
    // The app's + and − (2D zoom) see defaultPrevented and do nothing.
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.defaultPrevented) return;
      if (event.key === 'Escape' && this.arrange?.dragging) {
        event.preventDefault();
        this.arrange.cancel(this.#canvas);
        presses.clear();
        updateCursor();
        return;
      }
      const action = keyAction(event);
      if (!action) return;
      event.preventDefault();
      if (action.kind === 'zoom') this.zoomBy(action.factor);
      else if (action.kind === 'pan') this.panBy(action.dx, action.dy);
      else this.orbitBy(action.dx, action.dy);
    };
    const onBlur = () => {
      navigation.reset();
      this.arrange?.cancel(this.#canvas);
      presses.clear();
      updateCursor();
    };

    const options = { passive: false };
    const listeners: [EventTarget, string, EventListener][] = [
      [element, 'pointerdown', onPointerDown as EventListener],
      [element, 'pointermove', onPointerMove as EventListener],
      [element, 'pointerup', onPointerUp as EventListener],
      [element, 'pointercancel', onPointerUp as EventListener],
      [element, 'lostpointercapture', onPointerUp as EventListener],
      [element, 'mousedown', onMouseDown as EventListener],
      [element, 'contextmenu', onContextMenu],
      [element, 'wheel', onWheel as EventListener],
      [element, 'gesturestart', onGestureStart],
      [element, 'gesturechange', onGestureChange],
      [element, 'gestureend', onGestureEnd],
      [element, 'keydown', onKeyDown as EventListener],
      [window, 'blur', onBlur],
    ];
    for (const [target, type, listener] of listeners) target.addEventListener(type, listener, options);
    return () => {
      for (const [target, type, listener] of listeners) target.removeEventListener(type, listener);
      navigation.reset();
      this.dragging = null;
    };
  }
}
