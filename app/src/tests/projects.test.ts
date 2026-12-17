import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { flushSync } from 'svelte';
import { toasts } from '@toile/ui';
import { EngineStore } from '../engine.svelte.js';
import { ProjectSession } from '../projects.svelte.js';
import { MemoryStorage } from './memory-storage.js';
import { openNodeEngine } from './wasm-node.js';

const square = (x: number) => [
  { x, y: 0 },
  { x: x + 100, y: 0 },
  { x: x + 100, y: 100 },
  { x, y: 100 },
];

/** The .toile bytes of a project with a name and `pieces` squares. */
function projectBytes(name: string, pieces: number): Uint8Array {
  const core = openNodeEngine();
  core.dispatch({ type: 'newProject', name: 'Untitled' });
  core.dispatch({ type: 'renameProject', name });
  for (let i = 0; i < pieces; i++) core.dispatch({ type: 'addPiece', name: 'Piece', points: square(i * 200) });
  return core.save()!;
}

/** Puts a project into storage as if Toile saved it. */
async function store(storage: MemoryStorage, id: string, name: string, pieces: number) {
  await storage.write(id, name, projectBytes(name, pieces));
}

const sessions: ProjectSession[] = [];

async function setup(storage: MemoryStorage | null = new MemoryStorage()) {
  const engine = new EngineStore();
  const ready = engine.load(async () => openNodeEngine());
  const session = new ProjectSession(engine, storage, { scratch: openNodeEngine, delay: 500 });
  sessions.push(session);
  await ready;
  return { engine, session, storage: storage!, ready };
}

/** Runs the autosave effect, then the timer and the writes. */
async function settle() {
  flushSync();
  await vi.runAllTimersAsync();
}

const pieceCount = (engine: EngineStore) => engine.snapshot?.project?.pieceCount;
const projectName = (engine: EngineStore) => engine.snapshot?.project?.name;
const messages = () => toasts.items.map((t) => [t.tone, t.text]);

beforeEach(() => vi.useFakeTimers());
afterEach(() => {
  for (const session of sessions.splice(0)) session.dispose();
  toasts.clear();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

describe('ProjectSession: start', () => {
  it('opens the project that was open last', async () => {
    const storage = new MemoryStorage();
    await store(storage, 'pa', 'Shirt', 2);
    await store(storage, 'pb', 'Skirt', 1);
    storage.last = 'pa';
    const { engine, session, ready } = await setup(storage);
    const replaced = vi.fn();
    session.onreplace = replaced;
    await session.restore(ready);
    expect(projectName(engine)).toBe('Shirt');
    expect(pieceCount(engine)).toBe(2);
    expect(engine.snapshot?.undo).toBeNull();
    expect(session.current).toMatchObject({ id: 'pa', name: 'Shirt' });
    expect(session.projects.map((p) => p.name)).toEqual(['Skirt', 'Shirt']);
    expect(session.restoring).toBe(false);
    expect(replaced).toHaveBeenCalledWith('open');
    await settle();
    expect(session.autosave.state).toBe('saved');
    expect(storage.writes, 'opening does not write').toEqual(['pa', 'pb']);
  });

  it('opens the last saved project if the last opened one is not there', async () => {
    const storage = new MemoryStorage();
    await store(storage, 'pa', 'Shirt', 2);
    await store(storage, 'pb', 'Skirt', 1);
    storage.last = 'gone';
    const { engine, session, ready } = await setup(storage);
    await session.restore(ready);
    expect(projectName(engine)).toBe('Skirt');
  });

  it('with no projects, no project opens', async () => {
    const { engine, session, ready } = await setup();
    await session.restore(ready);
    expect(engine.snapshot?.project).toBeNull();
    expect(session.current).toBeNull();
    expect(session.available).toBe(true);
    expect(messages()).toEqual([]);
  });

  it('a damaged last project shows an error; no project opens', async () => {
    const storage = new MemoryStorage();
    storage.saved.set('pa', { info: { id: 'pa', name: 'Shirt', modified: 1 }, bytes: new TextEncoder().encode('{"format":"toile",') });
    const { engine, session, ready } = await setup(storage);
    vi.spyOn(console, 'warn').mockImplementation(() => {});
    await session.restore(ready);
    expect(engine.snapshot?.project).toBeNull();
    expect(messages()).toEqual([['danger', 'Shirt: The file is damaged. Toile cannot open it.']]);
  });

  it('without storage: a warning, the app works, and nothing is saved', async () => {
    const storage = new MemoryStorage();
    storage.failing.set('list', 'SecurityError');
    const { engine, session, ready } = await setup(storage);
    vi.spyOn(console, 'warn').mockImplementation(() => {});
    await session.restore(ready);
    expect(session.available).toBe(false);
    expect(messages()).toEqual([['warning', 'Toile cannot keep projects in this browser. Export the project to keep your work.']]);
    expect(session.newProject()).toBe(true);
    expect(pieceCount(engine)).toBe(0);
    expect(session.current).toBeNull();
    engine.dispatch({ type: 'addPiece', name: 'Piece', points: square(0) });
    await settle();
    expect(session.autosave.state).toBe('off');
    expect(storage.writes).toEqual([]);
  });

  it('does not replace a project that the user started while storage was slow', async () => {
    const storage = new MemoryStorage();
    await store(storage, 'pa', 'Shirt', 2);
    const { engine, session } = await setup(storage);
    let engineReady!: () => void;
    const restoring = session.restore(new Promise<void>((resolve) => (engineReady = resolve)));
    expect(session.restoring).toBe(true);
    session.newProject();
    engineReady();
    await restoring;
    expect(projectName(engine)).toBe('Untitled');
    expect(pieceCount(engine)).toBe(0);
  });
});

describe('ProjectSession: autosave', () => {
  it('a new project is stored at once; a change is saved 500 ms later', async () => {
    const { engine, session, storage } = await setup();
    session.newProject();
    const id = session.current!.id;
    await settle();
    expect(storage.writes).toEqual([id]);
    expect(storage.last).toBe(id);
    expect(session.projects.map((p) => p.id)).toEqual([id]);

    engine.dispatch({ type: 'addPiece', name: 'Piece', points: square(0) });
    flushSync();
    expect(session.autosave.state).toBe('saving');
    await vi.advanceTimersByTimeAsync(499);
    expect(storage.writes).toHaveLength(1);
    await vi.advanceTimersByTimeAsync(1);
    expect(storage.writes).toEqual([id, id]);
    expect(session.autosave.state).toBe('saved');

    // What storage has opens as the same project.
    const copy = openNodeEngine();
    copy.load((await storage.read(id)).bytes);
    expect(copy.snapshot().project).toEqual(engine.snapshot?.project);
    // Undo is a change too.
    engine.dispatch({ type: 'undo' });
    await settle();
    expect(storage.writes).toHaveLength(3);
  });

  it('a failed save shows a danger message once; the next change saves again', async () => {
    const { engine, session, storage } = await setup();
    vi.spyOn(console, 'error').mockImplementation(() => {});
    session.newProject();
    await settle();
    storage.failing.set('write', 'The device has no space for the project.');
    engine.dispatch({ type: 'addPiece', name: 'Piece', points: square(0) });
    await settle();
    engine.dispatch({ type: 'addPiece', name: 'Piece', points: square(200) });
    await settle();
    expect(session.autosave.state).toBe('failed');
    expect(messages()).toEqual([['danger', 'Toile cannot save the project. Export the project to keep your work.']]);
    storage.failing.clear();
    engine.dispatch({ type: 'addPiece', name: 'Piece', points: square(400) });
    await settle();
    expect(session.autosave.state).toBe('saved');
  });
});

describe('ProjectSession: open, open file, rename, delete', () => {
  it('open saves the changes of the open project first, then switches', async () => {
    const storage = new MemoryStorage();
    await store(storage, 'pa', 'Shirt', 2);
    const { engine, session } = await setup(storage);
    session.newProject();
    const first = session.current!.id;
    engine.dispatch({ type: 'addPiece', name: 'Piece', points: square(0) });
    flushSync();
    expect(await session.open('pa')).toBe(true);
    expect(projectName(engine)).toBe('Shirt');
    expect(engine.snapshot?.undo).toBeNull();
    expect(storage.last).toBe('pa');
    await settle();
    const copy = openNodeEngine();
    copy.load((await storage.read(first)).bytes);
    expect(copy.snapshot().project?.pieceCount, 'the change before the switch is saved').toBe(1);
    expect(await session.open('pa'), 'already open').toBe(true);
  });

  it('a project that cannot open shows an error, and the open project stays', async () => {
    const storage = new MemoryStorage();
    const { engine, session } = await setup(storage);
    session.newProject();
    await settle();
    expect(await session.open('missing')).toBe(false);
    expect(messages()).toEqual([['danger', 'Toile cannot open "the project". The project is not on this device, or its data is damaged.']]);
    expect(pieceCount(engine)).toBe(0);
  });

  it('open file: a .toile file becomes a new stored project', async () => {
    const { engine, session, storage } = await setup();
    session.newProject();
    await settle();
    const file = new File([projectBytes('Coat', 3) as Uint8Array<ArrayBuffer>], 'coat.toile');
    expect(await session.openFile(file)).toBe(true);
    expect(projectName(engine)).toBe('Coat');
    expect(pieceCount(engine)).toBe(3);
    await settle();
    expect(storage.names()).toEqual(['Coat', 'Untitled']);
    expect(session.current?.name).toBe('Coat');
  });

  it('open file: a bad file or a file from a newer version shows an error, and the open project stays', async () => {
    const { engine, session, storage } = await setup();
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    session.newProject();
    engine.dispatch({ type: 'addPiece', name: 'Piece', points: square(0) });
    await settle();
    const before = engine.snapshot;
    const newer = new TextDecoder().decode(projectBytes('New', 1)).replace(/"version": \d+/, '"version": 999');
    for (const [name, content] of [
      ['photo.toile', 'not a project'],
      ['cut.toile', '{"format":"toile","version":1,'],
      ['newer.toile', newer],
    ]) {
      expect(await session.openFile(new File([content], name))).toBe(false);
    }
    expect(messages()).toEqual([
      ['danger', 'photo.toile: The file is not a Toile project.'],
      ['danger', 'cut.toile: The file is damaged. Toile cannot open it.'],
      ['danger', 'newer.toile: The file is from a newer version of Toile. Update Toile, then open the file again.'],
    ]);
    expect(toasts.items.every((t) => t.duration === 0), 'danger messages stay').toBe(true);
    expect(engine.snapshot).toBe(before);
    expect(storage.names()).toEqual(['Untitled']);
    expect(warn).toHaveBeenCalledWith(expect.stringContaining('newer.toile: file version 999'));
  });

  it('renames the open project (an undo step) and a project that is not open', async () => {
    const storage = new MemoryStorage();
    await store(storage, 'pa', 'Shirt', 2);
    const { engine, session } = await setup(storage);
    session.newProject();
    await settle();
    const id = session.current!.id;
    expect(await session.rename(id, '  Dress ')).toBe(true);
    expect(projectName(engine)).toBe('Dress');
    expect(engine.snapshot?.undo).toBe('undo.renameProject');
    expect(session.current?.name).toBe('Dress');
    await settle();
    expect(storage.names()).toEqual(['Dress', 'Shirt']);

    expect(await session.rename('pa', 'Blouse')).toBe(true);
    expect(projectName(engine), 'the open project stays').toBe('Dress');
    expect(session.projects.map((p) => p.name)).toEqual(['Blouse', 'Dress']);
    const copy = openNodeEngine();
    copy.load((await storage.read('pa')).bytes);
    expect(copy.snapshot().project).toMatchObject({ name: 'Blouse', pieceCount: 2 });

    vi.spyOn(console, 'error').mockImplementation(() => {});
    expect(await session.rename('pa', '   ')).toBe(false);
    expect(messages().at(-1)).toEqual(['danger', 'The name is empty. Type a name.']);
  });

  it('deletes projects; when the open one goes, the last saved opens, or a new project', async () => {
    const storage = new MemoryStorage();
    await store(storage, 'pa', 'Shirt', 2);
    await store(storage, 'pb', 'Skirt', 1);
    const { engine, session, ready } = await setup(storage);
    await session.restore(ready);
    expect(projectName(engine)).toBe('Skirt');

    expect(await session.remove('pa')).toBe(true);
    expect(storage.names()).toEqual(['Skirt']);
    expect(projectName(engine)).toBe('Skirt');

    session.newProject();
    await settle();
    engine.dispatch({ type: 'addPiece', name: 'Piece', points: square(0) });
    flushSync();
    expect(await session.remove(session.current!.id)).toBe(true);
    await settle();
    expect(projectName(engine)).toBe('Skirt');
    expect(storage.names(), 'the deleted project is not saved again').toEqual(['Skirt']);

    expect(await session.remove('pb')).toBe(true);
    await settle();
    expect(projectName(engine)).toBe('Untitled');
    expect(storage.names()).toEqual(['Untitled']);
  });
});
