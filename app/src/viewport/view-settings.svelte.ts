// The view settings: how the person likes to see the views, kept on this device (localStorage),
// not in the project and not in undo. Today: the fit map of the 3D view (ticket 33), off by default.
// A setting that cannot be read (no localStorage, a damaged value) is off; a setting that cannot be
// saved stays for the session.
import { localMemory, type Memory } from '../pwa/persistence.svelte.js';

export const VIEW_SETTINGS_KEY = 'toile.view-settings';

/** The saved shape (JSON). */
interface Saved {
  fitMap?: unknown;
}

export class ViewSettings {
  /** The 3D view colors the cloth by its strain (ticket 33). */
  fitMap = $state(false);

  #memory: Memory | null;

  /** `memory`: where the settings are kept (localStorage by default; null: nowhere). */
  constructor(memory: Memory | null = typeof window === 'undefined' ? null : localMemory()) {
    this.#memory = memory;
    const saved = this.#read();
    this.fitMap = saved.fitMap === true;
  }

  setFitMap(on: boolean): void {
    this.fitMap = on;
    this.#save();
  }

  #read(): Saved {
    try {
      const value = JSON.parse(this.#memory?.getItem(VIEW_SETTINGS_KEY) ?? '{}') as unknown;
      return value && typeof value === 'object' ? (value as Saved) : {};
    } catch {
      return {};
    }
  }

  #save(): void {
    try {
      this.#memory?.setItem(VIEW_SETTINGS_KEY, JSON.stringify({ ...this.#read(), fitMap: this.fitMap }));
    } catch {
      // No localStorage (some private modes) or it is full: the setting stays for this session.
    }
  }
}
