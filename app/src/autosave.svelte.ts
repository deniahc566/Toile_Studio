// Autosave: writes the open project to storage a short time after the last change.
//
// The key is the engine revision: it increases for each change (also undo and redo), and a
// command that changes nothing does not increase it. `changed(revision)` starts (or starts again)
// a timer; when it ends, `flush()` takes the bytes of the project at that moment and gives them
// to storage. The page also flushes when it goes to the background or closes (`listen`).
// One write at a time, in order: a change during a write gives one more write after it.

export type SaveState =
  /** Not following a project (no project, or no storage). */
  | 'off'
  /** Storage has the last change. */
  | 'saved'
  /** A change waits for the timer, or a write is not finished. */
  | 'saving'
  /** The last write failed. The next change or flush tries again. */
  | 'failed';

/** One write: the revision of the bytes that it writes. */
export interface SaveJob {
  revision: number;
  write(): Promise<void>;
}

/** The time after the last change before the write, in ms. */
export const AUTOSAVE_DELAY = 500;

export class Autosave {
  state: SaveState = $state('off');
  /** Called once when a write fails after one that did not (not again until a write is good). */
  onerror: (error: unknown) => void = () => {};

  /** Takes the bytes of the project now. Null if there is nothing to write. */
  #capture: () => SaveJob | null;
  #delay: number;
  #timer: ReturnType<typeof setTimeout> | null = null;
  /** Increases at each start and stop: the end of an older write does not change the state. */
  #epoch = 0;
  /** The last revision that changed() or start() gave. */
  #latest = 0;
  /** The revision of the last bytes given to storage. */
  #taken = 0;
  #writing = 0;
  #failed = false;
  #queue: Promise<void> = Promise.resolve();

  constructor(capture: () => SaveJob | null, delay = AUTOSAVE_DELAY) {
    this.#capture = capture;
    this.#delay = delay;
  }

  /**
   * Follows a project from `revision`. `inStorage` true: storage has this revision already (the
   * project was opened from it). False: it is new, so the write starts now.
   */
  start(revision: number, inStorage: boolean): void {
    this.#clearTimer();
    this.#epoch++;
    this.#latest = revision;
    this.#taken = inStorage ? revision : -1;
    this.#writing = 0;
    this.#failed = false;
    this.state = 'saved';
    if (!inStorage) void this.flush();
  }

  /** Stops following the project. A write that started continues, but does not change the state. */
  stop(): void {
    this.#clearTimer();
    this.#epoch++;
    this.#writing = 0;
    this.state = 'off';
  }

  /** The engine has a new revision. */
  changed(revision: number): void {
    if (this.state === 'off' || revision === this.#latest) return;
    this.#latest = revision;
    if (revision === this.#taken) return this.#update();
    this.#clearTimer();
    this.#timer = setTimeout(() => {
      this.#timer = null;
      void this.flush();
    }, this.#delay);
    this.#update();
  }

  /** True if a change is not in storage yet (waiting or writing). */
  get pending(): boolean {
    return this.state !== 'off' && (this.#latest !== this.#taken || this.#writing > 0);
  }

  /**
   * Writes the changes now. The bytes are taken at once (synchronously), so the caller can change
   * the engine project after this call. Resolves when all the writes so far are finished.
   */
  flush(): Promise<void> {
    this.#clearTimer();
    if (this.state !== 'off' && this.#latest !== this.#taken) {
      const job = this.#capture();
      if (!job) {
        this.#taken = this.#latest;
      } else {
        const epoch = this.#epoch;
        this.#taken = job.revision;
        this.#writing++;
        this.#queue = this.#queue
          .then(() => job.write())
          .then(
            () => this.#finished(epoch, job.revision, null),
            (error: unknown) => this.#finished(epoch, job.revision, error ?? new Error('The write failed.')),
          );
      }
      this.#update();
    }
    return this.#queue;
  }

  /** Flushes when the page goes to the background (iPad: another app) or closes. Returns a function that stops this. */
  listen(win: Window = window): () => void {
    const document = win.document;
    const onVisibility = () => {
      if (document.visibilityState === 'hidden') void this.flush();
    };
    const onPageHide = () => void this.flush();
    document.addEventListener('visibilitychange', onVisibility);
    win.addEventListener('pagehide', onPageHide);
    return () => {
      document.removeEventListener('visibilitychange', onVisibility);
      win.removeEventListener('pagehide', onPageHide);
    };
  }

  #finished(epoch: number, revision: number, error: unknown): void {
    if (epoch !== this.#epoch) return;
    this.#writing--;
    if (error) {
      // Not in storage: the next change or flush writes again.
      if (this.#taken === revision) this.#taken = -1;
      if (!this.#failed) this.onerror(error);
      this.#failed = true;
    } else {
      this.#failed = false;
    }
    this.#update();
  }

  #update(): void {
    if (this.state === 'off') return;
    this.state =
      this.#writing > 0 || this.#timer !== null ? 'saving' : this.#failed ? 'failed' : this.#latest === this.#taken ? 'saved' : 'saving';
  }

  #clearTimer(): void {
    if (this.#timer !== null) clearTimeout(this.#timer);
    this.#timer = null;
  }
}
