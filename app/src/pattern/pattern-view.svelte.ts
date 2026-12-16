// The 2D pattern canvas as the UI sees it. Rust (PatternCanvas in crates/web) owns the view
// state (zoom, pan) and draws; this class connects it to the DOM: canvas size, input, and one
// requestAnimationFrame only when something changed (no render loop, for the iPad battery).
// `view` is a copy of the view for the status bar. View changes are UI state, not commands.
import { isShortcutBlocked } from '@toile/ui';
import { PatternCanvas, type Engine, type Gpu, type Theme, type ViewSnapshot } from '../generated/toile_web.js';
import { observeCanvasSize } from './canvas-size.js';
import { Navigation } from './navigation.js';

/** The zoom factor of Zoom in and Zoom out. */
export const ZOOM_STEP = Math.SQRT2;

export type PatternViewStatus = 'idle' | 'ready' | 'failed';

export class PatternView {
  /** The last view, or null while no canvas draws. */
  view: ViewSnapshot | null = $state.raw(null);
  status: PatternViewStatus = $state('idle');
  /** True while Space is down or a pointer pans (for the cursor). */
  panning: 'no' | 'ready' | 'active' = $state('no');
  /** Called with an error that stopped the canvas (a WebAssembly.RuntimeError is a Rust panic). */
  onerror: (error: unknown) => void = (error) => console.error(error);

  #canvas: PatternCanvas | null = null;
  #frame = 0;
  #theme: Theme = 'dark';

  /** Draws the pattern of `engine` on `element`. Returns a function that stops it. */
  attach(element: HTMLCanvasElement, gpu: Gpu, engine: Engine): () => void {
    let canvas: PatternCanvas;
    try {
      canvas = new PatternCanvas(gpu, engine, element);
      canvas.setTheme(this.#theme);
    } catch (error) {
      this.#fail(error);
      return () => {};
    }
    this.#canvas = canvas;
    this.status = 'ready';

    const stopSize = observeCanvasSize(element, (size) => {
      canvas.resize(size.width, size.height, size.pixelWidth, size.pixelHeight);
      this.#changed();
    });
    const stopInput = this.#listen(element);

    return () => {
      stopSize();
      stopInput();
      cancelAnimationFrame(this.#frame);
      this.#frame = 0;
      if (this.#canvas === canvas) {
        this.#canvas = null;
        this.view = null;
        if (this.status === 'ready') this.status = 'idle';
      }
      canvas.free();
    };
  }

  setTheme(theme: Theme): void {
    this.#theme = theme;
    this.#canvas?.setTheme(theme);
    this.#request();
  }

  /** The pattern changed: draw again. */
  invalidate(): void {
    this.#request();
  }

  panBy(dx: number, dy: number): void {
    this.#canvas?.panBy(dx, dy);
    this.#changed();
  }

  zoomAt(x: number, y: number, factor: number): void {
    this.#canvas?.zoomAt(x, y, factor);
    this.#changed();
  }

  zoomIn(): void {
    this.#zoomAtCenter(ZOOM_STEP);
  }

  zoomOut(): void {
    this.#zoomAtCenter(1 / ZOOM_STEP);
  }

  /** 1 is 100 %. */
  setZoom(zoom: number): void {
    this.#canvas?.setZoom(zoom);
    this.#changed();
  }

  zoomToFit(): void {
    this.#canvas?.zoomToFit();
    this.#changed();
  }

  #zoomAtCenter(factor: number) {
    if (this.view) this.zoomAt(this.view.width / 2, this.view.height / 2, factor);
  }

  #changed() {
    if (!this.#canvas) return;
    try {
      this.view = this.#canvas.view();
    } catch (error) {
      this.#fail(error);
      return;
    }
    this.#request();
  }

  #request() {
    if (this.#frame || !this.#canvas) return;
    this.#frame = requestAnimationFrame(() => {
      this.#frame = 0;
      const canvas = this.#canvas;
      if (!canvas) return;
      try {
        // false: the surface was not ready (it is configured again); try in the next frame.
        if (!canvas.render()) this.#request();
      } catch (error) {
        this.#fail(error);
      }
    });
  }

  #fail(error: unknown) {
    this.#canvas = null;
    this.view = null;
    this.status = 'failed';
    this.onerror(error);
  }

  /** Pointer, wheel, Safari gesture and Space key input. Returns a function that removes it. */
  #listen(element: HTMLCanvasElement): () => void {
    const navigation = new Navigation(this);
    const position = (event: { clientX: number; clientY: number }) => {
      const rect = element.getBoundingClientRect();
      return { x: event.clientX - rect.left, y: event.clientY - rect.top };
    };
    const pointer = (event: PointerEvent) => ({
      pointerId: event.pointerId,
      pointerType: event.pointerType,
      button: event.button,
      ...position(event),
    });
    const updateCursor = () => {
      this.panning = navigation.active ? 'active' : navigation.spaceHeld ? 'ready' : 'no';
    };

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
    // The middle button must not start the browser's autoscroll.
    const onMouseDown = (event: MouseEvent) => {
      if (event.button === 1) event.preventDefault();
    };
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

    // Space pans while the canvas (or nothing) has the focus. On a button, Space presses the button.
    const spaceTarget = (event: KeyboardEvent) =>
      event.key === ' ' &&
      !isShortcutBlocked(event.target) &&
      (event.target === element || event.target === document.body);
    const onKeyDown = (event: KeyboardEvent) => {
      if (!spaceTarget(event)) return;
      event.preventDefault();
      if (event.repeat) return;
      navigation.spaceHeld = true;
      updateCursor();
    };
    const onKeyUp = (event: KeyboardEvent) => {
      if (event.key !== ' ' || !navigation.spaceHeld) return;
      navigation.spaceHeld = false;
      updateCursor();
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
      [element, 'wheel', onWheel as EventListener],
      [element, 'gesturestart', onGestureStart],
      [element, 'gesturechange', onGestureChange],
      [element, 'gestureend', onGestureEnd],
      [window, 'keydown', onKeyDown as EventListener],
      [window, 'keyup', onKeyUp as EventListener],
      [window, 'blur', onBlur],
    ];
    for (const [target, type, listener] of listeners) target.addEventListener(type, listener, options);
    return () => {
      for (const [target, type, listener] of listeners) target.removeEventListener(type, listener);
      navigation.reset();
      this.panning = 'no';
    };
  }
}
