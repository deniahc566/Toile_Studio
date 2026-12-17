// The tools of the 2D canvas: what a click, a tap or a key does. Select picks pieces; Draw
// places points and closes the outline into a piece.
//
// The logic that needs the pattern is in Rust (PatternCanvas): hit testing, grid snap, and the
// outline that the user draws now (the "draft", UI state that the canvas draws). This class
// decides which pointer is a click or a tap and sends it there. Only the finished outline is a
// command (`addPiece`, one undo step).
//
// A draft without a keyboard (ticket 43): while the outline, the internal line or the Sew tool's
// side A has points, `draftActions` gives the buttons of the 2D pane's overlay (DraftActions.svelte:
// Remove last point, Cancel, Close piece or Add internal line), and Undo and Redo act on the draft
// first (`draftUndo`, `undoDraft()`; the Editor asks here before it undoes a command). Redo puts a
// point back only while nothing else changed: no new point, the same project revision (Rust checks).
//
// Pointers: the mouse and the pen click with the primary button (Space + drag and the middle
// button pan; see navigation.ts). A finger always pans and pinches; a short tap without movement
// is a click. The pointer policy (input/pointer-policy.svelte.ts) decides before: in pen mode a
// finger never reaches the tools, a palm reaches nothing, and a long press opens the context menu.
//
// With an EditHost and an EditCanvas, the Select tool also edits points and curves: see
// select-tool.ts (ticket 05). With a MarkHost and a MarkCanvas, the Internal line, Notch and
// Grainline tools work: see mark-tools.svelte.ts (ticket 08). The Sew tool is sew-tool.svelte.ts
// (ticket 10).
import { t } from '../i18n/i18n.svelte.js';
import { isShortcutBlocked } from '@toile/ui';
import type { Command, DraftClick, DraftSnapshot, LineDraftSnapshot, PieceId, SewStep } from '../generated/toile_web.js';
import type { PenData } from '../input/pointer-policy.svelte.js';
import { MarkTools, NO_LINE, isMarkTool, type MarkCanvas, type MarkHost, type MarkToolId } from './mark-tools.svelte.js';
import { SelectTool, type EditCanvas, type EditHost } from './select-tool.js';
import type { SewTool } from './sew-tool.svelte.js';

export type ToolId = 'select' | 'draw' | 'sew' | MarkToolId;

/** What the tools need from the Rust canvas (PatternCanvas). Positions are CSS px in the canvas. */
export interface ToolCanvas {
  setSnap(on: boolean): void;
  pieceAt(x: number, y: number, tolerance: number): PieceId | undefined;
  draft(): DraftSnapshot;
  draftMove(x: number, y: number, tolerance: number): DraftSnapshot;
  draftLeave(): void;
  draftClick(x: number, y: number, tolerance: number): DraftClick;
  draftBack(): boolean;
  /** Puts back the last point that draftBack removed (Redo). False if a point was added or the project changed since. */
  draftPutBack(): boolean;
  draftClear(): void;
  /** `name`: the default name of a new piece without its number, in the language in use ("Piece"). */
  draftCommand(name: string): Command | null;
}

/** What the tools need from the app (the Editor). */
export interface ToolHost {
  /** True if a project is open: the Draw tool needs one. */
  readonly canEdit: boolean;
  readonly selected: PieceId[];
  select(pieces: PieceId[]): void;
  /** Sends the addPiece command and selects the new piece. False if the engine refused it (it shows why). */
  addPiece(command: Command): boolean;
}

/** A pointer event; x and y are CSS px from the top-left corner of the canvas. Pen pressure and tilt are not used yet. */
export interface ToolPointer extends PenData {
  pointerId: number;
  pointerType: string;
  button: number;
  x: number;
  y: number;
  shiftKey: boolean;
  ctrlKey: boolean;
  metaKey: boolean;
  /** PointerEvent.timeStamp, ms (the pointer policy's long press). */
  time?: number;
}

/** The hit tolerance in CSS px: a finger is less precise than a pen or a mouse. */
export function hitTolerance(pointerType: string): number {
  return pointerType === 'touch' ? 16 : pointerType === 'pen' ? 8 : 6;
}

/** A tap moves less than this, in CSS px (else it is a pan). */
export const TAP_SLOP = 10;
/** A tap is shorter than this, in ms (a long press opens the context menu). */
export const TAP_TIME = 500;

export const NO_DRAFT: DraftSnapshot = { pointCount: 0, canClose: false, closing: false, canPutBack: false };

/** What Undo or Redo does to a draft (ticket 43): a point of the outline or of the internal line, or a pick of the Sew tool. */
export type DraftStep = 'point' | 'sewPoint' | 'sewEdge';

/** Undo and Redo of the draft, for the Editor: it asks here before it undoes or redoes a command. */
export interface DraftHistory {
  /** What Undo removes from the draft now, or null: Undo undoes the last command. */
  readonly draftUndo: DraftStep | null;
  /** What Redo puts back in the draft now, or null: Redo redoes a command. */
  readonly draftRedo: DraftStep | null;
  undoDraft(): boolean;
  redoDraft(): boolean;
}

/** The buttons of the draft overlay (ticket 43): what the keys do, for a person without a keyboard. */
export interface DraftActions {
  /** The tool of the draft. */
  tool: 'draw' | 'line' | 'sew';
  /** Remove last point (Backspace, Delete). */
  removeLast: boolean;
  /** Close piece (Draw piece) or Add internal line (Internal line), Enter: true when it is possible now. */
  finish: boolean;
}

interface Tap {
  pointerId: number;
  x: number;
  y: number;
  time: number;
}

export class Tools implements DraftHistory {
  tool: ToolId = $state('select');
  /** Grid snap for new points: UI state, not a command. */
  snap = $state(true);
  /** The outline that the user draws now, as the canvas has it. */
  draft: DraftSnapshot = $state.raw(NO_DRAFT);
  /** Called after a change that the canvas must draw. */
  onchange: () => void = () => {};
  /** The Sew tool (ticket 10, sew-tool.svelte.ts), if the app can sew. */
  sew: SewTool | null = null;

  #host: ToolHost;
  #canvas: ToolCanvas | null = null;
  #now: () => number;
  /** The fingers on the canvas now. */
  #touches = new Set<number>();
  /** The finger that can still be a tap. */
  #tap: Tap | null = null;
  /** Point and curve editing of the Select tool, if the host can edit them. */
  #select: SelectTool | null = null;
  /** The Internal line, Notch and Grainline tools, if the host can add marks. */
  #marks: MarkTools | null = null;

  constructor(
    host: ToolHost,
    now: () => number = () => performance.now(),
    edit: EditHost | null = null,
    marks: MarkHost | null = null,
  ) {
    this.#host = host;
    this.#now = now;
    if (edit) {
      this.#select = new SelectTool(edit, now, hitTolerance);
      this.#select.onchange = () => this.onchange();
    }
    if (marks) {
      this.#marks = new MarkTools(marks, hitTolerance, now);
      this.#marks.onchange = () => this.onchange();
    }
  }

  /** The Select tool's point editing while the Select tool is active, else null. A finger edit drag goes to it (pattern-view.svelte.ts). */
  get selectTool(): SelectTool | null {
    return this.tool === 'select' && this.#select?.attached ? this.#select : null;
  }

  /** The internal line that the user draws now (Internal line tool). */
  get line(): LineDraftSnapshot {
    return this.#marks?.line ?? NO_LINE;
  }

  /** The canvas to use, or null when there is none. `edit` and `marks` are the same canvas, for point editing and the mark tools. */
  attach(canvas: ToolCanvas | null, edit: EditCanvas | null = null, marks: MarkCanvas | null = null): void {
    this.#canvas = canvas;
    canvas?.setSnap(this.snap);
    this.draft = canvas?.draft() ?? NO_DRAFT;
    this.#select?.attach(canvas ? edit : null);
    this.#marks?.attach(canvas ? marks : null);
  }

  setTool(tool: ToolId): void {
    if (tool === this.tool) return;
    this.cancel();
    this.#select?.cancel();
    this.#canvas?.draftLeave();
    this.#marks?.leave();
    this.tool = tool;
    this.onchange();
  }

  setSnap(on: boolean): void {
    this.snap = on;
    this.#canvas?.setSnap(on);
  }

  /** Removes the points of the outline (and of the internal line) that the user draws now, and the Sew tool's side A. */
  cancel(): void {
    this.sew?.cancel();
    this.#marks?.cancel();
    if (!this.#canvas) return;
    this.#canvas.draftClear();
    this.#update();
  }

  /** Removes the last point of the outline (Backspace, Remove last point, Undo). False if there was none. */
  removeLast(): boolean {
    const removed = this.#canvas?.draftBack() ?? false;
    this.#update();
    return removed;
  }

  /** The buttons of the draft overlay now, or null when no draft has points (ticket 43). */
  get draftActions(): DraftActions | null {
    if (this.tool === 'draw' && this.draft.pointCount > 0) return { tool: 'draw', removeLast: true, finish: this.draft.canClose };
    const line = this.line;
    if (this.tool === 'line' && line.pointCount > 0) return { tool: 'line', removeLast: true, finish: line.canFinish };
    const sew = this.sew?.state;
    if (this.tool === 'sew' && sew && (sew.side === 'b' || sew.point)) return { tool: 'sew', removeLast: false, finish: false };
    return null;
  }

  /** Remove last point of the overlay: of the outline or of the internal line. */
  removeLastPoint(): boolean {
    if (this.tool === 'draw') return this.removeLast();
    if (this.tool === 'line') return this.#marks?.removeLast() ?? false;
    return false;
  }

  /** Close piece or Add internal line of the overlay (Enter). False if it is not possible now. */
  finishDraft(): boolean {
    if (this.tool === 'draw') return this.close();
    if (this.tool === 'line') return this.#marks?.finish() ?? false;
    return false;
  }

  get draftUndo(): DraftStep | null {
    if (this.tool === 'draw') return this.draft.pointCount > 0 ? 'point' : null;
    if (this.tool === 'line') return this.line.pointCount > 0 ? 'point' : null;
    if (this.tool === 'sew') return sewStep(this.sew?.state.undo);
    return null;
  }

  get draftRedo(): DraftStep | null {
    if (this.tool === 'draw') return this.draft.canPutBack ? 'point' : null;
    if (this.tool === 'line') return this.line.canPutBack ? 'point' : null;
    if (this.tool === 'sew') return sewStep(this.sew?.state.redo);
    return null;
  }

  /** Undo on the draft: removes its last point, or steps back the Sew tool's last pick. False if there was nothing. */
  undoDraft(): boolean {
    if (this.tool === 'sew') return this.sew?.undo() ?? false;
    return this.removeLastPoint();
  }

  /** Redo on the draft: puts back the point (or the pick) that Undo removed. False if a point was added or the project changed since. */
  redoDraft(): boolean {
    if (this.tool === 'draw') {
      const back = this.#canvas?.draftPutBack() ?? false;
      this.#update();
      return back;
    }
    if (this.tool === 'line') return this.#marks?.putBack() ?? false;
    if (this.tool === 'sew') return this.sew?.redo() ?? false;
    return false;
  }

  /** Reads the drafts again after a change of the project: Redo cannot put a point back after it, and an undo can remove side A. */
  refresh(): void {
    this.sew?.refresh();
    this.#marks?.refresh();
    this.#update();
  }

  /** Closes the outline into a piece (Enter, or a click on the first point). False if it is not possible now. */
  close(): boolean {
    const canvas = this.#canvas;
    const command = canvas?.draftCommand(t('piece.defaultName'));
    if (!canvas || !command) return false;
    const added = this.#host.addPiece(command);
    if (added) canvas.draftClear();
    this.#update();
    return added;
  }

  /** Returns true if the tool takes the pointer (then capture it and prevent its default). Fingers go to navigation; a tap comes at pointerUp. */
  pointerDown(p: ToolPointer): boolean {
    if (p.pointerType === 'touch') {
      this.#touches.add(p.pointerId);
      this.#tap = this.#touches.size === 1 ? { pointerId: p.pointerId, x: p.x, y: p.y, time: this.#now() } : null;
      return false;
    }
    if (p.button !== 0 || !this.#canvas) return false;
    if (this.tool === 'select' && this.#select?.attached) this.#select.pointerDown(p);
    else if (isMarkTool(this.tool) && this.#marks?.attached) return this.#marks.pointerDown(this.tool, p);
    else this.#click(p);
    return true;
  }

  /** `navigating`: navigation used this movement (a pan). */
  pointerMove(p: ToolPointer, navigating = false): void {
    if (p.pointerType === 'touch') {
      const tap = this.#tap;
      if (tap && tap.pointerId === p.pointerId && Math.hypot(p.x - tap.x, p.y - tap.y) > TAP_SLOP) this.#tap = null;
      return;
    }
    if (!navigating && this.#select?.pointerMove(p)) return;
    if (!navigating && this.tool === 'sew') return this.sew?.hover(p);
    if (!navigating && isMarkTool(this.tool) && this.#marks?.pointerMove(this.tool, p)) return;
    if (navigating || this.tool !== 'draw' || !this.#canvas || !this.#host.canEdit) return;
    this.draft = this.#canvas.draftMove(p.x, p.y, hitTolerance(p.pointerType));
    this.onchange();
  }

  pointerUp(p: ToolPointer): void {
    if (p.pointerType !== 'touch') {
      this.#select?.pointerUp(p);
      this.#marks?.pointerUp(p);
      return;
    }
    this.#touches.delete(p.pointerId);
    const tap = this.#tap;
    if (!tap || tap.pointerId !== p.pointerId) return;
    this.#tap = null;
    if (this.#now() - tap.time <= TAP_TIME && Math.hypot(p.x - tap.x, p.y - tap.y) <= TAP_SLOP) this.#click(p);
  }

  /** pointercancel and lost pointer capture: not a tap. */
  pointerCancel(p: Pick<ToolPointer, 'pointerId'>): void {
    this.#select?.pointerCancel(p);
    this.#marks?.pointerCancel(p);
    this.#touches.delete(p.pointerId);
    if (this.#tap?.pointerId === p.pointerId) this.#tap = null;
  }

  /** The mouse or the pen left the canvas: no rubber band. */
  pointerLeave(p: Pick<ToolPointer, 'pointerType'>): void {
    if (p.pointerType !== 'touch' && this.tool === 'sew') return this.sew?.leave();
    if (p.pointerType !== 'touch' && this.tool === 'line') this.#marks?.leave();
    if (p.pointerType === 'touch' || this.tool !== 'draw' || !this.#canvas) return;
    this.#canvas.draftLeave();
    this.onchange();
  }

  /** A context menu opens at (x, y): the piece there is the selection for its commands. */
  contextMenu(x: number, y: number): void {
    if (!this.#canvas) return;
    const piece = this.#canvas.pieceAt(x, y, hitTolerance('pen'));
    if (piece === undefined) this.#host.select([]);
    else if (!this.#host.selected.includes(piece)) this.#host.select([piece]);
  }

  /** Esc cancels the outline, Enter closes it, Backspace or Delete removes its last point. Returns true if it used the key. */
  keydown(event: KeyboardEvent): boolean {
    if (event.defaultPrevented || event.repeat || isShortcutBlocked(event.target)) return false;
    if (this.#select?.keydown(event)) return true;
    if (this.tool === 'sew' && this.sew?.keydown(event)) return true;
    if (this.#marks?.keydown(this.tool, event)) return true;
    if (event.ctrlKey || event.metaKey || event.altKey || !this.#canvas || this.draft.pointCount === 0) return false;
    switch (event.key) {
      case 'Escape':
        this.cancel();
        return true;
      case 'Enter':
        if (this.draft.canClose) this.close();
        return true;
      case 'Backspace':
      case 'Delete':
        this.removeLast();
        return true;
      default:
        return false;
    }
  }

  #click(p: ToolPointer) {
    const canvas = this.#canvas;
    if (!canvas) return;
    if (this.tool === 'sew') {
      this.sew?.tap(p);
      return;
    }
    if (this.tool === 'draw') {
      if (!this.#host.canEdit) return;
      if (canvas.draftClick(p.x, p.y, hitTolerance(p.pointerType)) === 'close') this.close();
      else this.#update();
      return;
    }
    if (isMarkTool(this.tool)) {
      this.#marks?.click(this.tool, p);
      return;
    }
    if (this.#select?.attached) {
      this.#select.tap(p);
      return;
    }
    const piece = canvas.pieceAt(p.x, p.y, hitTolerance(p.pointerType));
    const selected = this.#host.selected;
    if (p.ctrlKey || p.metaKey) {
      if (piece !== undefined) {
        this.#host.select(selected.includes(piece) ? selected.filter((id) => id !== piece) : [...selected, piece]);
      }
    } else if (p.shiftKey) {
      if (piece !== undefined) this.#host.select([...selected, piece]);
    } else {
      this.#host.select(piece === undefined ? [] : [piece]);
    }
  }

  #update() {
    this.draft = this.#canvas?.draft() ?? NO_DRAFT;
    this.onchange();
  }
}

function sewStep(step: SewStep | null | undefined): DraftStep | null {
  return step === 'point' ? 'sewPoint' : step === 'edge' ? 'sewEdge' : null;
}
