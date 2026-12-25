// The tools of the 2D canvas: what a click, a tap or a key does. Select picks pieces; Draw
// places points and closes the outline into a piece.
//
// The logic that needs the pattern is in Rust (PatternCanvas): hit testing, grid snap, and the
// outline that the user draws now (the "draft", UI state that the canvas draws). This class
// decides which pointer is a click or a tap and sends it there. Only the finished outline is a
// command (`addPiece`, one undo step).
//
// A draft without a keyboard (ticket 43): `activeDraft` is the draft of the active tool (the
// outline, the internal line or the Sew tool's side A) as one object: the buttons of the 2D pane's
// overlay with their keys (DraftActions.svelte; `keydown` runs the same actions), and what Undo and
// Redo do to it (the Editor asks it before it undoes a command). Redo puts a point back only while
// nothing else changed: no new point, the same project revision (Rust, RedoStack).
//
// Pointers: the mouse and the pen click with the primary button (Space + drag and the middle
// button pan; see navigation.ts). A finger always pans and pinches; a short tap without movement
// is a click. The pointer policy (input/pointer-policy.svelte.ts) decides before: in pen mode a
// finger never reaches the tools, a palm reaches nothing, and a long press opens the context menu.
//
// With an EditHost and an EditCanvas, the Select tool also edits points and curves: see
// select-tool.ts (ticket 05). With a MarkHost and a MarkCanvas, the Internal line, Notch and
// Grainline tools work: see mark-tools.svelte.ts (ticket 08). The Sew tool is sew-tool.svelte.ts
// (ticket 10). With a DartHost and a DartCanvas, the Dart and Pleat tools work: see
// dart-tools.svelte.ts (ticket 47).
import { t, type MessageKey } from '../i18n/i18n.svelte.js';
import { isShortcutBlocked } from '@toile/ui';
import type { Command, DraftClick, DraftSnapshot, LineDraftSnapshot, PieceId, SewStep } from '../generated/toile_web.js';
import { deleteShortcutLabel, enterShortcutLabel } from '../shortcuts.js';
import type { PenData } from '../input/pointer-policy.svelte.js';
import { DartTools, isDartTool, type DartCanvas, type DartHost, type DartToolId } from './dart-tools.svelte.js';
import { MarkTools, NO_LINE, isMarkTool, type MarkCanvas, type MarkHost, type MarkToolId } from './mark-tools.svelte.js';
import { sameFields } from './same.js';
import { SelectTool, type EditCanvas, type EditHost } from './select-tool.js';
import type { SewTool } from './sew-tool.svelte.js';

export type ToolId = 'select' | 'draw' | 'sew' | MarkToolId | DartToolId;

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
  /**
   * Sends the addPiece command and selects the new piece. False if the engine refused it (it shows
   * why) or if it waits for an answer (v2 ticket 15): `later` runs when it is added after a yes.
   */
  addPiece(command: Command, later?: () => void): boolean;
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

/** A tool with a draft (ticket 43): also the Dart tool while its press is down (ticket 47: Cancel). */
export type DraftTool = 'draw' | 'line' | 'cut' | 'sew' | 'dart';

/** One button of the draft overlay, and the keys that do the same (ticket 43). */
export interface DraftAction {
  readonly id: 'removeLast' | 'cancel' | 'finish';
  /** The button's text, a key of the catalogs. */
  readonly label: MessageKey;
  /** The keys (KeyboardEvent.key) that do it. */
  readonly keys: readonly string[];
  /** The key in the tooltip: "Esc", "⌫" or "Del", "↩" or "Enter". */
  readonly shortcut: string;
  /** False when it is not possible now (Close piece with fewer than 3 points): no button, and its key does nothing. */
  readonly enabled: boolean;
  run(): void;
}

/** The draft of the active tool (ticket 43), the same shape for each tool: its overlay, its keys, and what Undo and Redo do to it. */
export interface ActiveDraft {
  readonly tool: DraftTool;
  /** True while the draft has points (the Sew tool: a pick): the overlay shows and the keys act on it. */
  readonly open: boolean;
  /** Remove last point (not the Sew tool), Cancel, and Close piece or Add internal line (not the Sew tool), in this order. */
  readonly actions: readonly DraftAction[];
  /** What Undo takes from the draft, a key of the catalogs ("draft.point"); null: Undo undoes a command. */
  readonly undoLabel: MessageKey | null;
  /** What Redo puts back in the draft; null: Redo redoes a command. */
  readonly redoLabel: MessageKey | null;
  undo(): boolean;
  redo(): boolean;
}

/** The undo and redo labels of the Sew tool's steps (SewSnapshot.undo, .redo). */
const SEW_STEPS: Record<SewStep, MessageKey> = { edge: 'draft.sewEdge', point: 'draft.sewPoint' };

function removeLastAction(run: () => void): DraftAction {
  return { id: 'removeLast', label: 'draft.removeLast', keys: ['Backspace', 'Delete'], shortcut: deleteShortcutLabel(), enabled: true, run };
}

function cancelAction(run: () => void): DraftAction {
  return { id: 'cancel', label: 'common.cancel', keys: ['Escape'], shortcut: 'Esc', enabled: true, run };
}

function finishAction(label: MessageKey, enabled: boolean, run: () => void): DraftAction {
  return { id: 'finish', label, keys: ['Enter'], shortcut: enterShortcutLabel(), enabled, run };
}

interface Tap {
  pointerId: number;
  x: number;
  y: number;
  time: number;
}

export class Tools {
  tool: ToolId = $state('select');
  /** Grid snap for new points: UI state, not a command. */
  snap = $state(true);
  /** The outline that the user draws now, as the canvas has it. */
  draft: DraftSnapshot = $state.raw(NO_DRAFT);
  /** Called after a change that the canvas must draw. */
  onchange: () => void = () => {};
  /** A panel that asks for places on the pattern (v2 ticket 29): a press, a drag and a tap go to it, not to the tool. */
  picker: ((p: ToolPointer, drag: boolean) => void) | null = null;
  /** Whether a drag of one finger from `p` goes to `picker`, not to the view. */
  pickerGrabs: ((p: ToolPointer) => boolean) | null = null;
  /** The pointer whose drag goes to `picker`. */
  #picking: number | null = null;
  /** `picker` as a tool for a drag that the pointer policy gives to the tools (also of a finger). */
  readonly pickDrag = {
    dragEditsAt: (p: ToolPointer): boolean => this.pickerGrabs?.(p) ?? false,
    pointerDown: (p: ToolPointer): void => {
      this.#picking = p.pointerId;
      this.picker?.(p, false);
    },
    pointerMove: (p: ToolPointer): void => {
      if (this.#picking === p.pointerId) this.picker?.(p, true);
    },
    pointerUp: (_p: ToolPointer): void => void (this.#picking = null),
    pointerCancel: (_p: Pick<ToolPointer, 'pointerId'>): void => void (this.#picking = null),
  };
  /** The Sew tool (ticket 10, sew-tool.svelte.ts), if the app can sew. */
  sew: SewTool | null = $state.raw(null);
  /** The draft of the active tool, or null for a tool without one (Select, Notch, Grainline). */
  readonly activeDraft: ActiveDraft | null = $derived.by(() => this.#draftOf(this.tool));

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
  /** The Dart and Pleat tools, if the host can add them (ticket 47). */
  #darts: DartTools | null = null;

  constructor(
    host: ToolHost,
    now: () => number = () => performance.now(),
    edit: EditHost | null = null,
    marks: MarkHost | null = null,
    darts: DartHost | null = null,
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
    if (darts) {
      this.#darts = new DartTools(darts, hitTolerance);
      this.#darts.onchange = () => this.onchange();
    }
  }

  /** The Select tool's point editing while the Select tool is active, else null. A finger edit drag goes to it (pattern-view.svelte.ts). */
  get selectTool(): SelectTool | null {
    return this.tool === 'select' && !this.picker && this.#select?.attached ? this.#select : null;
  }

  /** The internal line that the user draws now (Internal line tool). */
  get line(): LineDraftSnapshot {
    return this.#marks?.line ?? NO_LINE;
  }

  /** The canvas to use, or null when there is none. `edit`, `marks` and `darts` are the same canvas, for point editing, the mark tools and the Dart and Pleat tools. */
  attach(
    canvas: ToolCanvas | null,
    edit: EditCanvas | null = null,
    marks: MarkCanvas | null = null,
    darts: DartCanvas | null = null,
  ): void {
    this.#canvas = canvas;
    canvas?.setSnap(this.snap);
    this.#setDraft(canvas?.draft() ?? NO_DRAFT);
    this.#select?.attach(canvas ? edit : null);
    this.#marks?.attach(canvas ? marks : null);
    this.#darts?.attach(canvas ? darts : null);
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

  /** Removes the points of the outline (and of the internal line) that the user draws now, the Sew tool's side A and the Dart tool's press. */
  cancel(): void {
    this.sew?.cancel();
    this.#marks?.cancel();
    this.#darts?.cancel();
    if (!this.#canvas) return;
    this.#canvas.draftClear();
    this.#update();
  }

  /**
   * Reads the active tool's draft again after a change of the project: Redo cannot put a point
   * back after it, and an undo can remove side A. Nothing for the other tools (a drag of the
   * Select or Grainline tool changes the project at each frame).
   */
  refresh(): void {
    if (this.tool === 'sew') this.sew?.refresh();
    else if ((this.tool === 'line' || this.tool === 'cut') && this.line.canPutBack) this.#marks?.refresh();
    else if (this.tool === 'draw' && this.draft.canPutBack) this.#update();
  }

  /** Closes the outline into a piece (Enter, or a click on the first point). False if it is not possible now. */
  close(): boolean {
    const canvas = this.#canvas;
    const command = canvas?.draftCommand(t('piece.defaultName'));
    if (!canvas || !command) return false;
    const clear = () => {
      canvas.draftClear();
      this.#update();
    };
    const added = this.#host.addPiece(command, clear);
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
    if (this.picker) {
      this.#picking = p.pointerId;
      this.picker(p, false);
      return true;
    }
    if (this.tool === 'select' && this.#select?.attached) this.#select.pointerDown(p);
    else if (isMarkTool(this.tool) && this.#marks?.attached) return this.#marks.pointerDown(this.tool, p);
    else if (isDartTool(this.tool) && this.#darts?.attached) return this.#darts.pointerDown(this.tool, p);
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
    if (this.picker) {
      if (!navigating && this.#picking === p.pointerId) this.picker(p, true);
      return;
    }
    if (!navigating && this.#select?.pointerMove(p)) return;
    if (!navigating && this.#darts?.pointerMove(p)) return;
    if (!navigating && this.tool === 'sew') return this.sew?.hover(p);
    if (!navigating && isMarkTool(this.tool) && this.#marks?.pointerMove(this.tool, p)) return;
    if (navigating || this.tool !== 'draw' || !this.#canvas || !this.#host.canEdit) return;
    this.#setDraft(this.#canvas.draftMove(p.x, p.y, hitTolerance(p.pointerType)));
    this.onchange();
  }

  pointerUp(p: ToolPointer): void {
    this.#picking = null;
    if (p.pointerType !== 'touch') {
      this.#select?.pointerUp(p);
      this.#marks?.pointerUp(p);
      this.#darts?.pointerUp(p);
      return;
    }
    this.#touches.delete(p.pointerId);
    const tap = this.#tap;
    if (!tap || tap.pointerId !== p.pointerId) return;
    this.#tap = null;
    if (this.#now() - tap.time <= TAP_TIME && Math.hypot(p.x - tap.x, p.y - tap.y) <= TAP_SLOP) {
      if (this.picker) this.picker(p, false);
      else this.#click(p);
    }
  }

  /** pointercancel and lost pointer capture: not a tap. */
  pointerCancel(p: Pick<ToolPointer, 'pointerId'>): void {
    this.#select?.pointerCancel(p);
    this.#marks?.pointerCancel(p);
    this.#darts?.pointerCancel(p);
    this.#picking = null;
    this.#touches.delete(p.pointerId);
    if (this.#tap?.pointerId === p.pointerId) this.#tap = null;
  }

  /** The mouse or the pen left the canvas: no rubber band. */
  pointerLeave(p: Pick<ToolPointer, 'pointerType'>): void {
    if (p.pointerType !== 'touch' && this.tool === 'sew') return this.sew?.leave();
    if (p.pointerType !== 'touch' && (this.tool === 'line' || this.tool === 'cut')) this.#marks?.leave();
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

  /**
   * The keys of the draft (its overlay's actions): Esc cancels it, Enter closes the outline or adds
   * the internal line, Backspace or Delete removes the last point. Returns true if it used the key.
   */
  keydown(event: KeyboardEvent): boolean {
    if (event.defaultPrevented || event.repeat || isShortcutBlocked(event.target, event)) return false;
    if (this.#select?.keydown(event)) return true;
    if (this.#marks?.keydown(event)) return true;
    if (this.#darts?.keydown(event)) return true;
    if (event.ctrlKey || event.metaKey || event.altKey) return false;
    const draft = this.activeDraft;
    const action = draft?.open ? draft.actions.find((a) => a.keys.includes(event.key)) : undefined;
    if (!action) return false;
    if (action.enabled) action.run();
    return true;
  }

  #draftOf(tool: ToolId): ActiveDraft | null {
    const cancel = cancelAction(() => this.cancel());
    switch (tool) {
      case 'draw': {
        const draft = this.draft;
        return {
          tool,
          open: draft.pointCount > 0,
          actions: [removeLastAction(() => this.#removeOutlinePoint()), cancel, finishAction('draft.closePiece', draft.canClose, () => this.close())],
          undoLabel: draft.pointCount > 0 ? 'draft.point' : null,
          redoLabel: draft.canPutBack ? 'draft.point' : null,
          undo: () => this.#removeOutlinePoint(),
          redo: () => this.#putBackOutlinePoint(),
        };
      }
      case 'line':
      case 'cut': {
        const marks = this.#marks;
        if (!marks) return null;
        const line = marks.line;
        return {
          tool,
          open: line.pointCount > 0,
          actions: [
            removeLastAction(() => marks.removeLast()),
            cancel,
            finishAction(tool === 'cut' ? 'tool.cut' : 'undo.addInternalLine', line.canFinish, () => marks.finish(tool === 'cut')),
          ],
          undoLabel: line.pointCount > 0 ? 'draft.point' : null,
          redoLabel: line.canPutBack ? 'draft.point' : null,
          undo: () => marks.removeLast(),
          redo: () => marks.putBack(),
        };
      }
      case 'dart': {
        // The press of the Dart tool (a drag to the apex): Cancel stops it without a dart.
        const darts = this.#darts;
        if (!darts) return null;
        return {
          tool,
          open: darts.pressing,
          actions: [cancel],
          undoLabel: null,
          redoLabel: null,
          undo: () => false,
          redo: () => false,
        };
      }
      case 'sew': {
        const sew = this.sew;
        if (!sew) return null;
        const state = sew.state;
        return {
          tool,
          open: sew.picking,
          actions: [cancel],
          undoLabel: state.undo ? SEW_STEPS[state.undo] : null,
          redoLabel: state.redo ? SEW_STEPS[state.redo] : null,
          undo: () => sew.undo(),
          redo: () => sew.redo(),
        };
      }
      default:
        return null;
    }
  }

  #removeOutlinePoint(): boolean {
    const removed = this.#canvas?.draftBack() ?? false;
    this.#update();
    return removed;
  }

  #putBackOutlinePoint(): boolean {
    const back = this.#canvas?.draftPutBack() ?? false;
    this.#update();
    return back;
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
    if (isDartTool(this.tool)) {
      this.#darts?.click(this.tool, p);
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
    this.#setDraft(this.#canvas?.draft() ?? NO_DRAFT);
    this.onchange();
  }

  /** A hover changes at most `closing`: the state changes only when a value does. */
  #setDraft(next: DraftSnapshot) {
    if (!sameFields(next, this.draft)) this.draft = next;
  }
}

