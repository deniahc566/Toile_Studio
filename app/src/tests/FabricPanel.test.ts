import { afterEach, describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import { toasts } from '@toile/ui';
import FabricPanel from './FabricPanelHarness.svelte';
import { Editor } from '../editor.svelte.js';
import { EngineStore } from '../engine.svelte.js';
import { bendingLengths, commonFabric, parseColor } from '../fabric/fabric.js';
import { addDesign } from '../design/design.js';
import { designTemplates, fabricPresets, sizeCharts } from '../generated/toile_web.js';
import { openNodeEngine } from './wasm-node.js';

const square = (x: number) => [
  { x, y: 0 },
  { x: x + 100, y: 0 },
  { x: x + 100, y: 100 },
  { x, y: 100 },
];

/** Two pieces: 1 and 6. */
async function setup() {
  const engine = new EngineStore();
  await engine.load(async () => openNodeEngine());
  engine.dispatch({ type: 'newProject', name: 'Untitled' });
  engine.dispatch({ type: 'addPiece', name: 'Piece', points: square(0) });
  engine.dispatch({ type: 'addPiece', name: 'Piece', points: square(200) });
  const editor = new Editor(() => engine);
  render(FabricPanel, { props: { editor, engine } });
  return { engine, editor, user: userEvent.setup() };
}

const project = (engine: EngineStore) => engine.snapshot!.project!;

afterEach(() => toasts.clear());

describe('fabric helpers (ticket 18)', () => {
  it('reads color codes, the common fabric and the bending lengths', () => {
    openNodeEngine();
    expect(parseColor('#1F2A44')).toBe('#1f2a44');
    expect(parseColor('abc')).toBe('#aabbcc');
    expect(parseColor('navy')).toBeNull();
    const piece = (fabric: number | null) => ({ fabric }) as never;
    expect(commonFabric([piece(3), piece(3)])).toBe(3);
    expect(commonFabric([piece(null)])).toBeNull();
    expect(commonFabric([piece(3), piece(null)])).toBeUndefined();
    // 11.768 µN·m at 150 g/m² is a bending length of 20 mm.
    const properties = { bendWarp: 11.768, bendWeft: 11.768 / 8, density: 150 } as never;
    const [warp, weft] = bendingLengths(properties);
    expect(warp).toBeCloseTo(20, 2);
    expect(weft).toBeCloseTo(10, 2);
  });
});

describe('FabricPanel (ticket 18)', () => {
  it('says that leggings in swim knit do not drape well (v2 ticket 37)', async () => {
    const { engine, editor } = await setup();
    const template = designTemplates().find((t) => t.id === 'leggings')!;
    engine.dispatch(addDesign(template, sizeCharts()[0], 'Jersey'));
    const design = project(engine).designs.find((d) => d.template === 'leggings')!;
    const note = 'Leggings in swim knit can slide down, and a seam can stay open. The cotton–spandex jersey drapes them better.';
    editor.select([design.pieces[0]]);
    flushSync();
    expect(screen.queryByText(note)).toBeNull();
    engine.dispatch({ type: 'addFabric', preset: 'swim-knit', name: 'Swim', pieces: design.pieces });
    flushSync();
    expect(screen.getByText(note)).toBeTruthy();
    // A piece that is not of the leggings: no note.
    engine.dispatch({ type: 'addFabric', preset: 'swim-knit', name: 'Swim', pieces: [1] });
    editor.select([1]);
    flushSync();
    expect(screen.queryByText(note)).toBeNull();
  });

  it('adds a library fabric to the selected piece, edits it in one undo step per change, and deletes it', async () => {
    const { engine, editor, user } = await setup();
    await engine.core; // ready
    const denim = fabricPresets().find((p) => p.key === 'denim')!;
    editor.select([1]);
    flushSync();
    expect(screen.getByText('Default fabric (Cotton poplin)')).toBeTruthy();
    expect(screen.getByText(/These pieces have the default fabric: Cotton poplin/)).toBeTruthy();

    // (The selects open in the browser test: bits-ui needs a real browser for that.)
    engine.dispatch({ type: 'addFabric', preset: 'denim', name: 'Denim', pieces: editor.selected });
    flushSync();
    const fabric = project(engine).fabrics[0];
    expect(fabric).toMatchObject({ name: 'Denim', preset: 'denim', color: denim.color, pieces: [1] });
    expect(fabric.properties).toEqual(denim.properties);
    expect(project(engine).pieces.map((p) => p.fabric)).toEqual([fabric.id, null]);
    expect(engine.snapshot?.undo).toBe('undo.addFabric');
    // One select for the fabric; Add fabric is a button that opens the picker (ticket 62).
    expect(screen.getAllByRole('combobox')).toHaveLength(1);
    // The picker is a popover (a dialog) with the list in it.
    expect(screen.getByRole('button', { name: 'Add fabric' }).getAttribute('aria-haspopup')).toBe('dialog');

    const weight = screen.getByRole('spinbutton', { name: 'Weight' }) as HTMLInputElement;
    expect(weight.value).toBe('340.0');
    await user.clear(weight);
    await user.type(weight, '400{Enter}');
    expect(project(engine).fabrics[0].properties.density).toBe(400);
    expect(engine.snapshot?.undo).toBe('undo.changeFabric');

    await user.click(screen.getByRole('button', { name: 'Navy #1f2a44' }));
    expect(project(engine).fabrics[0].color).toBe('#1f2a44');
    expect(engine.snapshot?.undo).toBe('undo.changeFabricColor');
    expect(screen.getByRole('button', { name: 'Navy #1f2a44' }).getAttribute('aria-pressed')).toBe('true');

    const code = screen.getByRole('textbox', { name: 'Color code' }) as HTMLInputElement;
    await user.clear(code);
    await user.type(code, 'blue{Enter}');
    expect(screen.getByText('The color code is not valid. Type a code such as #1f2a44.')).toBeTruthy();
    expect(project(engine).fabrics[0].color).toBe('#1f2a44');
    await user.clear(code);
    await user.type(code, '#8A3B32{Enter}');
    expect(project(engine).fabrics[0].color).toBe('#8a3b32');

    const name = screen.getByRole('textbox', { name: 'Name' }) as HTMLInputElement;
    await user.clear(name);
    await user.type(name, 'Raw denim{Enter}');
    expect(project(engine).fabrics[0].name).toBe('Raw denim');
    expect(engine.snapshot?.undo).toBe('undo.renameFabric');

    engine.dispatch({ type: 'undo' });
    expect(project(engine).fabrics[0].name).toBe('Denim');

    await user.click(screen.getByRole('button', { name: 'Delete fabric' }));
    expect(project(engine).fabrics).toEqual([]);
    expect(project(engine).pieces[0].fabric).toBeNull();
    expect(engine.snapshot?.undo).toBe('undo.deleteFabric');
  });

  it('shows the fabric of more pieces, and the mesh edge note', async () => {
    const { engine, editor, user } = await setup();
    engine.dispatch({ type: 'addFabric', preset: 'silk-satin', name: 'Silk satin', pieces: [1] });
    const silk = project(engine).fabrics[0];
    editor.select([1, 6]);
    flushSync();
    expect(screen.getByText('Different fabrics')).toBeTruthy();
    expect(screen.queryByRole('spinbutton', { name: 'Weight' })).toBeNull();

    engine.dispatch({ type: 'setPieceFabric', pieces: editor.selected, fabric: silk.id });
    flushSync();
    expect(project(engine).pieces.map((p) => p.fabric)).toEqual([silk.id, silk.id]);
    expect(engine.snapshot?.undo).toBe('undo.setFabric');
    expect(screen.getByText('Silk satin')).toBeTruthy();
    expect(screen.getByRole('spinbutton', { name: 'Weight' })).toBeTruthy();
    // Ticket 38: a silk satin drapes as it should with the default 20 mm mesh edge (no warning);
    // more than 28 mm (1.8 × its bending length of 15.4 mm) does not drape as it should.
    expect(screen.queryByRole('status')).toBeNull();
    engine.dispatch({ type: 'setMeshEdgeLength', pieces: editor.selected, length: 30 });
    flushSync();
    expect(screen.getByRole('status').textContent).toMatch(/If the mesh edge length is more than 28 mm, the drape of this fabric is not correct./);
    engine.dispatch({ type: 'setMeshEdgeLength', pieces: editor.selected, length: 28 });
    flushSync();
    expect(screen.queryByRole('status')).toBeNull();

    await user.click(screen.getByRole('button', { name: 'Delete fabric' }));
    expect(project(engine).pieces.map((p) => p.fabric)).toEqual([null, null]);
    expect(screen.getByText('Default fabric (Cotton poplin)')).toBeTruthy();
  });

  it("says when a library fabric's values are not the library's now (ticket 64)", async () => {
    const { engine, editor } = await setup();
    const note = /These are not the library values for Cotton jersey now/;
    engine.dispatch({ type: 'addFabric', preset: 'cotton-jersey', name: 'Cotton jersey', pieces: [1] });
    editor.select([1]);
    flushSync();
    expect(screen.getByText('Source of the values')).toBeTruthy();
    expect(screen.queryByText(note)).toBeNull();

    // An old project's knit, or a copy edited in the inspector: the values differ from the preset's.
    const fabric = project(engine).fabrics[0];
    const properties = { ...fabric.properties, bendWarp: fabric.properties.bendWarp / 3.25 };
    engine.dispatch({ type: 'editFabric', fabric: fabric.id, name: fabric.name, color: fabric.color, properties });
    flushSync();
    expect(screen.getByText(note)).toBeTruthy();
    // The library's values again: no note.
    engine.dispatch({ type: 'undo' });
    flushSync();
    expect(screen.queryByText(note)).toBeNull();
  });

  it('a stretch limit on a library knit without one is an edit of its values (v2 ticket 37)', async () => {
    const { engine, editor } = await setup();
    const note = /These are not the library values for Cotton jersey now/;
    engine.dispatch({ type: 'addFabric', preset: 'cotton-jersey', name: 'Cotton jersey', pieces: [1] });
    editor.select([1]);
    flushSync();
    expect(screen.queryByText(note)).toBeNull();
    // The field says what 0 is.
    expect(screen.getByText(/^0: no limit/)).toBeTruthy();
    const fabric = project(engine).fabrics[0];
    engine.dispatch({ type: 'editFabric', fabric: fabric.id, name: fabric.name, color: fabric.color, properties: { ...fabric.properties, stretchLimit: 50 } });
    flushSync();
    expect(screen.getByText(note)).toBeTruthy();
  });

  it('keeps the quilt controls, and the focus on them, after a change (v2 ticket 36)', async () => {
    const { engine, editor, user } = await setup();
    engine.dispatch({ type: 'addFabric', preset: 'quilted', name: 'Quilted', pieces: [1] });
    editor.select([1]);
    flushSync();
    const size = screen.getByRole('spinbutton', { name: 'Cell size' });
    await user.clear(size);
    await user.type(size, '80{Enter}');
    flushSync();
    expect(project(engine).fabrics[0].quilt).toMatchObject({ size: 80 });
    expect(screen.getByRole('spinbutton', { name: 'Cell size' })).toBe(size);
    expect(document.activeElement).toBe(size);
  });
});
