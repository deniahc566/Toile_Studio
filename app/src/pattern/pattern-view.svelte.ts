// The 2D pattern canvas as the UI sees it. Rust (PatternCanvas in crates/web) owns the view
// state (zoom, pan) and draws; this class connects it to the DOM: canvas size, input, and one
// requestAnimationFrame only when something changed (no render loop, for the iPad battery).
// `view` is a copy of the view for the status bar. View changes are UI state, not commands.
// The pointer policy (input/pointer-policy.svelte.ts: pen mode, palms, long press) decides first;
// then pointers that navigation does not take go to the tools (tools.svelte.ts). A one-finger drag
// from a point, a handle or a selected segment goes to the Select tool (route 'edit', ticket 23).
import { isShortcutBlocked } from '@toile/ui';
import {
  PatternCanvas,
  type Command,
  type PickedPlace,
  type Point,
  type PreviewInfo,
  type TracePart,
  type Engine,
  type Gpu,
  type FoldTag,
  type LengthLabel,
  type DartId,
  type NotchId,
  type PieceId,
  type PleatId,
  type PointId,
  type SeamId,
  type SeamTag,
  type Theme,
  type ViewSnapshot,
} from '../generated/toile_web.js';
import { blockPageGestures, capturePointer, contextMenuPointerType, dispatchContextMenu, penData } from '../input/canvas-input.js';
import { onContextLost } from '../context-lost.js';
import { InputSession, PointerPolicy, type PointerSink } from '../input/pointer-policy.svelte.js';
import { observeCanvasSize } from './canvas-size.js';
import { Navigation } from './navigation.js';
import type { DartHost } from './dart-tools.svelte.js';
import type { MarkHost } from './mark-tools.svelte.js';
import type { EditHost } from './select-tool.js';
import { SewTool, type SewHost } from './sew-tool.svelte.js';
import { Tools, hitTolerance, type ToolPointer } from './tools.svelte.js';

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
  /** The active tool, grid snap and the outline that the user draws now. */
  readonly tools: Tools;
  /** Pen mode and palm rejection, shared with the other canvases of the window. */
  readonly input: InputSession;
  /** The lengths of the segments that the selection touches, where the canvas shows them (after each frame). */
  labels: LengthLabel[] = $state.raw([]);
  /** Where the canvas shows the seam tags (after each frame). */
  seamTags: SeamTag[] = $state.raw([]);
  /** The tags of the lines with a fold angle (v2 ticket 23). */
  foldTags: FoldTag[] = $state.raw([]);
  /** The seams (the Sew tool's host and the seam selection), if the app has them. */
  readonly seams: (SewHost & { readonly selected: SeamId[] }) | null;
  /** True after Select area (the context menu): the next drag is a marquee. */
  selectingArea = $state(false);
  /** True while a highlight shows ("How it is drafted", v2 ticket 14): the pattern only pans and zooms. */
  readOnly = $state(false);
  #highlight: { points: PointId[]; segments: PointId[] } | null = null;

  #canvas: PatternCanvas | null = null;
  #frame = 0;
  #theme: Theme = 'light';
  #selection: PieceId[] = [];
  #editSelection: { points: PointId[]; segments: PointId[] } = { points: [], segments: [] };
  #seamSelection: SeamId[] = [];
  #notchSelection: NotchId[] = [];
  #dartSelection: { darts: DartId[]; pleats: PleatId[] } = { darts: [], pleats: [] };
  #showMesh = false;
  /** The nest view (v2 ticket 33): every size drawn over each other. */
  nest = $state(false);

  constructor(
    host: EditHost & MarkHost & DartHost,
    input: InputSession = new InputSession(),
    seams: (SewHost & { readonly selected: SeamId[] }) | null = null,
  ) {
    this.input = input;
    this.tools = new Tools(host, undefined, host, host, host);
    this.tools.onchange = () => {
      this.selectingArea = this.tools.selectTool?.selectingArea ?? false;
      this.#request();
    };
    this.seams = seams;
    if (seams) {
      this.tools.sew = new SewTool(seams, hitTolerance);
      this.tools.sew.onchange = () => this.#request();
    }
  }

  /** Select area (context menu of the Select tool): the next drag, also of one finger, is a marquee. */
  selectArea(): void {
    this.tools.selectTool?.selectArea();
  }

  /** Draws the pattern of `engine` on `element`. Returns a function that stops it. */
  attach(element: HTMLCanvasElement, gpu: Gpu, engine: Engine): () => void {
    let canvas: PatternCanvas;
    try {
      canvas = new PatternCanvas(gpu, engine, element);
      canvas.setTheme(this.#theme);
      canvas.setSelection(this.#selection);
      canvas.setEditSelection(this.#editSelection.points, this.#editSelection.segments);
      canvas.setSeamSelection(this.#seamSelection);
      canvas.setNotchSelection(this.#notchSelection);
      canvas.setDartSelection(this.#dartSelection.darts, this.#dartSelection.pleats);
      canvas.setHighlight(this.#highlight);
      canvas.setShowMesh(this.#showMesh);
      canvas.setShowNest(this.nest);
    } catch (error) {
      this.#fail(error);
      return () => {};
    }
    this.#canvas = canvas;
    this.tools.attach(canvas, canvas, canvas, canvas);
    this.tools.sew?.attach(canvas);
    this.status = 'ready';

    const stopSize = observeCanvasSize(element, (size) => {
      canvas.resize(size.width, size.height, size.pixelWidth, size.pixelHeight);
      this.#changed();
    });
    const stopInput = this.#listen(element);
    const stopLost = onContextLost(element, () => {
      if (this.#canvas === canvas) this.#fail(new Error('The WebGL2 context of the 2D pattern is lost.'));
    });

    return () => {
      stopSize();
      stopInput();
      stopLost();
      cancelAnimationFrame(this.#frame);
      this.#frame = 0;
      if (this.#canvas === canvas) {
        this.#canvas = null;
        this.tools.attach(null);
        this.tools.sew?.attach(null);
        this.view = null;
        this.labels = [];
        this.seamTags = [];
        this.foldTags = [];
        if (this.status === 'ready') this.status = 'idle';
      }
      canvas.free();
    };
  }

  setNest(show: boolean): void {
    this.nest = show;
    this.#canvas?.setShowNest(show);
    this.#request();
  }

  setTheme(theme: Theme): void {
    this.#theme = theme;
    this.#canvas?.setTheme(theme);
    this.#request();
  }

  /** Show mesh: the canvas draws the pieces' meshes (the engine has them, see mesh/meshes.svelte.ts). */
  setShowMesh(show: boolean): void {
    this.#showMesh = show;
    this.#canvas?.setShowMesh(show);
    this.#request();
  }

  /** The pattern changed: draw again. (An undo can remove the Sew tool's side A; Redo cannot put a draft point back after a change.) */
  invalidate(): void {
    this.tools.refresh();
    this.#request();
  }

  /** The selected seams, for the canvas to draw. UI state, not a command. */
  setSeamSelection(seams: SeamId[]): void {
    this.#seamSelection = seams;
    try {
      this.#canvas?.setSeamSelection(seams);
    } catch (error) {
      this.#fail(error);
      return;
    }
    this.#request();
  }

  /** The selected pieces, for the canvas to draw. UI state, not a command. */
  setSelection(pieces: PieceId[]): void {
    this.#selection = pieces;
    try {
      this.#canvas?.setSelection(pieces);
    } catch (error) {
      this.#fail(error);
      return;
    }
    this.#request();
  }

  /** The selected points and segments, for the canvas to draw. UI state, not a command. */
  setEditSelection(points: PointId[], segments: PointId[]): void {
    this.#editSelection = { points, segments };
    try {
      this.#canvas?.setEditSelection(points, segments);
    } catch (error) {
      this.#fail(error);
      return;
    }
    this.#request();
  }

  /** The selected notches, for the canvas to draw. UI state, not a command. */
  setNotchSelection(notches: NotchId[]): void {
    this.#notchSelection = notches;
    try {
      this.#canvas?.setNotchSelection(notches);
    } catch (error) {
      this.#fail(error);
      return;
    }
    this.#request();
  }

  /** The selected darts and pleats (ticket 47), for the canvas to draw. UI state, not a command. */
  setDartSelection(darts: DartId[], pleats: PleatId[]): void {
    this.#dartSelection = { darts, pleats };
    try {
      this.#canvas?.setDartSelection(darts, pleats);
    } catch (error) {
      this.#fail(error);
      return;
    }
    this.#request();
  }

  /**
   * Marks these points and segments in place of the selection, which stays as it is, and makes the
   * pattern read-only; null goes back to the selection. UI state, not a command.
   */
  setHighlight(highlight: { points: PointId[]; segments: PointId[] } | null): void {
    this.#highlight = highlight;
    this.readOnly = highlight !== null;
    try {
      this.#canvas?.setHighlight(highlight);
    } catch (error) {
      this.#fail(error);
      return;
    }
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

  /** Draws what `command` would do (v2 ticket 29); null: nothing. Throws if the engine would refuse it. */
  preview(command: Command | null): PreviewInfo | null {
    if (!this.#canvas) return null;
    try {
      return this.#canvas.setPreview(command);
    } finally {
      this.#request();
    }
  }

  /** The edge or inner line under the pointer, as a part of a trace (v2 ticket 30). */
  tracePick(x: number, y: number): TracePart | null {
    return this.#canvas?.tracePick(x, y) ?? null;
  }

  /** The place on the pattern under the pointer, and on the outline of `piece`. */
  pick(piece: PieceId, x: number, y: number): PickedPlace | null {
    return this.#canvas?.pick(piece, x, y) ?? null;
  }

  /** The place `at` mm along the outline of `piece`. */
  pointAlong(piece: PieceId, at: number): Point | null {
    return this.#canvas?.pointAlong(piece, at) ?? null;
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
        else this.#updateLabels(canvas);
      } catch (error) {
        this.#fail(error);
      }
    });
  }

  #updateLabels(canvas: PatternCanvas) {
    const labels = canvas.lengthLabels();
    if (JSON.stringify(labels) !== JSON.stringify(this.labels)) this.labels = labels;
    const tags = canvas.seamTags();
    if (JSON.stringify(tags) !== JSON.stringify(this.seamTags)) this.seamTags = tags;
    const folds = canvas.foldTags();
    if (JSON.stringify(folds) !== JSON.stringify(this.foldTags)) this.foldTags = folds;
  }

  #fail(error: unknown) {
    this.#canvas = null;
    this.tools.attach(null);
    this.tools.sew?.attach(null);
    this.view = null;
    this.labels = [];
    this.seamTags = [];
    this.foldTags = [];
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
    const pointer = (event: PointerEvent): ToolPointer => ({
      pointerId: event.pointerId,
      pointerType: event.pointerType,
      button: event.button,
      shiftKey: event.shiftKey,
      ctrlKey: event.ctrlKey,
      metaKey: event.metaKey,
      time: event.timeStamp,
      ...penData(event),
      ...position(event),
    });
    const tools = this.tools;
    // A Rust panic in a tool call stops the canvas, as in render().
    const guard = (run: () => void) => {
      try {
        run();
      } catch (error) {
        this.#fail(error);
      }
    };
    const updateCursor = () => {
      this.panning = navigation.active ? 'active' : navigation.spaceHeld ? 'ready' : 'no';
    };

    // The policy holds a finger or the pen until it is a tap, a drag or a long press, and drops palms.
    const policy = new PointerPolicy<ToolPointer>(
      this.input,
      patternPointerSink(navigation, tools, guard, (p) => dispatchContextMenu(element, p.x, p.y), () => this.readOnly),
    );

    const onPointerDown = (event: PointerEvent) => {
      const result = policy.down(pointer(event));
      if (result === 'free') return;
      event.preventDefault(); // no mouse events after a touch
      if (result === 'ignored') return; // a palm
      capturePointer(element, event.pointerId);
      if (document.activeElement !== element) element.focus({ preventScroll: true });
      updateCursor();
    };
    const onPointerMove = (event: PointerEvent) => {
      policy.move(pointer(event));
      updateCursor();
    };
    const onPointerUp = (event: PointerEvent) => {
      policy.up(pointer(event));
      updateCursor();
    };
    const onPointerCancel = (event: PointerEvent) => {
      policy.cancel(pointer(event));
      updateCursor();
    };
    const onPointerLeave = (event: PointerEvent) => guard(() => tools.pointerLeave(event));
    // The context menu (ContextMenu around the canvas) opens for the piece under the pointer. Its
    // keys (Shift + F10) send the contextmenu event to the canvas's parent, so listen on the window.
    // A long press is the policy's (dispatchContextMenu): the browser's own one for a finger or pen is dropped.
    const onContextMenu = (event: MouseEvent) => {
      if (event.target !== element && event.target !== element.parentElement) return;
      if (!policy.allowsNativeContextMenu(contextMenuPointerType(event))) {
        event.preventDefault();
        event.stopImmediatePropagation();
        return;
      }
      const { x, y } = position(event);
      if (!this.readOnly) guard(() => tools.contextMenu(x, y));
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
    // Shift+Space is Simulate (ticket 13).
    const spaceTarget = (event: KeyboardEvent) =>
      event.key === ' ' &&
      !event.shiftKey &&
      !isShortcutBlocked(event.target, event) &&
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
      policy.reset();
      navigation.reset();
      updateCursor();
    };

    const options = { passive: false };
    const listeners: [EventTarget, string, EventListener][] = [
      [element, 'pointerdown', onPointerDown as EventListener],
      [element, 'pointermove', onPointerMove as EventListener],
      [element, 'pointerup', onPointerUp as EventListener],
      [element, 'pointercancel', onPointerCancel as EventListener],
      [element, 'lostpointercapture', onPointerCancel as EventListener],
      [element, 'pointerleave', onPointerLeave as EventListener],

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
    // Capture: before the ContextMenu's own listener opens the menu.
    window.addEventListener('contextmenu', onContextMenu, { capture: true });
    const stopGestures = blockPageGestures(element);
    return () => {
      for (const [target, type, listener] of listeners) target.removeEventListener(type, listener);
      window.removeEventListener('contextmenu', onContextMenu, { capture: true });
      stopGestures();
      policy.reset();
      navigation.reset();
      this.panning = 'no';
    };
  }
}

/**
 * Where the 2D canvas sends what the pointer policy passes on: navigation first (Space, the middle
 * button, fingers), else the tools. A finger edit drag (route 'edit') goes to the Select tool, as a
 * pen drag does. `guard` runs a tool call (a Rust panic stops the canvas). Exported for the tests.
 */
export function patternPointerSink(
  navigation: Navigation,
  tools: Tools,
  guard: (run: () => void) => void,
  longPress: (p: ToolPointer) => void,
  readOnly: () => boolean = () => false,
): PointerSink<ToolPointer> {
  // What a drag of one finger edits with: the preview of a pattern change, else the Select tool.
  const editor = () => (tools.picker ? tools.pickDrag : tools.selectTool);
  return {
    dragEdits: (p) => {
      if (readOnly()) return false;
      let edits = false;
      guard(() => (edits = editor()?.dragEditsAt(p) ?? false));
      return edits;
    },
    down: (p, route) => {
      if (route === 'navigate') return navigation.pointerDown(p);
      // A read-only pattern: the pointer pans, no tool gets it.
      if (readOnly()) return navigation.pointerDown(p);
      if (route === 'edit') {
        guard(() => editor()?.pointerDown(p));
        return true;
      }
      if (navigation.pointerDown(p)) {
        if (p.pointerType === 'touch') guard(() => tools.pointerDown(p)); // a finger can be a tap
        return true;
      }
      let taken = false;
      guard(() => (taken = tools.pointerDown(p)));
      return taken;
    },
    move: (p, route) => {
      if (route === 'edit') return guard(() => void editor()?.pointerMove(p));
      const panned = navigation.pointerMove(p);
      if (route === 'tools' && !readOnly()) guard(() => tools.pointerMove(p, panned || navigation.active));
    },
    up: (p, route) => {
      if (route === 'edit') return guard(() => editor()?.pointerUp(p));
      navigation.pointerUp(p);
      if (route === 'tools' && !readOnly()) guard(() => tools.pointerUp(p));
    },
    cancel: (p, route) => {
      if (route === 'edit') return guard(() => editor()?.pointerCancel(p));
      navigation.pointerUp(p);
      if (route === 'tools') tools.pointerCancel(p);
    },
    longPress,
  };
}
