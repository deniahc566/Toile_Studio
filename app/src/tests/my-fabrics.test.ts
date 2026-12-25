// My fabrics (ticket 35): the storage, the list in the app, and adding a copy to a project.
import { afterEach, beforeAll, describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import { toasts } from '@toile/ui';
import FabricPanel from './FabricPanelHarness.svelte';
import { Editor } from '../editor.svelte.js';
import { EngineStore } from '../engine.svelte.js';
import { addMyFabric, fabricDate, freeName, myFabricFrom } from '../fabric/my-fabrics.js';
import { MyFabrics } from '../fabric/my-fabrics.svelte.js';
import { fabricPresets, measureFabric, type FabricMeasurements, type FabricSnapshot } from '../generated/toile_web.js';
import { OpfsStore, checkFabric } from '../storage/opfs-store.js';
import { newFabricId, type MyFabric } from '../storage/types.js';
import { FakeDirectory } from './fake-opfs.js';
import { openNodeEngine } from './wasm-node.js';

/** The worked example of ticket 26: a linen. */
const LINEN: FabricMeasurements = {
  date: '2026-03-04',
  fabricType: 'medium-woven',
  square: 1.85,
  overhangWarp: 50,
  overhangWeft: 44,
  stretchWarp: { mass: 500, length: 102.5 },
  stretchWeft: { mass: 500, length: 104 },
  bias: { mass: 25, length: 102 },
};

beforeAll(() => {
  openNodeEngine(); // starts the engine module: the library of fabrics
});
afterEach(() => toasts.clear());

async function store() {
  const root = new FakeDirectory();
  let time = 1_000_000;
  const opfs = await OpfsStore.open(root, () => (time += 1000));
  return { root, opfs };
}

const denim = () => fabricPresets().find((p) => p.key === 'denim')!;

const entry = (name: string, extra: Partial<MyFabric> = {}): MyFabric => ({
  id: newFabricId(),
  name,
  color: '#1f2a44',
  properties: denim().properties,
  preset: 'denim',
  measurements: null,
  added: 1_700_000_000_000,
  ...extra,
});

const square = (x: number) => [
  { x, y: 0 },
  { x: x + 100, y: 0 },
  { x: x + 100, y: 100 },
  { x, y: 100 },
];

async function engineWithPieces() {
  const engine = new EngineStore();
  await engine.load(async () => openNodeEngine());
  engine.dispatch({ type: 'newProject', name: 'Untitled' });
  engine.dispatch({ type: 'addPiece', name: 'Piece', points: square(0) });
  engine.dispatch({ type: 'addPiece', name: 'Piece', points: square(200) });
  return engine;
}

const project = (engine: EngineStore) => engine.snapshot!.project!;

describe('My fabrics in storage', () => {
  it('keeps fabrics in the order they were added, and replaces one with the same ID', async () => {
    const { opfs } = await store();
    expect(await opfs.listFabrics()).toEqual([]);
    const a = entry('Denim');
    const b = entry('Linen', { color: '#c8b88a' });
    await opfs.putFabric(a);
    await opfs.putFabric(b);
    expect((await opfs.listFabrics()).map((f) => f.name)).toEqual(['Denim', 'Linen']);
    await opfs.putFabric({ ...a, name: 'Denim 2' });
    expect(await opfs.listFabrics()).toEqual([{ ...a, name: 'Denim 2' }, b]);
  });

  it('renames and deletes a fabric; an unknown ID is no error', async () => {
    const { opfs } = await store();
    const a = entry('Denim');
    const b = entry('Linen');
    await opfs.putFabric(a);
    await opfs.putFabric(b);
    await opfs.renameFabric(a.id, '  Blue denim ');
    await opfs.renameFabric('fnone', 'X');
    await expect(opfs.renameFabric(a.id, '  ')).rejects.toThrow('storage.nameNotValid');
    expect((await opfs.listFabrics()).map((f) => f.name)).toEqual(['Blue denim', 'Linen']);
    await opfs.removeFabric(a.id);
    await opfs.removeFabric(a.id);
    expect((await opfs.listFabrics()).map((f) => f.id)).toEqual([b.id]);
  });

  it('keeps the measurements and the date of a measured fabric', async () => {
    const { opfs } = await store();
    const measurements = LINEN;
    const measured = entry('Canvas', { preset: null, measurements });
    await opfs.putFabric(measured);
    const [back] = await opfs.listFabrics();
    expect(back.measurements).toEqual(measurements);
    expect(fabricDate(back)).toBe('2026-03-04');
    expect(fabricDate(entry('Denim', { added: Date.UTC(2026, 4, 6, 12) }))).toBe('2026-05-06');
  });

  it('two stores on the same files see the changes of each other', async () => {
    const { root, opfs } = await store();
    const other = await OpfsStore.open(root);
    await opfs.putFabric(entry('Denim'));
    await other.putFabric(entry('Linen'));
    expect((await opfs.listFabrics()).map((f) => f.name)).toEqual(['Denim', 'Linen']);
  });

  it('a crash during a write keeps the list before it', async () => {
    const { root, opfs } = await store();
    await opfs.putFabric(entry('Denim'));
    await opfs.putFabric(entry('Linen'));
    root.crash = { afterBytes: 40 };
    await expect(opfs.putFabric(entry('Lost'))).rejects.toThrow('crash');
    expect((await opfs.listFabrics()).map((f) => f.name)).toEqual(['Denim', 'Linen']);
    await opfs.putFabric(entry('Silk'));
    expect((await opfs.listFabrics()).map((f) => f.name)).toEqual(['Denim', 'Linen', 'Silk']);
  });

  it('leaves out a damaged entry, and refuses one with a wrong shape', async () => {
    const { root, opfs } = await store();
    const good = entry('Denim');
    await opfs.putFabric(good);
    expect(checkFabric({ ...good, color: 'blue' })).toBeNull();
    expect(checkFabric({ ...good, id: '../x' })).toBeNull();
    expect(checkFabric({ ...good, properties: { ...good.properties, density: Number.NaN } })).toBeNull();
    expect(checkFabric({ ...good, name: '  ' })).toBeNull();
    await expect(opfs.putFabric({ ...good, id: 'bad id' })).rejects.toThrow('storage.fabricNotValid');
    // A file that is not a slot is not used; the other slot (or an empty list) stays.
    root.file('toile/my-fabrics.0')!.data = new TextEncoder().encode('not a slot');
    root.file('toile/my-fabrics.1')?.data && (root.file('toile/my-fabrics.1')!.data = new Uint8Array(3));
    expect(await opfs.listFabrics()).toEqual([]);
  });

  it('projects and My fabrics do not touch each other', async () => {
    const { opfs } = await store();
    await opfs.write('p1', 'Shirt', new TextEncoder().encode('one'));
    await opfs.putFabric(entry('Denim'));
    expect((await opfs.list()).map((p) => p.name)).toEqual(['Shirt']);
    await opfs.remove('p1');
    expect(await opfs.listFabrics()).toHaveLength(1);
  });
});

describe('the list of My fabrics in the app', () => {
  const snapshot = (name: string): FabricSnapshot => ({
    id: 3,
    name,
    preset: 'denim',
    color: '#1f2a44',
    properties: denim().properties,
    measurements: null,
    quilt: null,
    pieces: [1],
  });

  it('saves a copy with a free name, renames and deletes', async () => {
    const { opfs } = await store();
    const mine = new MyFabrics(opfs);
    expect(mine.available).toBe(true);
    const first = await mine.save(snapshot('Denim'));
    const second = await mine.save(snapshot('Denim'));
    expect([first?.name, second?.name]).toEqual(['Denim', 'Denim 2']);
    expect(first).toMatchObject({ color: '#1f2a44', preset: 'denim', measurements: null });
    expect(first?.id).not.toBe(second?.id);
    expect(await mine.rename(first!.id, ' Old jeans ')).toBe(true);
    expect(await mine.rename(first!.id, '  ')).toBe(false);
    expect(mine.items.map((f) => f.name)).toEqual(['Old jeans', 'Denim 2']);
    expect(await mine.remove(second!.id)).toBe(true);
    // A new session reads the same list from storage.
    const again = new MyFabrics(opfs);
    await again.refresh();
    expect(again.items.map((f) => f.name)).toEqual(['Old jeans']);
  });

  it('shows a message and keeps the list if storage fails', async () => {
    const { root, opfs } = await store();
    const mine = new MyFabrics(opfs);
    await mine.save(snapshot('Denim'));
    root.crash = { afterBytes: 0 };
    expect(await mine.save(snapshot('Linen'))).toBeNull();
    expect(mine.items.map((f) => f.name)).toEqual(['Denim']);
    expect(toasts.items.some((t) => /cannot save the fabric to My fabrics/.test(t.text))).toBe(true);
  });

  it('without storage, it is empty and not available', async () => {
    const mine = new MyFabrics(null);
    expect(mine.available).toBe(false);
    expect(await mine.save(snapshot('Denim'))).toBeNull();
    expect(mine.items).toEqual([]);
  });

  it('makes names that are free', () => {
    expect(freeName('Denim', [])).toBe('Denim');
    expect(freeName('Denim', ['Denim', 'Denim 2'])).toBe('Denim 3');
    expect(myFabricFrom(snapshot('Denim'), [entry('Denim')]).name).toBe('Denim 2');
  });
});

describe('adding a fabric of My fabrics to a project', () => {
  it('adds a copy with its own values and puts it on the pieces: one undo step', async () => {
    const engine = await engineWithPieces();
    const mine = entry('Heavy denim', {
      color: '#223355',
      properties: { ...denim().properties, density: 410, bendWarp: 20 },
    });
    const undoBefore = engine.snapshot!.undo;
    const id = addMyFabric(engine, mine, [1]);
    expect(id).not.toBeNull();
    const [fabric] = project(engine).fabrics;
    expect(fabric).toMatchObject({ id, name: 'Heavy denim', color: '#223355', preset: 'denim', measurements: null, pieces: [1] });
    expect(fabric.properties).toEqual(mine.properties);
    expect(project(engine).pieces.map((p) => p.fabric)).toEqual([id, null]);
    expect(engine.snapshot!.undo).toBe('undo.addFabric');

    engine.dispatch({ type: 'undo' });
    expect(project(engine).fabrics).toEqual([]);
    expect(project(engine).pieces.map((p) => p.fabric)).toEqual([null, null]);
    expect(engine.snapshot!.undo).toBe(undoBefore);
    engine.dispatch({ type: 'redo' });
    expect(project(engine).fabrics[0].name).toBe('Heavy denim');
    expect(project(engine).pieces[0].fabric).toBe(id);
  });

  it('adds a copy of a measured fabric with its measurements, and the edited values', async () => {
    const engine = await engineWithPieces();
    const measurements = LINEN;
    const values = measureFabric(measurements);
    expect(values.problems).toEqual([]);
    const { stretchWarp, stretchWeft, shear, bendWarp, bendWeft } = values;
    const properties = { stretchWarp: stretchWarp!, stretchWeft: stretchWeft!, shear: shear!, bendWarp: bendWarp!, bendWeft: bendWeft!, density: 200, thickness: 0.9, friction: 0.4 };
    const mine = entry('Canvas', { preset: null, measurements, color: '#445566', properties });
    const id = addMyFabric(engine, mine, [1, 6]);
    const [fabric] = project(engine).fabrics;
    expect(fabric).toMatchObject({ id, name: 'Canvas', preset: null, color: '#445566', pieces: [1, 6] });
    expect(fabric.measurements).toEqual(measurements);
    expect(fabric.properties).toEqual(properties);
    expect(engine.snapshot!.undo).toBe('undo.addMeasuredFabric');
    engine.dispatch({ type: 'undo' });
    expect(project(engine).fabrics).toEqual([]);
  });

  it('adds the same fabric twice as two copies with free names; the project keeps its copy', async () => {
    const engine = await engineWithPieces();
    const mine = entry('Denim');
    addMyFabric(engine, mine, [1]);
    addMyFabric(engine, mine, [6]);
    expect(project(engine).fabrics.map((f) => f.name)).toEqual(['Denim', 'Denim 2']);
    // Deleting or renaming the entry in My fabrics changes nothing in the project.
    const { opfs } = await store();
    const list = new MyFabrics(opfs);
    await opfs.putFabric(mine);
    await list.refresh();
    await list.remove(mine.id);
    expect(project(engine).fabrics.map((f) => f.name)).toEqual(['Denim', 'Denim 2']);
  });

  it('with no pieces it only adds the fabric; a library fabric that is gone starts from the default', async () => {
    const engine = await engineWithPieces();
    const id = addMyFabric(engine, entry('Old', { preset: 'no-such-fabric' }), []);
    expect(project(engine).fabrics).toMatchObject([{ id, name: 'Old', pieces: [] }]);
    expect(project(engine).pieces.map((p) => p.fabric)).toEqual([null, null]);
  });

  it('a refused fabric changes nothing and leaves no gesture open', async () => {
    const engine = await engineWithPieces();
    const undoBefore = engine.snapshot!.undo;
    const bad = entry('Bad', { properties: { ...denim().properties, density: -5 } });
    expect(addMyFabric(engine, bad, [1])).toBeNull();
    expect(project(engine).fabrics).toEqual([]);
    expect(engine.snapshot!.undo).toBe(undoBefore);
    toasts.clear();
    expect(addMyFabric(engine, entry('Denim'), [1])).not.toBeNull();
    expect(engine.snapshot!.undo).toBe('undo.addFabric');
  });
});

describe('My fabrics in the inspector', () => {
  async function panel() {
    const engine = await engineWithPieces();
    const editor = new Editor(() => engine);
    const { opfs } = await store();
    const myFabrics = new MyFabrics(opfs);
    render(FabricPanel, { props: { editor, engine, myFabrics } });
    editor.select([1]);
    flushSync();
    return { engine, editor, myFabrics, opfs, user: userEvent.setup() };
  }

  it('Save to My fabrics keeps a copy; Manage renames it and asks before it deletes it', async () => {
    const { engine, myFabrics, opfs, user } = await panel();
    // No project fabric yet: nothing to save.
    expect(screen.queryByRole('button', { name: 'Save to My fabrics' })).toBeNull();
    engine.dispatch({ type: 'addFabric', preset: 'denim', name: 'Denim', pieces: [1] });
    flushSync();
    await user.click(screen.getByRole('button', { name: 'Save to My fabrics' }));
    expect(myFabrics.items.map((f) => f.name)).toEqual(['Denim']);
    expect((await opfs.listFabrics()).map((f) => f.name)).toEqual(['Denim']);
    expect(toasts.items.map((t) => t.text)).toContain('Saved "Denim" to My fabrics.');
    // The project fabric did not change (no undo step).
    expect(engine.snapshot?.undo).toBe('undo.addFabric');

    await user.click(screen.getByRole('button', { name: 'Manage My fabrics' }));
    const name = await screen.findByRole('textbox', { name: 'Name of Denim' });
    await user.clear(name);
    await user.type(name, 'Old jeans{Enter}');
    expect((await opfs.listFabrics()).map((f) => f.name)).toEqual(['Old jeans']);
    expect(project(engine).fabrics[0].name).toBe('Denim');

    await user.click(screen.getByRole('button', { name: 'Delete Old jeans' }));
    expect(await opfs.listFabrics()).toHaveLength(1);
    await user.click(screen.getByRole('button', { name: 'Keep' }));
    await user.click(screen.getByRole('button', { name: 'Delete Old jeans' }));
    await user.click(screen.getByRole('button', { name: 'Delete' }));
    expect(await opfs.listFabrics()).toEqual([]);
    expect(screen.getByText(/No fabrics yet/)).toBeTruthy();
    // The project keeps its copy.
    expect(project(engine).fabrics.map((f) => f.name)).toEqual(['Denim']);
  });

  it('has no Save or Manage button when the device cannot keep fabrics', async () => {
    const engine = await engineWithPieces();
    const editor = new Editor(() => engine);
    render(FabricPanel, { props: { editor, engine, myFabrics: new MyFabrics(null) } });
    editor.select([1]);
    engine.dispatch({ type: 'addFabric', preset: 'denim', name: 'Denim', pieces: [1] });
    flushSync();
    expect(screen.queryByRole('button', { name: 'Save to My fabrics' })).toBeNull();
    expect(screen.queryByRole('button', { name: 'Manage My fabrics' })).toBeNull();
  });
});
