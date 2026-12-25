import { afterEach, describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import { toasts } from '@toile/ui';
import PointPanel from '../PointPanel.svelte';
import { Editor } from '../editor.svelte.js';
import { EngineStore } from '../engine.svelte.js';
import { openNodeEngine } from './wasm-node.js';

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
  render(PointPanel, { props: { editor } });
  return { engine, editor, user: userEvent.setup() };
}

const field = (name: string) => screen.getByRole('spinbutton', { name }) as HTMLInputElement;
const point = (engine: EngineStore, index: number) => engine.snapshot?.project?.pieces[0].points[index];

afterEach(() => toasts.clear());

describe('PointPanel', () => {
  it('shows nothing without points or segments', async () => {
    const { editor } = await setup();
    editor.select([1]);
    flushSync();
    expect(screen.queryByRole('spinbutton')).toBeNull();
  });

  it('moves one point to a typed position', async () => {
    const { engine, editor, user } = await setup();
    editor.selectEdit([3], []);
    flushSync();
    expect(field('X').value).toBe('100.0');
    await user.clear(field('Y'));
    await user.type(field('Y'), '-20{Enter}');
    expect(point(engine, 1)).toEqual({ id: 3, x: 100, y: -20 });
    expect(engine.snapshot?.undo).toBe('undo.movePoint');
    expect(editor.selected, 'the piece of the point is selected').toEqual([1]);
  });

  it('a typed value goes to its point, also when the selection changes before the field loses the focus', async () => {
    const { engine, editor, user } = await setup();
    editor.selectEdit([3], []);
    flushSync();
    const x = field('X');
    await user.clear(x);
    await user.type(x, '42');
    // A click on the canvas: the selection changes at the press, the blur comes after it.
    editor.selectEdit([4], []);
    x.blur();
    flushSync();
    expect(point(engine, 1)).toEqual({ id: 3, x: 42, y: 0 });
    expect(point(engine, 2)).toEqual({ id: 4, x: 100, y: 100 });
    expect(field('X').value).toBe('100.0');
  });

  it('changes the length and the type of one segment, and adds a point', async () => {
    const { engine, editor, user } = await setup();
    editor.selectEdit([], [2]);
    flushSync();
    expect(field('Length').value).toBe('100.0');
    await user.clear(field('Length'));
    await user.type(field('Length'), '120{Enter}');
    expect(point(engine, 1)).toEqual({ id: 3, x: 120, y: 0 });

    await user.click(screen.getByRole('radio', { name: 'Curve' }));
    expect(engine.snapshot?.project?.pieces[0].segments[0].kind).toBe('cubic');
    expect(field('Start handle X').value).toBe('40.0');
    await user.clear(field('End handle Y'));
    await user.type(field('End handle Y'), '-30{Enter}');
    expect(engine.snapshot?.project?.pieces[0].segments[0].ctrl2).toEqual({ x: 80, y: -30 });

    await user.click(screen.getByRole('button', { name: 'Add point' }));
    expect(engine.snapshot?.project?.pieces[0].pointCount).toBe(5);
    expect(editor.selectedPoints, 'the new point is selected').toHaveLength(1);
  });

  it('gives an edge an elastic with the keyboard, as one undo step (v2 ticket 37)', async () => {
    const { engine, editor, user } = await setup();
    editor.selectEdit([], [2]);
    flushSync();
    const elastic = field('Elastic, share of the edge length');
    await user.clear(elastic);
    await user.type(elastic, '80{Enter}');
    expect(engine.snapshot?.project?.pieces[0].elastics).toMatchObject([{ segment: 2, ratio: 0.8 }]);
    expect(engine.snapshot?.undo).toBe('undo.changeElastic');
    expect(screen.getByTestId('elastic-length').textContent).toContain('80');
    engine.dispatch({ type: 'undo' });
    expect(engine.snapshot?.project?.pieces[0].elastics ?? []).toEqual([]);
  });

  it('the arrow keys move the selected points (Shift: 10 mm) and the points of a selected segment', async () => {
    const { engine, editor } = await setup();
    const key = (k: string, shiftKey = false) => editor.keydown(new KeyboardEvent('keydown', { key: k, shiftKey }));
    expect(key('ArrowRight'), 'nothing selected').toBe(false);
    editor.selectEdit([3], []);
    expect(key('ArrowRight')).toBe(true);
    expect(key('ArrowUp', true)).toBe(true);
    expect(point(engine, 1)).toEqual({ id: 3, x: 101, y: -10 });
    editor.selectEdit([], [4]);
    key('ArrowLeft');
    expect([point(engine, 2), point(engine, 3)]).toEqual([
      { id: 4, x: 99, y: 100 },
      { id: 5, x: -1, y: 100 },
    ]);
    expect(engine.snapshot?.undo).toBe('undo.movePoints');
  });

  it('deletes the selected points, but not below 3', async () => {
    const { engine, editor, user } = await setup();
    editor.selectEdit([2, 3], []);
    flushSync();
    expect(screen.getByText('2 points are selected.')).toBeTruthy();
    await user.click(screen.getByRole('button', { name: 'Delete points' }));
    expect(engine.snapshot?.project?.pieces[0].pointCount).toBe(4);
    expect(toasts.items.map((t) => t.text)).toEqual([
      'A piece needs 3 or more points. Delete fewer points, or delete the piece.',
    ]);
    editor.selectEdit([2], []);
    expect(editor.deleteSelection()).toBe(true);
    expect(engine.snapshot?.project?.pieces[0].pointCount).toBe(3);
  });
});
