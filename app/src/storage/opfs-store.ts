// The projects in the browser's private storage (OPFS), as the storage worker keeps them:
//
//   toile/
//     projects/<id>.0.toile, <id>.1.toile   two slots for each project (see slots.ts)
//     last-project                          the ID of the project that was open last
//
// Writes use a sync access handle: Safari has it (15.2+) only in a dedicated worker, and it does
// not have createWritable() on the main thread for certain. There is no separate index file:
// the slot headers have the name and the time, so the list is always the same as the files.
// Every call reads the files again (no cache), so two tabs see the changes of each other.
import { decodeSlot, encodeSlot, type Slot } from './slots.js';
import { PROJECT_ID, type ProjectInfo, type StoredProject } from './types.js';

// The parts of the OPFS API that the store uses. Tests give an in-memory copy (fake-opfs.ts).
// Safari before 16.4 gives promises from getSize, truncate, flush and close: the store awaits them.

export interface SyncAccessHandleLike {
  write(buffer: Uint8Array, options?: { at?: number }): number;
  truncate(size: number): unknown;
  flush(): unknown;
  close(): unknown;
}

export interface FileHandleLike {
  getFile(): Promise<{ arrayBuffer(): Promise<ArrayBuffer> }>;
  createSyncAccessHandle(): Promise<SyncAccessHandleLike>;
}

export interface DirectoryLike {
  getDirectoryHandle(name: string, options?: { create?: boolean }): Promise<DirectoryLike>;
  getFileHandle(name: string, options?: { create?: boolean }): Promise<FileHandleLike>;
  removeEntry(name: string): Promise<void>;
  keys(): AsyncIterable<string>;
}

const SLOT_FILE = /^([a-z0-9-]{1,64})\.([01])\.toile$/;
const LAST = 'last-project';

/** A missing file. (A DOMException; not `instanceof Error` in every environment.) */
function isNotFound(error: unknown): boolean {
  const name = (error as { name?: unknown } | null)?.name;
  return name === 'NotFoundError' || name === 'TypeMismatchError';
}

function checkId(id: string): void {
  if (!PROJECT_ID.test(id)) throw new Error('The project ID is not valid.');
}

/** The newest good slot of a project, and which slot file it is. */
interface Newest {
  slot: 0 | 1;
  copy: Slot;
}

export class OpfsStore {
  #folder: DirectoryLike;
  #projects: DirectoryLike;
  #now: () => number;

  constructor(folder: DirectoryLike, projects: DirectoryLike, now: () => number = Date.now) {
    this.#folder = folder;
    this.#projects = projects;
    this.#now = now;
  }

  /** The store in the folder "toile" of `root` (the OPFS root). Makes the folders if necessary. */
  static async open(root: DirectoryLike, now?: () => number): Promise<OpfsStore> {
    const folder = await root.getDirectoryHandle('toile', { create: true });
    const projects = await folder.getDirectoryHandle('projects', { create: true });
    return new OpfsStore(folder, projects, now);
  }

  async list(): Promise<ProjectInfo[]> {
    const ids = new Set<string>();
    for await (const name of this.#projects.keys()) {
      const match = SLOT_FILE.exec(name);
      if (match) ids.add(match[1]);
    }
    const projects: ProjectInfo[] = [];
    for (const id of ids) {
      const newest = await this.#newest(id);
      // A project with no good slot (both damaged) is not listed.
      if (newest) projects.push(info(id, newest.copy));
    }
    return projects.sort((a, b) => b.modified - a.modified || a.name.localeCompare(b.name));
  }

  async read(id: string): Promise<StoredProject> {
    checkId(id);
    const newest = await this.#newest(id);
    if (!newest) throw new Error('The project is not on this device, or its data is damaged.');
    return { info: info(id, newest.copy), bytes: newest.copy.bytes };
  }

  async write(id: string, name: string, bytes: Uint8Array): Promise<ProjectInfo> {
    checkId(id);
    const newest = await this.#newest(id);
    const slot = newest?.slot === 0 ? 1 : 0;
    const header = { seq: (newest?.copy.header.seq ?? 0) + 1, name, modified: this.#now() };
    await this.#writeFile(this.#projects, slotFile(id, slot), encodeSlot(header, bytes));
    return { id, name, modified: header.modified };
  }

  async remove(id: string): Promise<void> {
    checkId(id);
    for (const slot of [0, 1] as const) {
      try {
        await this.#projects.removeEntry(slotFile(id, slot));
      } catch (error) {
        if (!isNotFound(error)) throw error;
      }
    }
  }

  async lastOpened(): Promise<string | null> {
    const bytes = await this.#readFile(this.#folder, LAST);
    const id = bytes && new TextDecoder().decode(bytes).trim();
    return id && PROJECT_ID.test(id) ? id : null;
  }

  async setLastOpened(id: string | null): Promise<void> {
    if (id === null) {
      try {
        await this.#folder.removeEntry(LAST);
      } catch (error) {
        if (!isNotFound(error)) throw error;
      }
      return;
    }
    checkId(id);
    await this.#writeFile(this.#folder, LAST, new TextEncoder().encode(id));
  }

  async #newest(id: string): Promise<Newest | null> {
    let newest: Newest | null = null;
    for (const slot of [0, 1] as const) {
      const data = await this.#readFile(this.#projects, slotFile(id, slot));
      const copy = data && decodeSlot(data);
      if (copy && (!newest || copy.header.seq > newest.copy.header.seq)) newest = { slot, copy };
    }
    return newest;
  }

  async #readFile(folder: DirectoryLike, name: string): Promise<Uint8Array | null> {
    try {
      const file = await (await folder.getFileHandle(name)).getFile();
      return new Uint8Array(await file.arrayBuffer());
    } catch (error) {
      if (isNotFound(error)) return null;
      throw error;
    }
  }

  /** Writes from the start, then cuts the file to the new length and flushes it to the disk. */
  async #writeFile(folder: DirectoryLike, name: string, data: Uint8Array): Promise<void> {
    const handle = await (await folder.getFileHandle(name, { create: true })).createSyncAccessHandle();
    try {
      const written = handle.write(data, { at: 0 });
      if (written !== data.length) throw new Error('The browser did not write all the data.');
      await handle.truncate(data.length);
      await handle.flush();
    } finally {
      await handle.close();
    }
  }
}

function slotFile(id: string, slot: 0 | 1): string {
  return `${id}.${slot}.toile`;
}

function info(id: string, copy: Slot): ProjectInfo {
  return { id, name: copy.header.name, modified: copy.header.modified };
}
