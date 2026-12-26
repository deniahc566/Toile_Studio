// The projects in the browser's private storage (OPFS), as the storage worker keeps them:
//
//   toile/
//     projects/<id>.0.toile, <id>.1.toile   two slots for each project (see slots.ts)
//     last-project                          the ID of the project that was open last
//     my-fabrics.0, my-fabrics.1            two slots for My fabrics (ticket 35): the same slot
//                                           format as a project, the bytes are JSON (see below)
//
// Writes use a sync access handle: Safari has it (15.2+) only in a dedicated worker, and it does
// not have createWritable() on the main thread for certain. There is no separate index file:
// the slot headers have the name and the time, so the list is always the same as the files.
// Every call reads the files again (no cache), so two tabs see the changes of each other.
import { decodeSlot, encodeSlot, type Slot } from './slots.js';
import { PROJECT_ID, type MyFabric, type ProjectInfo, type StoredProject } from './types.js';
import { messageError } from '../message-error.js';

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
const FABRICS = 'my-fabrics';
/** The JSON of My fabrics: `{ "format": "toile-my-fabrics", "version": 1, "fabrics": [...] }`. */
const FABRICS_FORMAT = 'toile-my-fabrics';
const FABRIC_ID = /^f[a-z0-9-]{1,63}$/;
const NAME_LENGTH = 200;

/** A missing file. (A DOMException; not `instanceof Error` in every environment.) */
function isNotFound(error: unknown): boolean {
  const name = (error as { name?: unknown } | null)?.name;
  return name === 'NotFoundError' || name === 'TypeMismatchError';
}

function checkId(id: string): void {
  if (!PROJECT_ID.test(id)) throw messageError('storage.idNotValid');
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
    if (!newest) throw messageError('storage.notFound');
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

  /** My fabrics (ticket 35), in the order they were added. A damaged entry is left out. */
  async listFabrics(): Promise<MyFabric[]> {
    return (await this.#newestFabrics())?.fabrics ?? [];
  }

  async putFabric(fabric: MyFabric): Promise<void> {
    const entry = checkFabric(fabric);
    if (!entry) throw messageError('storage.fabricNotValid');
    await this.#changeFabrics((list) => {
      const at = list.findIndex((f) => f.id === entry.id);
      if (at < 0) list.push(entry);
      else list[at] = entry;
    });
  }

  async renameFabric(id: string, name: string): Promise<void> {
    const clean = name.trim();
    if (!clean || clean.length > NAME_LENGTH) throw messageError('storage.nameNotValid');
    await this.#changeFabrics((list) => {
      const fabric = list.find((f) => f.id === id);
      if (fabric) fabric.name = clean;
    });
  }

  async removeFabric(id: string): Promise<void> {
    await this.#changeFabrics((list) => {
      const at = list.findIndex((f) => f.id === id);
      if (at >= 0) list.splice(at, 1);
    });
  }

  /** Reads the list again (another tab may have changed it), changes it and writes it to the other slot. */
  async #changeFabrics(change: (list: MyFabric[]) => void): Promise<void> {
    const newest = await this.#newestFabrics();
    const list = newest?.fabrics ?? [];
    change(list);
    const text = JSON.stringify({ format: FABRICS_FORMAT, version: 1, fabrics: list });
    const header = { seq: (newest?.copy.header.seq ?? 0) + 1, name: 'My fabrics', modified: this.#now() };
    const slot = newest?.slot === 0 ? 1 : 0;
    await this.#writeFile(this.#folder, `${FABRICS}.${slot}`, encodeSlot(header, new TextEncoder().encode(text)));
  }

  async #newestFabrics(): Promise<{ slot: 0 | 1; copy: Slot; fabrics: MyFabric[] } | null> {
    let newest: { slot: 0 | 1; copy: Slot; fabrics: MyFabric[] } | null = null;
    for (const slot of [0, 1] as const) {
      const data = await this.#readFile(this.#folder, `${FABRICS}.${slot}`);
      const copy = data && decodeSlot(data);
      const fabrics = copy && parseFabrics(copy.bytes);
      if (copy && fabrics && (!newest || copy.header.seq > newest.copy.header.seq)) newest = { slot, copy, fabrics };
    }
    return newest;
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
      if (written !== data.length) throw messageError('storage.writeIncomplete');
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

const isObject = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value);

const PROPERTIES = ['stretchWarp', 'stretchWeft', 'shear', 'bendWarp', 'bendWeft', 'density', 'thickness', 'friction'] as const;

/** A fabric with the right shape (the engine checks the ranges when it goes into a project), or null. */
export function checkFabric(value: unknown): MyFabric | null {
  if (!isObject(value) || !isObject(value.properties)) return null;
  const { id, name, color, properties, preset, measurements, quilt, added } = value;
  if (typeof id !== 'string' || !FABRIC_ID.test(id)) return null;
  if (typeof name !== 'string' || !name.trim() || name.length > NAME_LENGTH) return null;
  if (typeof color !== 'string' || !/^#[0-9a-f]{6}$/.test(color)) return null;
  if (!PROPERTIES.every((key) => typeof properties[key] === 'number' && Number.isFinite(properties[key]))) return null;
  const limit = properties.stretchLimit;
  if (limit !== undefined && !(typeof limit === 'number' && Number.isFinite(limit))) return null;
  if (preset !== null && typeof preset !== 'string') return null;
  if (measurements !== null && !isObject(measurements)) return null;
  if (typeof added !== 'number' || !Number.isSafeInteger(added) || added < 0) return null;
  return {
    id,
    name: name.trim(),
    color,
    properties: {
      ...(Object.fromEntries(PROPERTIES.map((key) => [key, properties[key]])) as unknown as MyFabric['properties']),
      ...(limit ? { stretchLimit: limit } : {}),
    },
    preset,
    measurements: measurements as MyFabric['measurements'],
    // The engine checks the pattern and the size.
    ...(isObject(quilt) ? { quilt: quilt as unknown as MyFabric['quilt'] } : {}),
    added,
  };
}

function parseFabrics(bytes: Uint8Array): MyFabric[] | null {
  try {
    const data: unknown = JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(bytes));
    if (!isObject(data) || data.format !== FABRICS_FORMAT || data.version !== 1 || !Array.isArray(data.fabrics)) return null;
    const seen = new Set<string>();
    const list: MyFabric[] = [];
    for (const item of data.fabrics) {
      const fabric = checkFabric(item);
      if (fabric && !seen.has(fabric.id)) list.push(fabric), seen.add(fabric.id);
    }
    return list;
  } catch {
    return null;
  }
}
