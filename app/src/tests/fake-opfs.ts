// An in-memory copy of the OPFS API parts that OpfsStore uses, with crashes on demand.
import type { DirectoryLike, FileHandleLike, SyncAccessHandleLike } from '../storage/opfs-store.js';

const notFound = (name: string) => new DOMException(`${name} is not there`, 'NotFoundError');

export class FakeFile {
  data = new Uint8Array(0);
  open = false;
}

/** What the next sync write does: crash after `bytes` bytes, or after the write but before the truncate. */
export type Crash = { afterBytes: number } | 'beforeTruncate';

export class FakeDirectory implements DirectoryLike {
  files = new Map<string, FakeFile>();
  folders = new Map<string, FakeDirectory>();
  /** The next sync write crashes (then this is null again). */
  crash: Crash | null = null;
  /** All directories share the crash setting of the root. */
  #root: FakeDirectory;

  constructor(root?: FakeDirectory) {
    this.#root = root ?? this;
  }

  async getDirectoryHandle(name: string, options: { create?: boolean } = {}): Promise<DirectoryLike> {
    let folder = this.folders.get(name);
    if (!folder) {
      if (!options.create) throw notFound(name);
      folder = new FakeDirectory(this.#root);
      this.folders.set(name, folder);
    }
    return folder;
  }

  async getFileHandle(name: string, options: { create?: boolean } = {}): Promise<FileHandleLike> {
    let file = this.files.get(name);
    if (!file) {
      if (!options.create) throw notFound(name);
      file = new FakeFile();
      this.files.set(name, file);
    }
    const root = this.#root;
    const target = file;
    return {
      getFile: async () => ({ arrayBuffer: async () => target.data.slice().buffer }),
      createSyncAccessHandle: async () => {
        if (target.open) throw new DOMException('The file is open', 'NoModificationAllowedError');
        target.open = true;
        return syncHandle(target, root);
      },
    };
  }

  async removeEntry(name: string): Promise<void> {
    if (!this.files.delete(name) && !this.folders.delete(name)) throw notFound(name);
  }

  async *keys(): AsyncIterable<string> {
    yield* [...this.files.keys(), ...this.folders.keys()];
  }

  /** A file by path ("toile/projects/p1.0.toile"), for tests. */
  file(path: string): FakeFile | undefined {
    const parts = path.split('/');
    const name = parts.pop()!;
    let folder: FakeDirectory | undefined = this;
    for (const part of parts) folder = folder?.folders.get(part);
    return folder?.files.get(name);
  }
}

function syncHandle(file: FakeFile, root: FakeDirectory): SyncAccessHandleLike {
  // A crash before the truncate: the next truncate throws.
  let crashOnTruncate = false;
  return {
    write(buffer: Uint8Array, options: { at?: number } = {}) {
      const at = options.at ?? 0;
      const crash = root.crash;
      root.crash = null;
      const count = crash && crash !== 'beforeTruncate' ? Math.min(crash.afterBytes, buffer.length) : buffer.length;
      const data = new Uint8Array(Math.max(file.data.length, at + count));
      data.set(file.data);
      data.set(buffer.subarray(0, count), at);
      file.data = data;
      if (crash === 'beforeTruncate') crashOnTruncate = true;
      else if (crash) throw new Error('crash during the write');
      return count;
    },
    truncate(size: number) {
      if (crashOnTruncate) throw new Error('crash before the truncate');
      file.data = file.data.slice(0, size);
    },
    // Old Safari gives promises: the store must await them.
    flush: async () => {},
    close: async () => {
      file.open = false;
    },
  };
}
