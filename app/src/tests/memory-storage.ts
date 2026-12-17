// A ProjectStorage in memory for the app tests: a clock that goes 1 s forward at each write, a
// log of the writes, errors on demand, and writes that wait until release().
import type { ProjectInfo, ProjectStorage, StoredProject } from '../storage/types.js';
import { messageError } from '../message-error.js';

type Op = 'list' | 'read' | 'write' | 'remove';

export class MemoryStorage implements ProjectStorage {
  saved = new Map<string, StoredProject>();
  last: string | null = null;
  clock = 1_000_000;
  /** The project IDs of the writes, in order. */
  writes: string[] = [];
  /** These operations fail (with this message). */
  failing = new Map<Op, string>();
  #held: (() => void)[] | null = null;

  /** Writes wait until release(). */
  hold(): void {
    this.#held ??= [];
  }

  release(): void {
    const held = this.#held ?? [];
    this.#held = null;
    for (const go of held) go();
  }

  #check(op: Op): void {
    const message = this.failing.get(op);
    if (message) throw new Error(message);
  }

  async list(): Promise<ProjectInfo[]> {
    this.#check('list');
    return [...this.saved.values()].map((p) => p.info).sort((a, b) => b.modified - a.modified);
  }

  async read(id: string): Promise<StoredProject> {
    this.#check('read');
    const project = this.saved.get(id);
    if (!project) throw messageError('storage.notFound');
    return { info: project.info, bytes: project.bytes.slice() };
  }

  async write(id: string, name: string, bytes: Uint8Array): Promise<ProjectInfo> {
    if (this.#held) await new Promise<void>((go) => this.#held!.push(go));
    this.#check('write');
    const info = { id, name, modified: (this.clock += 1000) };
    this.saved.set(id, { info, bytes: bytes.slice() });
    this.writes.push(id);
    return info;
  }

  async remove(id: string): Promise<void> {
    this.#check('remove');
    this.saved.delete(id);
  }

  async lastOpened(): Promise<string | null> {
    return this.last;
  }

  async setLastOpened(id: string | null): Promise<void> {
    this.last = id;
  }

  /** The project names in storage, the last saved first. */
  names(): string[] {
    return [...this.saved.values()].sort((a, b) => b.info.modified - a.info.modified).map((p) => p.info.name);
  }
}
