// The projects of this device: which stored project is open, autosave, and the commands of the
// File menu and the Open project dialog (new, open, open file, open sample, rename, delete).
//
// The engine makes and reads the bytes (EngineStore.save and open); the storage keeps them
// (ProjectStorage: OPFS in a worker). Changes to the engine are synchronous: before the engine
// gets another project, flush() takes the bytes of the open one, and storage writes them later.
import { toast } from '@toile/ui';
import { untrack } from 'svelte';
import { Autosave, AUTOSAVE_DELAY, type SaveJob } from './autosave.svelte.js';
import type { Command, EngineCore, EngineStore } from './engine.svelte.js';
import { exportFile } from './export.js';
import type { StoragePersistence } from './pwa/persistence.svelte.js';
import { newProjectId, type ProjectInfo, type ProjectStorage } from './storage/types.js';
import { errorText, t } from './i18n/i18n.svelte.js';

export type { ProjectInfo } from './storage/types.js';

/** The largest file that "Open file" reads (the same as toile_engine::MAX_FILE_BYTES). */
export const MAX_FILE_BYTES = 64 * 1024 * 1024;

export interface SessionOptions {
  /** Makes an engine for a change to a project that is not open (rename). */
  scratch?: () => EngineCore;
  /** Autosave delay in ms. */
  delay?: number;
  /** Asks for persistent storage at the first write of the session (ticket 21). */
  persistence?: StoragePersistence | null;
}

/** Why the engine has another project: the UI clears its state; after an open, it zooms to fit. */
export type ReplaceReason = 'new' | 'open';

export class ProjectSession {
  /** True while restore() opens the last project. */
  restoring = $state(false);
  /** The stored project that is open now. Null if no project is open, or this browser cannot keep projects. */
  current: ProjectInfo | null = $state(null);
  /** The projects in storage, the last saved first. refresh() reads them again. */
  projects: ProjectInfo[] = $state.raw([]);
  /** False if this browser cannot keep projects (no OPFS, or it failed). Then nothing is saved. */
  available: boolean = $state(true);
  readonly autosave: Autosave;
  /** Whether the browser keeps the projects (persistent storage). Null: not asked (tests). */
  readonly persistence: StoragePersistence | null;
  /** Called after the engine has another project. The UI clears the selection and the draft. */
  onreplace: (reason: ReplaceReason) => void = () => {};

  #engine: EngineStore;
  #storage: ProjectStorage | null;
  #scratch: (() => EngineCore) | null;
  /** Increases when the engine gets another project, so an open that waited for storage stops. */
  #generation = 0;
  #stop: () => void;

  constructor(engine: EngineStore, storage: ProjectStorage | null, options: SessionOptions = {}) {
    this.#engine = engine;
    this.#storage = storage;
    this.#scratch = options.scratch ?? null;
    this.available = storage !== null;
    this.persistence = options.persistence ?? null;
    this.autosave = new Autosave(() => this.#capture(), options.delay ?? AUTOSAVE_DELAY);
    this.autosave.onerror = (error) => {
      console.error(error);
      toast(t('project.saveFailed'), { tone: 'danger' });
    };
    this.#stop = $effect.root(() => {
      $effect(() => {
        const revision = engine.snapshot?.revision;
        if (revision !== undefined) untrack(() => this.autosave.changed(revision));
      });
    });
  }

  /** Stops autosave (tests). */
  dispose(): void {
    this.#stop();
    this.autosave.stop();
  }

  /**
   * Opens the project that was open last (or else the last saved). It reads storage while the
   * engine loads; `ready` resolves when the engine is ready. Without projects, nothing opens.
   */
  async restore(ready: Promise<unknown>): Promise<void> {
    const storage = this.#storage;
    if (!storage) {
      this.#unavailable(new Error('No OPFS or no module workers'));
      return;
    }
    const generation = this.#generation;
    this.restoring = true;
    try {
      try {
        this.projects = await storage.list();
      } catch (error) {
        this.#unavailable(error);
        return;
      }
      const last = await storage.lastOpened().catch(() => null);
      const info = this.projects.find((project) => project.id === last) ?? this.projects[0];
      if (!info) return;
      let stored;
      try {
        stored = await storage.read(info.id);
      } catch (error) {
        toast(t('project.restoreFailed', { name: info.name, reason: errorText(error, 'storage.failed') }), { tone: 'danger' });
        return;
      }
      await ready;
      if (generation !== this.#generation || this.#engine.status !== 'ready') return;
      this.#load(stored.bytes, stored.info.name, (name) => ({ ...stored.info, name }), true);
    } finally {
      this.restoring = false;
    }
  }

  /** Starts an empty project, and stores it at once. */
  newProject(): boolean {
    if (this.#engine.status !== 'ready') return false;
    void this.autosave.flush();
    if (!this.#engine.dispatch({ type: 'newProject', name: t('project.untitled') })) return false;
    this.#replaced('new', this.#storage ? { id: newProjectId(), name: this.#projectName(), modified: Date.now() } : null, false);
    return true;
  }

  /**
   * Starts a project named `name` with a design from a template (v2 ticket 01): `design` is its
   * addDesign command. Stores it at once and zooms to fit, as after an open. Undo takes the design
   * away (an empty project).
   */
  newFromTemplate(name: string, design: Command): boolean {
    if (this.#engine.status !== 'ready') return false;
    void this.autosave.flush();
    if (!this.#engine.dispatch({ type: 'newProject', name })) return false;
    const added = this.#engine.dispatch(design);
    this.#replaced(added ? 'open' : 'new', this.#storage ? { id: newProjectId(), name: this.#projectName(), modified: Date.now() } : null, false);
    return added;
  }

  /** Opens a stored project. False (and a message) if it cannot open; then the open project stays. */
  async open(id: string): Promise<boolean> {
    const storage = this.#storage;
    if (this.current?.id === id) return true;
    if (!storage || this.#engine.status !== 'ready') return false;
    const generation = ++this.#generation;
    let stored;
    try {
      stored = await storage.read(id);
    } catch (error) {
      const name = this.projects.find((project) => project.id === id)?.name ?? t('project.theProject');
      toast(t('project.openFailed', { name, reason: errorText(error, 'storage.failed') }), { tone: 'danger' });
      return false;
    }
    if (generation !== this.#generation) return false;
    return this.#load(stored.bytes, stored.info.name, (name) => ({ ...stored.info, name }), true);
  }

  /** Opens a .toile file (from the file picker) as a new stored project. */
  async openFile(file: File): Promise<boolean> {
    if (file.size > MAX_FILE_BYTES) {
      const tooLarge = Object.assign(new Error('load.tooLarge'), { key: 'load.tooLarge', values: { megabytes: MAX_FILE_BYTES / (1024 * 1024) } });
      this.#fileError(file.name, tooLarge);
      return false;
    }
    let bytes: Uint8Array;
    try {
      bytes = new Uint8Array(await file.arrayBuffer());
    } catch (error) {
      this.#fileError(file.name, error);
      return false;
    }
    return this.#load(bytes, file.name, (name) => ({ id: newProjectId(), name, modified: Date.now() }), false);
  }

  /**
   * Opens a sample project (`toile_engine::sample`, e.g. `bodice`) as a new stored project: a copy,
   * so a change does not change the sample. Its names are in the language in use. False if there
   * is no such sample.
   */
  openSample(key: string): boolean {
    const bytes = this.#engine.sample(key, {
      project: t(key === 'folded-bodice' ? 'sample.foldedBodice' : 'sample.bodice'),
      front: t('sample.front'),
      back: t('sample.back'),
    });
    if (!bytes) return false;
    return this.#load(bytes, t('sample.label'), (name) => ({ id: newProjectId(), name, modified: Date.now() }), false);
  }

  /** Renames a stored project. The open project gets a renameProject command (an undo step). */
  async rename(id: string, name: string): Promise<boolean> {
    const current = this.current;
    if (current?.id === id) {
      if (!this.#engine.dispatch({ type: 'renameProject', name })) return false;
      this.#remember({ ...current, name: this.#projectName() });
      void this.autosave.flush();
      return true;
    }
    const storage = this.#storage;
    if (!storage || !this.#scratch) return false;
    const engine = this.#scratch();
    try {
      engine.load((await storage.read(id)).bytes);
      const snapshot = engine.dispatch({ type: 'renameProject', name });
      const bytes = engine.save();
      if (!bytes || !snapshot.project) return false;
      this.#remember(await storage.write(id, snapshot.project.name, bytes));
      return true;
    } catch (error) {
      toast(errorText(error, 'storage.failed'), { tone: 'danger' });
      return false;
    } finally {
      (engine as { free?: () => void }).free?.();
    }
  }

  /** Deletes a stored project. If it is open, the last saved project opens (or a new one). */
  async remove(id: string): Promise<boolean> {
    const storage = this.#storage;
    if (!storage) return false;
    const open = this.current?.id === id ? this.current : null;
    if (open) {
      this.autosave.stop();
      this.current = null;
    }
    try {
      await storage.remove(id);
    } catch (error) {
      toast(t('project.deleteFailed', { reason: errorText(error, 'storage.failed') }), { tone: 'danger' });
      if (open && !this.current) {
        this.current = open;
        this.autosave.start(this.#engine.snapshot?.revision ?? 0, false);
      }
      return false;
    }
    this.projects = this.projects.filter((project) => project.id !== id);
    if (open && !this.current) {
      const next = this.projects[0];
      if (!next || !(await this.open(next.id))) this.newProject();
    }
    return true;
  }

  /** Exports the open project (share sheet or download). Call it from a click. */
  exportProject(): boolean {
    const bytes = this.#engine.save();
    const name = this.#engine.snapshot?.project?.name;
    if (!bytes || name === undefined) return false;
    void exportFile(bytes, name);
    return true;
  }

  /** Reads the project list again. */
  async refresh(): Promise<void> {
    if (!this.#storage) return;
    try {
      this.projects = await this.#storage.list();
    } catch (error) {
      toast(t('project.listFailed', { reason: errorText(error, 'storage.failed') }), { tone: 'danger' });
    }
  }

  /** Loads bytes into the engine. On success the project is the open stored project; on an error a message shows. */
  #load(bytes: Uint8Array, label: string, info: (name: string) => ProjectInfo, inStorage: boolean): boolean {
    if (this.#engine.status !== 'ready') return false;
    void this.autosave.flush();
    try {
      this.#engine.open(bytes);
    } catch (error) {
      this.#fileError(label, error);
      return false;
    }
    this.#replaced('open', this.#storage ? info(this.#projectName()) : null, inStorage);
    return true;
  }

  #replaced(reason: ReplaceReason, info: ProjectInfo | null, inStorage: boolean): void {
    this.#generation++;
    this.restoring = false;
    this.current = info;
    if (info) {
      this.#remember(info);
      this.autosave.start(this.#engine.snapshot?.revision ?? 0, inStorage);
      void this.#storage?.setLastOpened(info.id).catch((error: unknown) => console.warn(error));
    } else {
      this.autosave.stop();
    }
    this.onreplace(reason);
  }

  /** Takes the bytes of the open project for a write (autosave). */
  #capture(): SaveJob | null {
    const storage = this.#storage;
    const info = this.current;
    const snapshot = this.#engine.snapshot;
    const bytes = this.#engine.save();
    if (!storage || !info || !snapshot?.project || !bytes) return null;
    // The first write of the session: ask the browser to keep the projects (once).
    void this.persistence?.request();
    const name = snapshot.project.name;
    return {
      revision: snapshot.revision,
      write: async () => this.#remember(await storage.write(info.id, name, bytes)),
    };
  }

  /** Puts new information about a project into the list (and `current`). */
  #remember(info: ProjectInfo): void {
    if (this.current?.id === info.id) this.current = info;
    const others = this.projects.filter((project) => project.id !== info.id);
    this.projects = [...others, info].sort((a, b) => b.modified - a.modified);
  }

  #projectName(): string {
    return this.#engine.snapshot?.project?.name ?? t('project.untitled');
  }

  #unavailable(error: unknown): void {
    console.warn('No project storage:', error);
    this.#storage = null;
    this.available = false;
    this.autosave.stop();
    toast(t('project.noStorage'), { tone: 'warning' });
  }

  #fileError(name: string, error: unknown): void {
    // A panic: EngineStore stopped the engine and shows why.
    if (error instanceof WebAssembly.RuntimeError) return;
    const detail = (error as { detail?: unknown } | null)?.detail;
    if (detail) console.warn(`${name}: ${String(detail)}`);
    toast(t('project.fileFailed', { name, reason: errorText(error, 'storage.failed') }), { tone: 'danger' });
  }
}

