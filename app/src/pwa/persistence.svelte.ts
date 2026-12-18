// Persistent storage: Safari can delete the data of a website that the person did not open for
// some time, and every browser can delete it when the disk is full, unless the site has
// persistent storage. Toile asks for it once per session, after the first change to a project
// (ProjectSession calls request()). If the browser does not give it, the Settings button gets a
// mark once on this device (`attention`), until the person opens Settings; the Open project dialog
// and the Settings panel always show the state with Export project (StorageNote.svelte). The
// warning is not a message over the canvases (ticket 62).
import { t } from '../i18n/i18n.svelte.js';

export type Persistence =
  /** Not known yet. */
  | 'unknown'
  /** The browser keeps the projects until the person deletes them. */
  | 'persisted'
  /** The browser can delete the projects (it did not give persistent storage). */
  | 'not-persisted'
  /** This browser cannot ask for persistent storage. */
  | 'unsupported';

/** What StorageManager gives (tests give a fake). */
export interface PersistenceManager {
  persisted?: () => Promise<boolean>;
  persist?: () => Promise<boolean>;
}

/** A place that remembers the warning across sessions (localStorage). */
export interface Memory {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

export const WARNING_KEY = 'toile.storage-warning';

export interface PersistenceMessage {
  tone: 'success' | 'warning';
  text: string;
}

/** The text for a state. `standalone`: Toile runs as an app from the Home Screen (or installed). */
export function persistenceMessage(state: Persistence, standalone: boolean): PersistenceMessage | null {
  switch (state) {
    case 'unknown':
      return null;
    case 'persisted':
      return { tone: 'success', text: t('storage.kept') };
    case 'not-persisted':
    case 'unsupported':
      return {
        tone: 'warning',
        text: t(standalone ? 'storage.canDeleteApp' : 'storage.canDeleteBrowser'),
      };
  }
}

export interface PersistenceOptions {
  memory?: Memory | null;
  standalone?: boolean;
}

export class StoragePersistence {
  state: Persistence = $state('unknown');
  /** The browser refused persistent storage and the person did not see the warning yet (once on this device). */
  attention = $state(false);
  readonly standalone: boolean;
  #manager: PersistenceManager | null;
  #memory: Memory | null;
  #request: Promise<Persistence> | null = null;

  constructor(manager: PersistenceManager | null | undefined, options: PersistenceOptions = {}) {
    this.#manager = manager ?? null;
    this.#memory = options.memory ?? null;
    this.standalone = options.standalone ?? false;
  }

  get message(): PersistenceMessage | null {
    return persistenceMessage(this.state, this.standalone);
  }

  /** Reads the state without asking (no prompt). For the Open project dialog. */
  async check(): Promise<Persistence> {
    if (this.state !== 'unknown') return this.state;
    const manager = this.#manager;
    if (!manager?.persisted || !manager.persist) return (this.state = 'unsupported');
    try {
      const persisted = await manager.persisted();
      // request() can finish first: keep its answer.
      if (this.state === 'unknown') this.state = persisted ? 'persisted' : 'not-persisted';
    } catch {
      if (this.state === 'unknown') this.state = 'not-persisted';
    }
    return this.state;
  }

  /**
   * Asks for persistent storage, once per session (later calls give the same answer). If the
   * browser does not give it, `attention` turns on, once per device.
   */
  request(): Promise<Persistence> {
    this.#request ??= this.#ask().then((state) => {
      if (state !== 'persisted') this.#warnOnce();
      return state;
    });
    return this.#request;
  }

  /** The person saw the warning (the Settings panel opened): the mark goes, also at the next starts. */
  seen(): void {
    if (!this.attention) return;
    this.attention = false;
    try {
      this.#memory?.setItem(WARNING_KEY, String(Date.now()));
    } catch {
      // No localStorage (some private modes): the mark shows once per session.
    }
  }

  async #ask(): Promise<Persistence> {
    const manager = this.#manager;
    if (!manager?.persisted || !manager.persist) return (this.state = 'unsupported');
    try {
      const persisted = (await manager.persisted()) || (await manager.persist());
      return (this.state = persisted ? 'persisted' : 'not-persisted');
    } catch {
      return (this.state = 'not-persisted');
    }
  }

  #warnOnce(): void {
    try {
      if (this.#memory?.getItem(WARNING_KEY)) return;
    } catch {
      // No localStorage (some private modes): the mark shows once per session.
    }
    if (this.message?.tone === 'warning') this.attention = true;
  }
}

/** True when Toile runs as an app (Home Screen on iPad, installed on a computer). */
export function isStandalone(win: Window = window): boolean {
  return win.matchMedia('(display-mode: standalone)').matches || (win.navigator as { standalone?: boolean }).standalone === true;
}

/** localStorage, or null if the browser blocks it. */
export function localMemory(win: Window = window): Memory | null {
  try {
    return win.localStorage;
  } catch {
    return null;
  }
}
