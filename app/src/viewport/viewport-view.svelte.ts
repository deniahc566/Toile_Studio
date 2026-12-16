// The 3D view as the UI sees it. Rust (ViewportCanvas in crates/web) owns the camera and draws;
// this class connects it to the DOM: canvas size, input, the avatar file, and one
// requestAnimationFrame only when something changed (no render loop, for the iPad battery).
// `camera` is a copy of the camera for the UI and the tests. Camera moves are UI state, not commands.
import { ViewportCanvas, type CameraSnapshot, type Gpu, type ViewPreset } from '../generated/toile_web.js';
import { observeCanvasSize } from '../pattern/canvas-size.js';
import { KEY_ZOOM_STEP, OrbitNavigation, keyAction, type OrbitMode } from './orbit-navigation.js';

export type ViewportStatus = 'idle' | 'ready' | 'failed';
export type AvatarStatus = 'idle' | 'loading' | 'ready' | 'failed';

export class ViewportView {
  /** The last camera, or null while no canvas draws. */
  camera: CameraSnapshot | null = $state.raw(null);
  status: ViewportStatus = $state('idle');
  avatar: AvatarStatus = $state('idle');
  /** What a drag does now (for the cursor). */
  dragging: OrbitMode | null = $state(null);
  /** Called with an error that stopped the canvas (a WebAssembly.RuntimeError is a Rust panic). */
  onerror: (error: unknown) => void = (error) => console.error(error);
  /**
   * Called in each frame before drawing (the simulation steps the cloth). `draw`: the scene
   * changed; `more`: call again in the next frame.
   */
  beforeFrame: (() => { draw: boolean; more: boolean }) | null = null;

  #canvas: ViewportCanvas | null = null;
  #frame = 0;
  /** Something changed since the last drawing. */
  #dirty = false;
  #loadAvatar: () => Promise<Uint8Array>;
  #avatarFile: Promise<Uint8Array> | null = null;

  /** `loadAvatar` gets the avatar glTF binary file; it is called once (again after a failure). */
  constructor(loadAvatar: () => Promise<Uint8Array>) {
    this.#loadAvatar = loadAvatar;
  }

  /** Draws the 3D scene on `element` with the shared device. Returns a function that stops it. */
  attach(element: HTMLCanvasElement, gpu: Gpu): () => void {
    let canvas: ViewportCanvas;
    try {
      canvas = new ViewportCanvas(gpu, element);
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
      if (this.#canvas === canvas) {
        this.#canvas = null;
        this.camera = null;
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
    this.#dirty = true;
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
  }

  #changed() {
    if (!this.#canvas) return;
    try {
      this.camera = this.#canvas.camera();
    } catch (error) {
      this.#fail(error);
      return;
    }
    this.#dirty = true;
    this.#request();
  }

  #request() {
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
        if (this.#dirty || frame.more) this.#request();
      } catch (error) {
        this.#fail(error);
      }
    });
  }

  #fail(error: unknown) {
    this.#canvas = null;
    this.camera = null;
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
    const updateCursor = () => (this.dragging = navigation.mode);

    const onPointerDown = (event: PointerEvent) => {
      if (!navigation.pointerDown(pointer(event))) return;
      event.preventDefault();
      element.setPointerCapture(event.pointerId);
      if (document.activeElement !== element) element.focus({ preventScroll: true });
      updateCursor();
    };
    const onPointerMove = (event: PointerEvent) => {
      if (navigation.pointerMove(pointer(event))) event.preventDefault();
    };
    const onPointerUp = (event: PointerEvent) => {
      navigation.pointerUp(event);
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
      const action = keyAction(event);
      if (!action) return;
      event.preventDefault();
      if (action.kind === 'zoom') this.zoomBy(action.factor);
      else if (action.kind === 'pan') this.panBy(action.dx, action.dy);
      else this.orbitBy(action.dx, action.dy);
    };
    const onBlur = () => {
      navigation.reset();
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
