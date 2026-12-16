// Editing the project from the UI: the selection, and the commands on it (undo, redo, rename,
// delete). The selection is UI state: it is not a command and not in the undo history. The 2D
// canvas draws it (PatternView.setSelection) and the pieces list shows it.
import { isShortcutBlocked } from '@toile/ui';
import type { EngineStore } from './engine.svelte.js';
import type { Command, PieceId, PieceSnapshot } from './generated/toile_web.js';
import type { ToolHost } from './pattern/tools.svelte.js';
import { isApple, isModShiftShortcut, isModShortcut } from './shortcuts.js';

export class Editor implements ToolHost {
  #store: () => EngineStore;
  /** Can keep IDs that are not in the project now (after an undo): `selected` leaves them out, and a redo selects them again. */
  #selection: PieceId[] = $state([]);

  /** `engine` gives the engine store (a function, so a component can pass its prop). */
  constructor(engine: () => EngineStore) {
    this.#store = engine;
  }

  get #engine(): EngineStore {
    return this.#store();
  }

  /** The pieces of the open project, in drawing order. */
  get pieces(): PieceSnapshot[] {
    return this.#engine.snapshot?.project?.pieces ?? [];
  }

  /** True if the engine is ready and a project is open. */
  get canEdit(): boolean {
    return this.#engine.status === 'ready' && this.#engine.snapshot?.project != null;
  }

  /** The selected pieces that are in the project, in list order. */
  readonly selectedPieces: PieceSnapshot[] = $derived.by(() => {
    const ids = new Set(this.#selection);
    return this.pieces.filter((piece) => ids.has(piece.id));
  });

  readonly selected: PieceId[] = $derived(this.selectedPieces.map((piece) => piece.id));

  /** What Undo reverts ("Add piece"), or null. */
  get undoLabel(): string | null {
    return this.#engine.snapshot?.undo ?? null;
  }

  /** What Redo does again, or null. */
  get redoLabel(): string | null {
    return this.#engine.snapshot?.redo ?? null;
  }

  get canUndo(): boolean {
    return this.#engine.status === 'ready' && this.undoLabel !== null;
  }

  get canRedo(): boolean {
    return this.#engine.status === 'ready' && this.redoLabel !== null;
  }

  select(pieces: PieceId[]): void {
    this.#selection = [...new Set(pieces)];
  }

  clearSelection(): void {
    this.#selection = [];
  }

  undo(): boolean {
    return this.canUndo && this.#engine.dispatch({ type: 'undo' });
  }

  redo(): boolean {
    return this.canRedo && this.#engine.dispatch({ type: 'redo' });
  }

  /** Sends an addPiece command and selects the new piece. False if the engine refused it. */
  addPiece(command: Command): boolean {
    const before = new Set(this.pieces.map((piece) => piece.id));
    if (!this.#engine.dispatch(command)) return false;
    this.select(this.pieces.filter((piece) => !before.has(piece.id)).map((piece) => piece.id));
    return true;
  }

  /** False if the engine refused the name (it shows why). */
  rename(piece: PieceId, name: string): boolean {
    return this.#engine.dispatch({ type: 'renamePiece', piece, name });
  }

  /** Deletes the selected pieces (one undo step). */
  deleteSelected(): boolean {
    const pieces = this.selected;
    return pieces.length > 0 && this.#engine.dispatch({ type: 'deletePieces', pieces });
  }

  /**
   * The edit shortcuts: Mod+Z undo, Shift+Mod+Z (and Ctrl+Y off Apple devices) redo, Delete or
   * Backspace deletes the selected pieces, Esc clears the selection. Returns true if it used the
   * key (then prevent its default).
   */
  keydown(event: KeyboardEvent): boolean {
    if (event.defaultPrevented || event.repeat || isShortcutBlocked(event.target)) return false;
    if (isModShortcut(event, 'z')) {
      this.undo();
      return true;
    }
    if (isModShiftShortcut(event, 'z') || (!isApple && isModShortcut(event, 'y'))) {
      this.redo();
      return true;
    }
    const plain = !event.ctrlKey && !event.metaKey && !event.altKey;
    if (plain && (event.key === 'Delete' || event.key === 'Backspace') && this.selected.length > 0) {
      return this.deleteSelected();
    }
    if (plain && event.key === 'Escape' && this.selected.length > 0) {
      this.clearSelection();
      return true;
    }
    return false;
  }
}
