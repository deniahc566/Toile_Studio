import { describe, expect, it } from 'vitest';
import { OpfsStore } from '../storage/opfs-store.js';
import { crc32, decodeSlot, encodeSlot } from '../storage/slots.js';
import { newProjectId, PROJECT_ID } from '../storage/types.js';
import { FakeDirectory } from './fake-opfs.js';

const bytes = (text: string) => new TextEncoder().encode(text);
const text = (data: Uint8Array) => new TextDecoder().decode(data);

/** A store on a fake OPFS, with a clock that goes 1 s forward at each write. */
async function store() {
  const root = new FakeDirectory();
  let time = 1_000_000;
  const opfs = await OpfsStore.open(root, () => (time += 1000));
  const slot = (id: string, n: 0 | 1) => root.file(`toile/projects/${id}.${n}.toile`);
  return { root, opfs, slot };
}

describe('slots', () => {
  it('CRC-32 has the standard check value', () => {
    expect(crc32(bytes('123456789'))).toBe(0xcbf43926);
    expect(crc32(new Uint8Array(0))).toBe(0);
    expect(crc32(bytes('6789'), crc32(bytes('12345')))).toBe(0xcbf43926);
  });

  it('a slot is a header line and the bytes', () => {
    const data = encodeSlot({ seq: 3, name: 'Shirt "A"\nB', modified: 42 }, bytes('{"format":"toile"}'));
    const lines = text(data).split('\n');
    expect(lines).toHaveLength(2);
    expect(JSON.parse(lines[0])).toEqual({ slot: 1, seq: 3, name: 'Shirt "A"\nB', modified: 42, length: 18, crc32: expect.any(Number) });
    const slot = decodeSlot(data)!;
    expect(slot.header).toEqual({ seq: 3, name: 'Shirt "A"\nB', modified: 42, length: 18, crc32: expect.any(Number) });
    expect(text(slot.bytes)).toBe('{"format":"toile"}');
  });

  it('a part-written or changed slot is not used; extra bytes after it are', () => {
    const data = encodeSlot({ seq: 1, name: 'A', modified: 1 }, bytes('0123456789'));
    for (let end = 0; end < data.length; end++) expect(decodeSlot(data.slice(0, end))).toBeNull();
    const changed = data.slice();
    changed[data.length - 3] ^= 1;
    expect(decodeSlot(changed)).toBeNull();
    const longer = new Uint8Array(data.length + 5);
    longer.set(data);
    expect(text(decodeSlot(longer)!.bytes)).toBe('0123456789');
    expect(decodeSlot(bytes('{"slot":2,"seq":1,"name":"A","modified":1,"length":0,"crc32":0}\n'))).toBeNull();
    expect(decodeSlot(bytes('not a slot'))).toBeNull();
  });

  it('new project IDs are file-name safe and different', () => {
    const ids = new Set(Array.from({ length: 100 }, newProjectId));
    expect(ids.size).toBe(100);
    for (const id of ids) expect(id).toMatch(PROJECT_ID);
  });
});

describe('OpfsStore (fake OPFS)', () => {
  it('writes, reads and lists projects, the last saved first', async () => {
    const { opfs } = await store();
    expect(await opfs.list()).toEqual([]);
    expect(await opfs.write('p1', 'Shirt', bytes('one'))).toEqual({ id: 'p1', name: 'Shirt', modified: 1_001_000 });
    await opfs.write('p2', 'Skirt', bytes('two'));
    expect(await opfs.list()).toEqual([
      { id: 'p2', name: 'Skirt', modified: 1_002_000 },
      { id: 'p1', name: 'Shirt', modified: 1_001_000 },
    ]);
    const read = await opfs.read('p1');
    expect(read.info).toEqual({ id: 'p1', name: 'Shirt', modified: 1_001_000 });
    expect(text(read.bytes)).toBe('one');
    await expect(opfs.read('p9')).rejects.toThrow('The project is not on this device, or its data is damaged.');
    await expect(opfs.read('../x')).rejects.toThrow('The project ID is not valid.');
  });

  it('saves go to the two slots in turn; the newest good one is read', async () => {
    const { opfs, slot } = await store();
    await opfs.write('p1', 'A', bytes('v1'));
    expect(slot('p1', 0)).toBeTruthy();
    expect(slot('p1', 1)).toBeUndefined();
    await opfs.write('p1', 'B', bytes('v2'));
    await opfs.write('p1', 'C', bytes('version 3'));
    expect(decodeSlot(slot('p1', 0)!.data)?.header.seq).toBe(3);
    expect(decodeSlot(slot('p1', 1)!.data)?.header.seq).toBe(2);
    expect(text((await opfs.read('p1')).bytes)).toBe('version 3');
    expect((await opfs.list()).map((p) => p.name)).toEqual(['C']);
  });

  it('a crash during a write keeps the save before it', async () => {
    const { root, opfs } = await store();
    await opfs.write('p1', 'Saved', bytes('the good save'));
    await opfs.write('p1', 'Saved again', bytes('the second good save'));
    root.crash = { afterBytes: 30 };
    await expect(opfs.write('p1', 'Lost', bytes('a save that the crash stops'))).rejects.toThrow('crash');
    expect(text((await opfs.read('p1')).bytes)).toBe('the second good save');
    expect((await opfs.list()).map((p) => p.name)).toEqual(['Saved again']);
    // The next save goes to the damaged slot again, not over the good one.
    await opfs.write('p1', 'Next', bytes('next'));
    expect(text((await opfs.read('p1')).bytes)).toBe('next');
    root.crash = { afterBytes: 0 };
    await expect(opfs.write('p1', 'Lost', bytes('x'))).rejects.toThrow('crash');
    expect(text((await opfs.read('p1')).bytes)).toBe('next');
  });

  it('a crash after the write, before the truncate, keeps the new save', async () => {
    const { root, opfs } = await store();
    await opfs.write('p1', 'A', bytes('a long first save of the project'));
    await opfs.write('p1', 'B', bytes('second'));
    root.crash = 'beforeTruncate';
    await expect(opfs.write('p1', 'C', bytes('short'))).rejects.toThrow('crash');
    expect(text((await opfs.read('p1')).bytes)).toBe('short');
  });

  it('a project with two damaged slots is not listed', async () => {
    const { opfs, slot } = await store();
    await opfs.write('p1', 'A', bytes('one'));
    await opfs.write('p2', 'B', bytes('two'));
    slot('p2', 0)!.data = bytes('damaged');
    expect((await opfs.list()).map((p) => p.id)).toEqual(['p1']);
  });

  it('removes a project and keeps the last opened ID', async () => {
    const { opfs } = await store();
    await opfs.write('p1', 'A', bytes('one'));
    await opfs.write('p1', 'A', bytes('two'));
    expect(await opfs.lastOpened()).toBeNull();
    await opfs.setLastOpened('p1');
    expect(await opfs.lastOpened()).toBe('p1');
    await opfs.setLastOpened('p22');
    expect(await opfs.lastOpened()).toBe('p22');
    await opfs.remove('p1');
    await opfs.remove('p1');
    expect(await opfs.list()).toEqual([]);
    await opfs.setLastOpened(null);
    await opfs.setLastOpened(null);
    expect(await opfs.lastOpened()).toBeNull();
  });
});
