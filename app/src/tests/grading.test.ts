import { afterEach, describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import { toasts } from '@toile/ui';
import { Editor } from '../editor.svelte.js';
import { EngineStore } from '../engine.svelte.js';
import GradingPanel from './GradingPanelHarness.svelte';
import { evenSteps, gradingUi, nextSizeName, rowStep } from '../grade/grading.svelte.js';
import { PatternView } from '../pattern/pattern-view.svelte.js';
import { patternDxf } from '../pattern-dxf/export.js';
import { exportSizes } from '../pattern-export.js';
import SeamsPanel from '../SeamsPanel.svelte';
import { Seams } from '../seams.svelte.js';
import { openNodeEngine } from './wasm-node.js';
import type { Engine } from '../generated/toile_web.js';
import { scrubGesture } from '../scrub-gesture.js';

const square = [
  { x: 0, y: 0 },
  { x: 100, y: 0 },
  { x: 100, y: 100 },
  { x: 0, y: 100 },
];

/** A project with the square: points 2 (0, 0), 3 (100, 0), 4 (100, 100) and 5 (0, 100). */
async function setup() {
  const engine = new EngineStore();
  await engine.load(async () => openNodeEngine());
  engine.dispatch({ type: 'newProject', name: 'Untitled' });
  engine.dispatch({ type: 'addPiece', name: 'Piece', points: square });
  const editor = new Editor(() => engine);
  const view = new PatternView(editor);
  render(GradingPanel, { props: { editor, engine, view } });
  return { engine, editor, view, user: userEvent.setup() };
}

const grading = (engine: EngineStore) => engine.snapshot?.project?.grading;
const field = (name: string) => screen.getByRole('spinbutton', { name }) as HTMLInputElement;
const button = (name: string) => screen.getByRole('button', { name });

async function type(user: ReturnType<typeof userEvent.setup>, name: string, text: string) {
  await user.clear(field(name));
  await user.type(field(name), `${text}{Enter}`);
  flushSync();
}

afterEach(() => {
  toasts.clear();
  Object.assign(gradingUi, { oneSize: false, point: null, piece: null, flipX: false, flipY: false });
});

describe('the steps of the sizes', () => {
  it('reads the step between two sizes, and knows equal steps', () => {
    const steps = [{ x: -5, y: 0 }, { x: 0, y: 0 }, { x: 5, y: 0 }];
    expect(rowStep(steps, 1)).toEqual({ x: 5, y: 0 });
    expect(evenSteps(steps)).toBe(true);
    expect(evenSteps([...steps.slice(0, 2), { x: 9, y: 0 }])).toBe(false);
  });

  it('names a new size after the last one', () => {
    expect(nextSizeName(['S', 'M', 'L'])).toBe('XL');
    expect(nextSizeName(['36', '38'])).toBe('XS');
    expect(nextSizeName(['XS', 'S', 'M', 'L', 'XL', 'XXL', 'XXXL'])).toBe('8');
  });

  it('prints the sizes of the table, else the chart sizes of a template design', () => {
    const charts = [{ id: 'vn-women', sizes: ['S', 'M'] }];
    const design = [{ live: true, shown: true }];
    expect(exportSizes({ grading: { sizes: ['36', '38'] }, designs: [] }, charts)).toEqual(['36', '38']);
    expect(exportSizes({ designs: design }, charts)).toEqual(['S', 'M']);
    expect(exportSizes({ designs: [] }, charts)).toEqual([]);
  });
});

describe('the DXF of a graded pattern', () => {
  it('has a block for each size of the table', async () => {
    const core = openNodeEngine();
    const engine = new EngineStore();
    await engine.load(async () => core);
    engine.dispatch({ type: 'newProject', name: 'Untitled' });
    engine.dispatch({ type: 'addPiece', name: 'Piece', points: square });
    engine.dispatch({ type: 'setSizes', sizes: [{ name: '36' }, { name: '38' }], base: 0 });
    const project = engine.snapshot!.project!;
    const text = patternDxf(core, project, { flavor: 'aama', allSizes: true }, exportSizes(project, []));
    const blocks = [...text.matchAll(/\r\nBLOCK\r\n8\r\n0\r\n2\r\n([^\r]+)\r\n/g)].map((match) => match[1]);
    expect(blocks).toEqual(['PIECE_1_36', 'PIECE_1_38']);
  });
});

describe('the panel of the sizes, two points', () => {
  it('a typed X keeps the Y of each point, and one scrub is one undo step', async () => {
    const { engine, editor, user } = await setup();
    engine.dispatch({ type: 'setSizes', sizes: ['S', 'M', 'L'].map((name) => ({ name })), base: 1 });
    engine.dispatch({ type: 'setSteps', points: [3], y: 2 });
    engine.dispatch({ type: 'setSteps', points: [4], y: 7 });
    editor.selectEdit([3, 4], []);
    flushSync();
    await type(user, 'Step to each next size: X', '5');
    const steps = () => [3, 4].map((id) => (engine.core as Engine).stepsOf(id)![2]);
    expect(steps()).toEqual([{ x: 5, y: 2 }, { x: 5, y: 7 }]);

    const listen = (event: Event) => scrubGesture(engine, event as PointerEvent);
    window.addEventListener('pointerdown', listen);
    const label = field('Step to each next size: X').closest('.tl-num')!.querySelector('label')!;
    const pointer = (type: string, clientX: number) =>
      label.dispatchEvent(new MouseEvent(type, { bubbles: true, button: 0, clientX }));
    pointer('pointerdown', 100);
    pointer('pointermove', 120);
    flushSync();
    pointer('pointermove', 160);
    flushSync();
    pointer('pointerup', 160);
    window.removeEventListener('pointerdown', listen);
    expect(steps()[0].x).toBeGreaterThan(5);
    engine.dispatch({ type: 'undo' });
    expect(steps()).toEqual([{ x: 5, y: 2 }, { x: 5, y: 7 }]);
  });

  it('forgets what was copied in another project', async () => {
    const { engine, editor, user } = await setup();
    const add = () => {
      engine.dispatch({ type: 'setSizes', sizes: ['S', 'M'].map((name) => ({ name })), base: 0 });
      editor.selectEdit([engine.snapshot!.project!.pieces[0].points[1].id], []);
      flushSync();
    };
    add();
    await user.click(button('Copy steps'));
    flushSync();
    expect((button('Paste steps') as HTMLButtonElement).disabled).toBe(false);
    engine.dispatch({ type: 'newProject', name: 'Other' });
    engine.dispatch({ type: 'addPiece', name: 'Piece', points: square });
    add();
    expect((button('Paste steps') as HTMLButtonElement).disabled).toBe(true);
  });
});

describe('GradingPanel', () => {
  it('adds sizes, shows the nest and takes one step for each size', async () => {
    const { engine, editor, view, user } = await setup();
    await user.click(button('Add sizes'));
    expect(grading(engine)).toMatchObject({ sizes: ['S', 'M', 'L'], base: 1, shown: 1 });
    expect(view.nest).toBe(true);

    editor.selectEdit([3], []);
    flushSync();
    await type(user, 'Step to each next size: X', '5');
    expect(engine.snapshot?.undo).toBe('undo.gradePoints');
    await user.click(screen.getByRole('radio', { name: 'L' }));
    expect(grading(engine)?.shown).toBe(2);
    expect(engine.snapshot?.undo).toBe('undo.showSize');
    expect(field('Step to each next size: X').value).toBe('5.0');
  });

  it('gives each size its own step, and copies the steps to another point, mirrored', async () => {
    const { engine, editor, user } = await setup();
    await user.click(button('Add sizes'));
    editor.selectEdit([3], []);
    flushSync();
    await user.click(screen.getByRole('switch', { name: 'A different step for each size' }));
    await type(user, 'M → L: X', '8');
    expect(field('S → M: X').value).toBe('0.0');
    await user.click(button('Copy steps'));
    editor.selectEdit([2], []);
    flushSync();
    await user.click(button('Paste steps'));
    await user.click(screen.getByRole('switch', { name: 'Mirror left to right' }));
    await user.click(button('Paste steps'));
    expect(field('M → L: X').value).toBe('-8.0');
    expect(engine.snapshot?.undo).toBe('undo.gradePoints');
  });

  it('renames, adds, moves and deletes sizes, each as one step', async () => {
    const { engine, user } = await setup();
    await user.click(button('Add sizes'));
    await user.click(button('Change the size list'));
    await user.click(button('Add a size'));
    expect(grading(engine)?.sizes).toEqual(['S', 'M', 'L', 'XL']);
    const name = screen.getByRole('textbox', { name: 'Name of size 1' });
    await user.clear(name);
    await user.type(name, '36{Enter}');
    expect(grading(engine)?.sizes[0]).toBe('36');
    await user.click(button('Move size 36 down'));
    expect(grading(engine)?.sizes).toEqual(['M', '36', 'L', 'XL']);
    expect(grading(engine)?.base, 'the base size moves with its row').toBe(0);
    await user.click(button('Delete size 36'));
    expect(grading(engine)?.sizes).toEqual(['M', 'L', 'XL']);
    await user.click(button('Make XL the base size'));
    expect(grading(engine)?.base).toBe(2);
    await user.click(button('Delete all sizes'));
    expect(grading(engine)?.sizes ?? []).toEqual([]);
  });
});

describe('the seam list (v2 ticket 33)', () => {
  it('shows the size in which a seam does not fit, with the difference', async () => {
    const engine = new EngineStore();
    await engine.load(async () => openNodeEngine());
    engine.dispatch({ type: 'newProject', name: 'Untitled' });
    engine.dispatch({ type: 'addPiece', name: 'Left', points: square });
    engine.dispatch({ type: 'addPiece', name: 'Right', points: square.map((p) => ({ x: p.x + 200, y: p.y })) });
    const [left, right] = engine.snapshot!.project!.pieces;
    const side = (piece: typeof left, i: number) => ({ piece: piece.id, from: piece.points[i].id, to: piece.points[(i + 1) % 4].id });
    engine.dispatch({ type: 'addSeam', a: side(left, 1), b: side(right, 3) });
    engine.dispatch({ type: 'setSizes', sizes: [{ name: 'S' }, { name: 'M' }, { name: 'L' }], base: 1 });
    // The bottom of the left piece's side goes down 4 mm each size.
    engine.dispatch({ type: 'setSteps', points: [left.points[2].id], x: 0, y: 4 });
    const seams = new Seams(() => engine);
    render(SeamsPanel, { props: { seams, sizes: engine.snapshot!.project!.grading } });
    expect(screen.getByTestId('seam-row').textContent).toContain('S Δ 4.0 mm +1');
    seams.select([engine.snapshot!.project!.seams[0].id]);
    flushSync();
    const gaps = screen.getAllByTestId('seam-size-gap').map((p) => p.textContent?.trim());
    expect(gaps).toEqual(['Size S: side A is shorter by 4.0 mm.', 'Size L: side A is longer by 4.0 mm.']);
  });
});
