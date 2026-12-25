// The engine as the UI sees it. The UI reads `snapshot` and changes the project only with
// `dispatch(command)`. The engine runs on the main thread, so dispatch is synchronous.
import { toast } from '@toile/ui';
import type { Command, Drafting, Pattern, SampleNames, Snapshot, TechPack } from './generated/toile_web.js';
import { DetachGate } from './design/detach.svelte.js';
import { errorText, t } from './i18n/i18n.svelte.js';
import { removedFoldsMessage } from './fold/fold.js';
import { removedSeamsMessage } from './seams.svelte.js';
import { deletedMessage } from './deleted.js';

export type { Command, Snapshot, ProjectSnapshot } from './generated/toile_web.js';

/** The part of the wasm `Engine` class that the app uses. Tests can give their own. */
export interface EngineCore {
  snapshot(): Snapshot;
  dispatch(command: Command): Snapshot;
  /** The open project as a .toile file, or undefined if no project is open. */
  save(): Uint8Array | undefined;
  /** Opens a .toile file in place of the open project. Throws an Error (`key` and `values`: the message for the user; `detail` for the console). */
  load(bytes: Uint8Array): Snapshot;
  /** The .toile file of a sample project (`toile_engine::sample`) with these names, or undefined if there is no sample with this key. */
  sample(key: string, names: SampleNames): Uint8Array | undefined;
  /** The pieces to print (v2 ticket 09): each live design at the given sizes of its size chart, or at its own size (null). Changes nothing. Throws an Error (`key`, `values`). */
  patternData(sizes?: string[] | null): Pattern;
  /** The drafting steps of a design (v2 ticket 14), or null: a detached design has none. Changes nothing. */
  drafting?(design: number): Drafting | null;
  /** The data of a design's tech pack (v2 ticket 13). Changes nothing. Throws an Error (`key`, `values`), for a detached design too. */
  techPack?(design: number): TechPack;
  /** True if the app must ask before `command`: it takes a design off its template (v2 ticket 15). Changes nothing. */
  detaches?(command: Command): boolean;
  /** dispatch for a command that the user said yes to: the design leaves its template in the same undo step. */
  dispatchOffTemplate?(command: Command): Snapshot;
  lostSeams?(): number;
}

export type EngineStatus = 'loading' | 'ready' | 'failed';

export class EngineStore {
  status: EngineStatus = $state('loading');
  /** The state after the last command. Null until the engine is ready. */
  snapshot: Snapshot | null = $state.raw(null);
  #core: EngineCore | null = null;
  /** The question before a change that takes a design off its template (v2 ticket 15, design/detach.svelte.ts). */
  readonly detach = new DetachGate({
    snapshot: () => this.snapshot,
    detaches: (command) => this.#detaches(command),
    apply: (command, quiet, confirmed) => this.#apply(command, quiet, confirmed),
  });

  /** Changes when another project is open: what the UI keeps of a project is for one. */
  opened = $state(0);

  /** The engine object, for the canvases (they read the project in Rust). Null unless ready. */
  get core(): EngineCore | null {
    return this.#core;
  }

  /** Starts the engine. On an error, the status is `failed` and a message shows. */
  async load(open: () => Promise<EngineCore>): Promise<void> {
    try {
      const core = await open();
      this.snapshot = core.snapshot();
      this.#core = core;
      this.status = 'ready';
    } catch (error) {
      this.#fail('engine.notStarted', error);
    }
  }

  /**
   * Sends one command to the engine. Returns false if the engine is not ready or refuses the
   * command, or if the command waits for the answer to "leave the template?" (v2 ticket 15):
   * `later` then runs after a yes, for what the sender does after a command.
   */
  dispatch(command: Command, later?: () => void): boolean {
    return this.detach.send(command, false, later);
  }

  /**
   * Sends a live edit (one pointer move of a drag). As dispatch, but a refused command shows no
   * message: the edit stops at the last valid position, and the next move tries again.
   */
  tryDispatch(command: Command): boolean {
    return this.detach.send(command, true);
  }

  /** How many seams the last command, a join, could not keep (v2 ticket 28). */
  lostSeams(): number {
    return this.#core?.lostSeams?.() ?? 0;
  }

  #detaches(command: Command): boolean {
    try {
      return this.#core?.detaches?.(command) ?? false;
    } catch (error) {
      if (error instanceof WebAssembly.RuntimeError) this.crash(error);
      else console.error(error);
      return false;
    }
  }

  #apply(command: Command, quiet: boolean, confirmed = false): boolean {
    if (!this.#core) return false;
    try {
      const before = this.snapshot;
      const off = confirmed ? this.#core.dispatchOffTemplate?.bind(this.#core) : undefined;
      this.snapshot = off ? off(command) : this.#core.dispatch(command);
      if (command.type === 'newProject') this.opened++;
      // A delete can remove seams with their points or pieces: say so (seams.svelte.ts).
      const removed = removedSeamsMessage(command, before, this.snapshot, this.lostSeams());
      if (removed) toast(removed);
      const fold = removedFoldsMessage(command, before, this.snapshot);
      if (fold) toast(fold);
      // A delete says what went, and an edit the darts and pleats that it removed (ticket 47), with
      // Undo while nothing else changed (ticket 62).
      const deleted = deletedMessage(command, before, this.snapshot);
      if (deleted) {
        const revision = this.snapshot.revision;
        toast(deleted, {
          action: {
            label: t('history.undo'),
            run: () => {
              if (this.snapshot?.revision === revision) this.dispatch({ type: 'undo' });
            },
          },
        });
      }
      return true;
    } catch (error) {
      // A Rust panic shows as a RuntimeError ("unreachable"). After a panic the engine state is not safe.
      if (error instanceof WebAssembly.RuntimeError) {
        this.#core = null;
        this.#fail('engine.stopped', error);
      } else if (!quiet) {
        console.error(error);
        toast(errorText(error, 'engine.refused'), { tone: 'danger' });
      }
      return false;
    }
  }

  /** The open project as a .toile file. Null if no project is open or the engine is not ready. */
  save(): Uint8Array | null {
    if (!this.#core) return null;
    try {
      return this.#core.save() ?? null;
    } catch (error) {
      if (error instanceof WebAssembly.RuntimeError) this.crash(error);
      else console.error(error);
      return null;
    }
  }

  /**
   * Opens a .toile file in place of the open project (not an undo step: the history is cleared).
   * Throws an Error with a message for the user (`key`, `values`) if the file cannot open; then nothing changes.
   */
  open(bytes: Uint8Array): void {
    if (!this.#core) throw Object.assign(new Error('The engine is not ready.'), { key: 'engine.notReady' });
    try {
      this.snapshot = this.#core.load(bytes);
      this.opened++;
      this.detach.clear();
    } catch (error) {
      if (error instanceof WebAssembly.RuntimeError) this.crash(error);
      throw error;
    }
  }

  /** The .toile file of a sample project with these names. Null if there is no such sample or the engine is not ready. */
  sample(key: string, names: SampleNames): Uint8Array | null {
    if (!this.#core) return null;
    try {
      return this.#core.sample(key, names) ?? null;
    } catch (error) {
      if (error instanceof WebAssembly.RuntimeError) this.crash(error);
      else console.error(error);
      return null;
    }
  }

  /** Stops the engine after a Rust panic outside dispatch (a canvas). Its state is not safe after that. */
  crash(error: unknown): void {
    if (this.status === 'failed') return;
    this.#core = null;
    this.#fail('engine.stopped', error);
  }

  #fail(key: 'engine.notStarted' | 'engine.stopped', error: unknown) {
    console.error(error);
    this.status = 'failed';
    toast(t(key), { tone: 'danger' });
  }
}
