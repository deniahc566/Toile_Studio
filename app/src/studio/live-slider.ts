// A slider of the design editor (v2 ticket 04): while it moves, each value is a live edit of one
// gesture (one undo step at the end), and the pieces mesh coarse, so the cloth follows the slider
// with about a quarter of the vertices. When it stops (the pointer lifts, or a key set the value),
// the gesture is committed and the fine meshes come back: the cloth goes on with them.
import type { Command } from '../generated/toile_web.js';

export interface LiveSliderHost {
  /** Sends a command; false if the engine refused it (with a message). */
  dispatch(command: Command): boolean;
  /** Sends a live edit; a refused one shows no message. */
  tryDispatch(command: Command): boolean;
  /** Coarse meshes on or off (MeshStore.setCoarse). */
  setCoarse(coarse: boolean): void;
}

export class LiveSlider {
  #host: LiveSliderHost;
  #open = false;

  constructor(host: LiveSliderHost) {
    this.#host = host;
  }

  /** True between the first move and the commit. */
  get moving(): boolean {
    return this.#open;
  }

  /**
   * One value while the slider moves (`command` null: the value did not change): the first one
   * opens the gesture and turns coarse meshes on.
   */
  input(command: Command | null): void {
    if (!this.#open) {
      if (!command || !this.#host.dispatch({ type: 'beginGesture' })) return;
      this.#open = true;
      this.#host.setCoarse(true);
    }
    if (command) this.#host.tryDispatch(command);
  }

  /** The value is set: one undo step, and the fine meshes again. A key press alone is one command. */
  commit(command: Command | null): void {
    if (!this.#open) {
      if (command) this.#host.dispatch(command);
      return;
    }
    if (command) this.#host.tryDispatch(command);
    this.#open = false;
    this.#host.dispatch({ type: 'commitGesture' });
    this.#host.setCoarse(false);
  }

  /** Gives the values of the open gesture up: the value from before it comes back (Esc). */
  cancel(): void {
    if (!this.#open) return;
    this.#open = false;
    this.#host.dispatch({ type: 'cancelGesture' });
    this.#host.setCoarse(false);
  }
}
