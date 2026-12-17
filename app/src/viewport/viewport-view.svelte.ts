// The 3D view as the UI sees it. Rust (ViewportCanvas in crates/web) owns the camera and draws;
// this class connects it to the DOM: canvas size, input, the avatar file, and one
// requestAnimationFrame only when something changed (no render loop, for the iPad battery).
// `camera` is a copy of the camera for the UI and the tests. Camera moves are UI state, not commands.
// The canvas also draws the engine's placed pieces (ticket 14); `arrange` gets taps and piece drags.
// Pointers go through the pointer policy (pen mode, palms; input/pointer-policy.svelte.ts), then
// to ViewportInput: a placed piece, the cloth (ticket 17) or the camera (viewport-input.ts).
// The fit map (ticket 33) is a view setting too: the canvas computes the strain on the GPU in each
// frame it draws, so it follows the cloth while it runs, rests and is dragged.
// Without WebGPU (ticket 41) the cloth simulates on the CPU in a worker (cloth-worker.ts): the
// first Simulate starts it for the canvas, with the avatar's collision field (prepareBody).
import {
  ViewportCanvas,
  defaultFabricPreset,
  type CameraSnapshot,
  type Engine,
  type Gpu,
  type PieceId,
  type PointMarker,
  type ViewPreset,
} from '../generated/toile_web.js';
import { presetName } from '../fabric/fabric.js';
import { blockPageGestures, capturePointer } from '../input/canvas-input.js';
import { onContextLost } from '../context-lost.js';
import { InputSession, PointerPolicy } from '../input/pointer-policy.svelte.js';
import { observeCanvasSize } from '../pattern/canvas-size.js';
import type { ArrangeInput } from './arrange-input.js';
import { KEY_ZOOM_STEP, OrbitNavigation, keyAction } from './orbit-navigation.js';
import { ViewportInput, type ViewportDrag, type ViewportPointer } from './viewport-input.js';

/** The cloth simulation's part in the input (ticket 17); the simulation sets it. */
export interface ClothInputHost {
  /** True while a press can take the cloth (Simulate is on). */
  draggable(): boolean;
  /** The cloth was taken, moved or let go: simulate, also after it came to rest. */
  moved(): void;
}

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
  dragging: ViewportDrag | null = $state(null);
  /** Called with an error that stopped the canvas (a WebAssembly.RuntimeError is a Rust panic). */
  onerror: (error: unknown) => void = (error) => console.error(error);
  /** The placement points where the canvas shows them, while they are shown (ticket 14). */
  markers: PointMarker[] = $state.raw([]);
  /** The placed pieces that the last frame drew. */
  placedCount = $state(0);
  /** Taps on placement points and pieces, and piece drags (ticket 14); set by the pane. */
  arrange: ArrangeInput | null = null;
  /** The cloth drag (ticket 17); set by the simulation. */
  cloth: ClothInputHost | null = null;
  /** Pen mode and palm rejection, shared with the other canvases of the window. */
  readonly input: InputSession;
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
  #startSolver: (() => Promise<Worker>) | null;
  /** The canvas whose cloth worker is starting (ticket 41). */
  #solverStarting = $state<ViewportCanvas | null>(null);
  /** The simulation asked for the field (ticket 29); nothing makes it before. */
  #bodyWanted = $state(false);
  #selection: PieceId[] = [];
  #showPoints = false;
  #fitMap = false;

  /**
   * `loadAvatar` gets the avatar glTF binary file; it is called once (again after a failure).
   * `loadBody` makes the avatar's collision field (ticket 15, in a worker), once; without it the
   * cloth does not collide. `input` is the window's pointer state (pen mode, palms), shared with
   * the 2D canvas. `startSolver` starts a cloth worker (cloth-solver.ts) for a canvas without
   * WebGPU (ticket 41); without it such a canvas does not simulate.
   */
  constructor(
    loadAvatar: () => Promise<Uint8Array>,
    loadBody: (() => Promise<Uint8Array>) | null = null,
    input: InputSession = new InputSession(),
    startSolver: (() => Promise<Worker>) | null = null,
  ) {
    this.#loadAvatar = loadAvatar;
    this.#loadBody = loadBody;
    this.input = input;
    this.#startSolver = startSolver;
  }

  /** Draws the 3D scene on `element` with the shared device. Returns a function that stops it. */
  attach(element: HTMLCanvasElement, gpu: Gpu, engine: Engine): () => void {
    let canvas: ViewportCanvas;
    try {
      canvas = new ViewportCanvas(gpu, engine, element);
      canvas.setSelection(this.#selection);
      canvas.setFitMap(this.#fitMap);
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
    const stopLost = onContextLost(element, () => {
      if (this.#canvas === canvas) this.#fail(new Error('The WebGL2 context of the 3D view is lost.'));
    });
    void this.#showAvatar(canvas);

    return () => {
      stopSize();
      stopInput();
      stopLost();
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

  /**
   * The draped garment as a glTF binary (ticket 20): the cloth's current positions, or the placed
   * pieces if nothing is simulated; with the avatar if `includeAvatar`. A piece without a fabric
   * has the default fabric's name in the language in use. Throws if no canvas draws.
   */
  async exportGlb(includeAvatar: boolean): Promise<Uint8Array> {
    const canvas = this.#canvas;
    if (!canvas) throw new Error('The 3D view is not open.');
    let avatar: Uint8Array | undefined;
    if (includeAvatar) {
      this.#avatarFile ??= this.#loadAvatar();
      avatar = await this.#avatarFile;
    }
    return canvas.exportGlb(avatar, presetName(defaultFabricPreset()));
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

  /** Colors the cloth by its strain (the fit map, ticket 33), or by its fabrics. */
  setFitMap(on: boolean): void {
    if (this.#fitMap === on) return;
    this.#fitMap = on;
    this.#call((canvas) => canvas.setFitMap(on));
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
    if (this.avatar === 'ready' && this.#bodyWanted) {
      void this.#setBody(canvas);
      void this.#startClothWorker(canvas);
    }
  }

  /**
   * Starts making the avatar's collision field (ticket 29), once the avatar is shown; the first
   * Simulate calls it. The field is kept for the session (a canvas shown again gets it at once).
   */
  prepareBody(): void {
    const canvas = this.#canvas;
    // Without WebGPU: the cloth worker too (again if it stopped).
    if (canvas && this.#bodyWanted && this.avatar === 'ready') void this.#startClothWorker(canvas);
    if (this.#bodyWanted) return;
    this.#bodyWanted = true;
    if (canvas && this.avatar === 'ready') {
      void this.#setBody(canvas);
      void this.#startClothWorker(canvas);
    }
  }

  /** The field (or the cloth worker) was asked for and is not ready yet (the simulation shows "Preparing the avatar"). */
  get bodyPending(): boolean {
    return this.#bodyWanted && ((this.body !== 'ready' && this.body !== 'none') || this.#solverStarting !== null);
  }

  /** Starts the cloth worker of a canvas that simulates on the CPU (ticket 41), if it needs one. */
  async #startClothWorker(canvas: ViewportCanvas) {
    if (!this.#startSolver || this.#solverStarting === canvas || !canvas.wantsClothWorker) return;
    this.#solverStarting = canvas;
    let worker: Worker;
    try {
      worker = await this.#startSolver();
    } catch (error) {
      // The simulation waits; the next Simulate tries again.
      console.warn('The cloth worker did not start:', error);
      if (this.#solverStarting === canvas) this.#solverStarting = null;
      return;
    }
    if (this.#solverStarting === canvas) this.#solverStarting = null;
    if (this.#canvas !== canvas) {
      worker.terminate();
      return;
    }
    try {
      canvas.setClothWorker(worker, () => this.#request());
    } catch (error) {
      worker.terminate();
      this.#fail(error);
      return;
    }
    this.#changed();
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
    const pointer = (event: PointerEvent): ViewportPointer => ({
      pointerId: event.pointerId,
      pointerType: event.pointerType,
      button: event.button,
      shiftKey: event.shiftKey,
      modKey: event.ctrlKey || event.metaKey,
      ...position(event),
    });
    const updateCursor = () => (this.dragging = input.dragging);
    const input: ViewportInput = new ViewportInput(navigation, {
      canvas: () => this.#canvas,
      arrange: () => this.arrange,
      clothDraggable: () => this.cloth?.draggable() ?? false,
      clothMoved: () => {
        this.cloth?.moved();
        this.#request();
      },
      guard: (run) => {
        try {
          run();
        } catch (error) {
          this.#fail(error);
        }
      },
      changed: () => updateCursor(),
    });
    // The policy holds a finger or the pen until it is a tap, a drag or a gesture, and drops palms.
    const policy = new PointerPolicy<ViewportPointer>(this.input, input);

    const onPointerDown = (event: PointerEvent) => {
      const result = policy.down(pointer(event));
      if (result === 'free') return;
      event.preventDefault(); // no mouse events after a touch
      if (result === 'ignored') return; // a palm
      capturePointer(element, event.pointerId);
      if (document.activeElement !== element) element.focus({ preventScroll: true });
      updateCursor();
    };
    const onPointerMove = (event: PointerEvent) => policy.move(pointer(event));
    const onPointerUp = (event: PointerEvent) => {
      policy.up(pointer(event));
      updateCursor();
    };
    const onPointerCancel = (event: PointerEvent) => {
      policy.cancel(pointer(event));
      updateCursor();
    };
    // The middle button must not start the browser's autoscroll; the right button pans.
    const onMouseDown = (event: MouseEvent) => {
      if (event.button === 1) event.preventDefault();
    };
    // No context menu in the 3D view (a long press of a finger or the pen does nothing either).
    const onContextMenu = (event: Event) => event.preventDefault();
    const onWheel = (event: WheelEvent) => {
      const { x, y } = position(event);
      const wheel = { x, y, deltaY: event.deltaY, deltaMode: event.deltaMode, ctrlKey: event.ctrlKey };
      if (navigation.wheel(wheel)) event.preventDefault();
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
      if (event.key === 'Escape' && input.escape()) {
        event.preventDefault();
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
      policy.reset();
      input.reset();
    };

    const options = { passive: false };
    const listeners: [EventTarget, string, EventListener][] = [
      [element, 'pointerdown', onPointerDown as EventListener],
      [element, 'pointermove', onPointerMove as EventListener],
      [element, 'pointerup', onPointerUp as EventListener],
      [element, 'pointercancel', onPointerCancel as EventListener],
      [element, 'lostpointercapture', onPointerCancel as EventListener],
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
    const stopGestures = blockPageGestures(element);
    return () => {
      for (const [target, type, listener] of listeners) target.removeEventListener(type, listener);
      stopGestures();
      policy.reset();
      input.reset();
      this.dragging = null;
    };
  }
}
