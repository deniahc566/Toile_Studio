// The app side of the project storage: sends each call to the storage worker (storage-worker.ts)
// and gives back a promise of its answer.
import type { StorageCall, StorageResponse } from './protocol.js';
import type { FabricStorage, MyFabric, ProjectInfo, ProjectStorage, StoredProject } from './types.js';
import { messageError } from '../message-error.js';

interface Pending {
  resolve: (value: unknown) => void;
  reject: (error: Error) => void;
}

export class WorkerStorage implements ProjectStorage, FabricStorage {
  #worker: Worker;
  #next = 1;
  #pending = new Map<number, Pending>();

  constructor(worker: Worker) {
    this.#worker = worker;
    worker.onmessage = (event: MessageEvent<StorageResponse>) => {
      const answer = event.data;
      const pending = this.#pending.get(answer.id);
      if (!pending) return;
      this.#pending.delete(answer.id);
      if (answer.ok) pending.resolve(answer.value);
      else pending.reject(messageError(answer.error));
    };
    // The worker did not start (for example, the browser blocked it): every call fails.
    worker.onerror = (event) => {
      event.preventDefault();
      for (const pending of this.#pending.values()) pending.reject(messageError('storage.notStarted'));
      this.#pending.clear();
    };
  }

  #call<T>(request: StorageCall): Promise<T> {
    const id = this.#next++;
    return new Promise<T>((resolve, reject) => {
      this.#pending.set(id, { resolve: resolve as (value: unknown) => void, reject });
      this.#worker.postMessage({ ...request, id });
    });
  }

  list(): Promise<ProjectInfo[]> {
    return this.#call({ op: 'list' });
  }

  read(project: string): Promise<StoredProject> {
    return this.#call({ op: 'read', project });
  }

  write(project: string, name: string, bytes: Uint8Array): Promise<ProjectInfo> {
    return this.#call({ op: 'write', project, name, bytes });
  }

  remove(project: string): Promise<void> {
    return this.#call({ op: 'remove', project });
  }

  lastOpened(): Promise<string | null> {
    return this.#call({ op: 'lastOpened' });
  }

  setLastOpened(project: string | null): Promise<void> {
    return this.#call({ op: 'setLastOpened', project });
  }

  listFabrics(): Promise<MyFabric[]> {
    return this.#call({ op: 'listFabrics' });
  }

  putFabric(fabric: MyFabric): Promise<void> {
    return this.#call({ op: 'putFabric', fabric });
  }

  renameFabric(fabric: string, name: string): Promise<void> {
    return this.#call({ op: 'renameFabric', fabric, name });
  }

  removeFabric(fabric: string): Promise<void> {
    return this.#call({ op: 'removeFabric', fabric });
  }
}

/** The project storage of this browser, or null if it has no OPFS or no module workers. */
export function openProjectStorage(): WorkerStorage | null {
  if (typeof Worker === 'undefined' || typeof navigator === 'undefined' || !navigator.storage?.getDirectory) return null;
  try {
    return new WorkerStorage(new Worker(new URL('./storage-worker.ts', import.meta.url), { type: 'module' }));
  } catch {
    return null;
  }
}
