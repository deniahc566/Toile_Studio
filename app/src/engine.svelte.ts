// The engine as the UI sees it. The UI reads `snapshot` and changes the project only with
// `dispatch(command)`. The engine runs on the main thread, so dispatch is synchronous.
import { toast } from '@toile/ui';
import type { Command, Snapshot } from './generated/toile_web.js';

export type { Command, Snapshot, ProjectSnapshot } from './generated/toile_web.js';

/** The part of the wasm `Engine` class that the app uses. Tests can give their own. */
export interface EngineCore {
  snapshot(): Snapshot;
  dispatch(command: Command): Snapshot;
}

export type EngineStatus = 'loading' | 'ready' | 'failed';

export class EngineStore {
  status: EngineStatus = $state('loading');
  /** The state after the last command. Null until the engine is ready. */
  snapshot: Snapshot | null = $state.raw(null);
  #core: EngineCore | null = null;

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
      this.#fail('The engine did not start. Reload the page.', error);
    }
  }

  /** Sends one command to the engine. Returns false if the engine is not ready or refuses the command. */
  dispatch(command: Command): boolean {
    return this.#send(command, false);
  }

  /**
   * Sends a live edit (one pointer move of a drag). As dispatch, but a refused command shows no
   * message: the edit stops at the last valid position, and the next move tries again.
   */
  tryDispatch(command: Command): boolean {
    return this.#send(command, true);
  }

  #send(command: Command, quiet: boolean): boolean {
    if (!this.#core) return false;
    try {
      this.snapshot = this.#core.dispatch(command);
      return true;
    } catch (error) {
      // A Rust panic shows as a RuntimeError ("unreachable"). After a panic the engine state is not safe.
      if (error instanceof WebAssembly.RuntimeError) {
        this.#core = null;
        this.#fail('The engine stopped. Reload the page.', error);
      } else if (!quiet) {
        console.error(error);
        toast(error instanceof Error ? error.message : String(error), { tone: 'danger' });
      }
      return false;
    }
  }

  /** Stops the engine after a Rust panic outside dispatch (a canvas). Its state is not safe after that. */
  crash(error: unknown): void {
    if (this.status === 'failed') return;
    this.#core = null;
    this.#fail('The engine stopped. Reload the page.', error);
  }

  #fail(message: string, error: unknown) {
    console.error(error);
    this.status = 'failed';
    toast(message, { tone: 'danger' });
  }
}
