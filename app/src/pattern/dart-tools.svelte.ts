// The Dart (D) and Pleat (K) tools of ticket 47. As for the other tools, the logic that needs the
// pattern is in Rust (PatternCanvas: dartStart, dartTo, dartEnd, pleatCommand); this class decides
// what a press, a move and a release mean.
// - Dart: a press of the mouse or the pen on a straight edge starts a dart there; a drag puts its
//   apex at the pointer (the canvas draws the dart); the release adds it (addDart, one undo step)
//   and selects it. A click, or a tap of a finger, adds the default dart there (20 mm wide, 80 mm
//   long, square to the edge). Esc, or Cancel in the draft overlay (ticket 43: a finger can press it
//   while the Pencil drags), stops the drag without a dart. A finger drag pans.
// - Pleat: a click or a tap on a straight edge adds a knife pleat there (addPleat) and selects it.
// A press away from an outline says why. The engine refuses a curve or a place where it does not
// fit, and says why (a toast). The inspector changes the numbers (DartsPanel.svelte).
import type { MessageKey } from '../i18n/i18n.svelte.js';
import type { Command } from '../generated/toile_web.js';
import type { ToolPointer } from './tools.svelte.js';

export type DartToolId = 'dart' | 'pleat';

export function isDartTool(tool: string): tool is DartToolId {
  return tool === 'dart' || tool === 'pleat';
}

/** What the Dart and Pleat tools need from the Rust canvas (PatternCanvas). Positions are CSS px in the canvas. */
export interface DartCanvas {
  /** A press of the Dart tool: true if a straight edge is there (the dart starts there). */
  dartStart(x: number, y: number, tolerance: number): boolean;
  dartTo(x: number, y: number): void;
  dartEnd(): Command | null | undefined;
  dartCancel(): void;
  pleatCommand(x: number, y: number, tolerance: number): Command | null | undefined;
}

/** What the Dart and Pleat tools need from the app (the Editor). */
export interface DartHost {
  /** True if a project is open. */
  readonly canEdit: boolean;
  /** Sends addDart or addPleat (one undo step) and selects the new dart or pleat. False if the engine refused it (it shows why). */
  addDart(command: Command): boolean;
  /** Says why a click did nothing (a key of the catalogs). */
  warn(key: MessageKey): void;
}

export const DART_NOT_ON_OUTLINE: MessageKey = 'dart.notOnOutline';

export class DartTools {
  /** Called after a change that the canvas must draw. */
  onchange: () => void = () => {};

  #host: DartHost;
  #canvas: DartCanvas | null = null;
  #tolerance: (pointerType: string) => number;
  /** The pointer of the Dart tool's press (the draft overlay shows Cancel while it is down). */
  #press: number | null = $state(null);

  constructor(host: DartHost, tolerance: (pointerType: string) => number) {
    this.#host = host;
    this.#tolerance = tolerance;
  }

  get attached(): boolean {
    return this.#canvas !== null;
  }

  /** True while the Dart tool's press is down. */
  get pressing(): boolean {
    return this.#press !== null;
  }

  attach(canvas: DartCanvas | null): void {
    this.cancel();
    this.#canvas = canvas;
  }

  /** Stops the Dart tool's press without a dart (Esc, another tool, another project). */
  cancel(): void {
    if (this.#press === null) return;
    this.#press = null;
    this.#canvas?.dartCancel();
    this.onchange();
  }

  /** A press of the mouse or the pen. Returns true if the tool takes the pointer. */
  pointerDown(tool: DartToolId, p: ToolPointer): boolean {
    const canvas = this.#canvas;
    if (!canvas || !this.#host.canEdit) return false;
    if (tool === 'pleat') {
      this.click(tool, p);
      return true;
    }
    this.cancel();
    if (!canvas.dartStart(p.x, p.y, this.#tolerance(p.pointerType))) {
      this.#host.warn(DART_NOT_ON_OUTLINE);
      return true;
    }
    this.#press = p.pointerId;
    this.onchange();
    return true;
  }

  /** Returns true if the tool used the movement. */
  pointerMove(p: Pick<ToolPointer, 'pointerId' | 'x' | 'y'>): boolean {
    if (this.#press === null || this.#press !== p.pointerId || !this.#canvas) return false;
    this.#canvas.dartTo(p.x, p.y);
    this.onchange();
    return true;
  }

  pointerUp(p: Pick<ToolPointer, 'pointerId' | 'x' | 'y'>): void {
    const canvas = this.#canvas;
    if (this.#press === null || this.#press !== p.pointerId || !canvas) return;
    this.#press = null;
    canvas.dartTo(p.x, p.y);
    const command = canvas.dartEnd();
    this.onchange();
    if (command) this.#host.addDart(command);
  }

  /** pointercancel and lost pointer capture: no dart. */
  pointerCancel(p: Pick<ToolPointer, 'pointerId'>): void {
    if (this.#press === p.pointerId) this.cancel();
  }

  /** A click or a tap (a finger): the default dart, or the default pleat, at the nearest place on an edge. */
  click(tool: DartToolId, p: ToolPointer): void {
    const canvas = this.#canvas;
    if (!canvas || !this.#host.canEdit) return;
    const tolerance = this.#tolerance(p.pointerType);
    let command: Command | null | undefined;
    if (tool === 'pleat') {
      command = canvas.pleatCommand(p.x, p.y, tolerance);
    } else {
      this.cancel();
      command = canvas.dartStart(p.x, p.y, tolerance) ? canvas.dartEnd() : null;
    }
    if (command) this.#host.addDart(command);
    else this.#host.warn(DART_NOT_ON_OUTLINE);
    this.onchange();
  }

  /** During the Dart tool's press, Esc cancels it and the other keys wait. Returns true if it used the key. */
  keydown(event: KeyboardEvent): boolean {
    if (this.#press === null) return false;
    if (event.key === 'Escape') this.cancel();
    return true;
  }
}
