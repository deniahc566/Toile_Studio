// The messages between the app (worker-storage.ts) and the storage worker (storage-worker.ts).
// Each request has an ID; the answer has the same ID. The worker does the requests in order.
import type { MyFabric } from './types.js';

export type StorageRequest =
  | { id: number; op: 'list' }
  | { id: number; op: 'read'; project: string }
  | { id: number; op: 'write'; project: string; name: string; bytes: Uint8Array }
  | { id: number; op: 'remove'; project: string }
  | { id: number; op: 'lastOpened' }
  | { id: number; op: 'setLastOpened'; project: string | null }
  | { id: number; op: 'listFabrics' }
  | { id: number; op: 'putFabric'; fabric: MyFabric }
  | { id: number; op: 'renameFabric'; fabric: string; name: string }
  | { id: number; op: 'removeFabric'; fabric: string };

export type StorageResponse = { id: number; ok: true; value: unknown } | { id: number; ok: false; error: string };

/** A request before it has its ID. */
export type StorageCall = StorageRequest extends infer R ? (R extends StorageRequest ? Omit<R, 'id'> : never) : never;
