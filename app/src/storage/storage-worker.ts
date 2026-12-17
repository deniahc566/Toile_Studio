// The storage worker: a dedicated module worker that keeps the projects in OPFS (opfs-store.ts).
// It does one request at a time, in the order they come. Started by worker-storage.ts.
import { OpfsStore, type DirectoryLike } from './opfs-store.js';
import type { StorageRequest, StorageResponse } from './protocol.js';

// The app's TypeScript has the DOM types, not the worker types: only what this file uses.
const scope = self as unknown as {
  onmessage: ((event: MessageEvent<StorageRequest>) => void) | null;
  postMessage(message: StorageResponse): void;
};

let store: Promise<OpfsStore> | undefined;
let queue: Promise<void> = Promise.resolve();

scope.onmessage = (event) => {
  const request = event.data;
  queue = queue.then(() => answer(request));
};

async function answer(request: StorageRequest): Promise<void> {
  try {
    store ??= navigator.storage.getDirectory().then((root) => OpfsStore.open(root as unknown as DirectoryLike));
    const value = await run(await store, request);
    scope.postMessage({ id: request.id, ok: true, value });
  } catch (error) {
    scope.postMessage({ id: request.id, ok: false, error: message(error) });
  }
}

function run(store: OpfsStore, request: StorageRequest): Promise<unknown> {
  switch (request.op) {
    case 'list':
      return store.list();
    case 'read':
      return store.read(request.project);
    case 'write':
      return store.write(request.project, request.name, request.bytes);
    case 'remove':
      return store.remove(request.project);
    case 'lastOpened':
      return store.lastOpened();
    case 'setLastOpened':
      return store.setLastOpened(request.project);
    case 'listFabrics':
      return store.listFabrics();
    case 'putFabric':
      return store.putFabric(request.fabric);
    case 'renameFabric':
      return store.renameFabric(request.fabric, request.name);
    case 'removeFabric':
      return store.removeFabric(request.fabric);
  }
}

/**
 * The message for the user: a key of the app's catalogs (ticket 39; the page shows its text). The
 * store's own errors are keys (`storage.*`); the browser's text (for example a full disk) goes to
 * the console.
 */
function message(error: unknown): string {
  const { name, message } = (error ?? {}) as { name?: unknown; message?: unknown };
  if (name === 'QuotaExceededError') return 'storage.noSpace';
  if (name === 'Error' && typeof message === 'string' && /^storage\.[a-zA-Z]+$/.test(message)) return message;
  console.warn('The browser storage did not work:', error);
  return 'storage.failed';
}
