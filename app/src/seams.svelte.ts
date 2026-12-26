// The seams of the project in the UI (ticket 10): the seam selection (UI state, not a command, not
// in the undo history) and the seam commands (sew, flip, delete). The 2D canvas draws the selected
// seams in the selection color (PatternView.setSeamSelection); the inspector lists the seams
// (SeamsPanel.svelte). The Sew tool (pattern/sew-tool.svelte.ts) sends its addSeam here.
import { t } from './i18n/i18n.svelte.js';
import { isShortcutBlocked } from '@toile/ui';
import type { Command, EngineStore, Snapshot } from './engine.svelte.js';
import type { PieceId, SeamId, SeamSnapshot } from './generated/toile_web.js';
import type { SewHost } from './pattern/sew-tool.svelte.js';

export class Seams implements SewHost {
  #store: () => EngineStore;
  /** Can keep IDs that are not in the project now (after an undo), as the piece selection. */
  #selected: SeamId[] = $state([]);

  constructor(engine: () => EngineStore) {
    this.#store = engine;
  }

  get #engine(): EngineStore {
    return this.#store();
  }

  /** True if the engine is ready and a project is open. */
  get canEdit(): boolean {
    return this.#engine.status === 'ready' && this.#engine.snapshot?.project != null;
  }

  /** The seams of the open project, in the order they were made. */
  get list(): SeamSnapshot[] {
    return this.#engine.snapshot?.project?.seams ?? [];
  }

  /** The selected seams that are in the project, in list order. */
  readonly selectedSeams: SeamSnapshot[] = $derived.by(() => {
    const ids = new Set(this.#selected);
    return this.list.filter((seam) => ids.has(seam.id));
  });

  readonly selected: SeamId[] = $derived(this.selectedSeams.map((seam) => seam.id));

  /** The name of a piece of the project ("Piece 1"), for the seams list. */
  pieceName(id: PieceId): string {
    return this.#engine.snapshot?.project?.pieces.find((piece) => piece.id === id)?.name ?? '';
  }

  select(seams: SeamId[]): void {
    this.#selected = [...new Set(seams)];
  }

  clearSelection(): void {
    this.#selected = [];
  }

  /** Sends the addSeam command of the Sew tool and selects the new seam. False if the engine refused it (it shows why). */
  sew(command: Command): boolean {
    const before = new Set(this.list.map((seam) => seam.id));
    const select = () => this.select(this.list.filter((seam) => !before.has(seam.id)).map((seam) => seam.id));
    // After the yes to "leave the template?" (v2 ticket 15) too.
    if (!this.#engine.dispatch(command, select)) return false;
    select();
    return true;
  }

  /** Changes the direction of side B of a seam. */
  flip(seam: SeamId): boolean {
    return this.#engine.dispatch({ type: 'flipSeam', seam });
  }

  /** Sets the fold angle of a seam (v2 ticket 25): positive toward the right side, negative inside. */
  setFold(seam: SeamId, angle: number): boolean {
    return this.#engine.dispatch({ type: 'setSeamFold', seam, angle });
  }

  /** Deletes the selected seams (one undo step). */
  deleteSelected(): boolean {
    const seams = this.selected;
    return seams.length > 0 && this.#engine.dispatch({ type: 'deleteSeams', seams });
  }

  /**
   * Delete or Backspace deletes the selected seams when no piece is selected (with a piece
   * selected, the key is the Editor's). Esc clears the seam selection. Returns true if it used the
   * key (then prevent its default). The seams list handles its own keys.
   */
  keydown(event: KeyboardEvent, piecesSelected: boolean): boolean {
    if (event.defaultPrevented || event.repeat || isShortcutBlocked(event.target, event)) return false;
    if (event.ctrlKey || event.metaKey || event.altKey || this.selected.length === 0) return false;
    if ((event.key === 'Delete' || event.key === 'Backspace') && !piecesSelected) {
      this.deleteSelected();
      return true;
    }
    if (event.key === 'Escape') {
      this.clearSelection();
      return true;
    }
    return false;
  }
}

/**
 * The message after a command that removed seams together with their points or pieces (a seam
 * goes when a point at an end of a side is deleted): "Toile removed 1 seam." Null for other changes,
 * and for undo, redo and the seam commands (the person sees what they did). Null for the commands of
 * designs too: another design on screen has other seams, and a template makes its own seams again
 * (a T-shirt without sleeves).
 */
export function removedSeamsMessage(command: Command, before: Snapshot | null, after: Snapshot | null, lost = 0): string | null {
  if (['undo', 'redo', 'newProject', 'deleteSeams', 'addSeam', 'flipSeam', 'setDetailOption'].includes(command.type) || command.type.includes('Design')) return null;
  const now = new Set((after?.project?.seams ?? []).map((seam) => seam.id));
  // A join makes seams one again, so only the engine knows which of those that went are lost.
  const removed = command.type === 'joinSeam' ? lost : (before?.project?.seams ?? []).filter((seam) => !now.has(seam.id)).length;
  if (removed === 0) return null;
  return t('seams.removed', { count: removed });
}
