// The list of My fabrics in the app (ticket 35): reads it from storage, and each change goes to
// storage first, then to the list. Without storage (no OPFS) the list is empty and `available` is false.
import { errorText, t, type MessageKey } from '../i18n/i18n.svelte.js';
import { toast } from '@toile/ui';
import type { FabricSnapshot } from '../generated/toile_web.js';
import type { FabricStorage, MyFabric } from '../storage/types.js';
import { myFabricFrom } from './my-fabrics.js';

export class MyFabrics {
  /** The fabrics, in the order they were added. */
  items: MyFabric[] = $state.raw([]);
  /** False if this browser cannot keep fabrics. */
  readonly available: boolean;
  #storage: FabricStorage | null;

  constructor(storage: FabricStorage | null) {
    this.#storage = storage;
    this.available = storage !== null;
  }

  /** Reads the list from storage (also after another tab changed it). */
  async refresh(): Promise<void> {
    if (!this.#storage) return;
    try {
      this.items = await this.#storage.listFabrics();
    } catch (error) {
      this.#failed('myFabrics.readFailed', error);
    }
  }

  /** Adds a copy of a project fabric. Returns it, or null if the storage failed. */
  async save(fabric: FabricSnapshot): Promise<MyFabric | null> {
    const storage = this.#storage;
    if (!storage) return null;
    const entry = myFabricFrom(fabric, this.items);
    try {
      await storage.putFabric(entry);
    } catch (error) {
      this.#failed('myFabrics.saveFailed', error);
      return null;
    }
    this.items = [...this.items, entry];
    return entry;
  }

  async rename(id: string, name: string): Promise<boolean> {
    const storage = this.#storage;
    const clean = name.trim();
    if (!storage || !clean) return false;
    try {
      await storage.renameFabric(id, clean);
    } catch (error) {
      this.#failed('myFabrics.renameFailed', error);
      return false;
    }
    this.items = this.items.map((f) => (f.id === id ? { ...f, name: clean } : f));
    return true;
  }

  async remove(id: string): Promise<boolean> {
    const storage = this.#storage;
    if (!storage) return false;
    try {
      await storage.removeFabric(id);
    } catch (error) {
      this.#failed('myFabrics.deleteFailed', error);
      return false;
    }
    this.items = this.items.filter((f) => f.id !== id);
    return true;
  }

  #failed(key: MessageKey, error: unknown): void {
    console.error(error);
    toast(t(key, { reason: errorText(error, 'storage.failed') }), { tone: 'danger' });
  }
}
