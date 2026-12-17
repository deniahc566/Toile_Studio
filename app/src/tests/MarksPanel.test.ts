import { afterEach, describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import { toasts } from '@toile/ui';
import MarksPanel from '../MarksPanel.svelte';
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
  render(MarksPanel, { props: { editor } });
  return { engine, editor, user: userEvent.setup() };
}

const piece = (engine: EngineStore) => engine.snapshot!.project!.pieces[0];

afterEach(() => toasts.clear());

describe('Marks in the editor', () => {
  it('an internal line and a notch are added, selected with their piece and deleted with Delete', async () => {
    const { engine, editor } = await setup();
    expect(
      editor.addMark({
        type: 'addInternalLine',
        piece: 1,
        points: [
          { x: 20, y: 20 },
          { x: 80, y: 50 },
        ],
      }),
    ).toBe(true);
    expect(editor.selected).toEqual([1]);
    const line = piece(engine).internalLines[0];
    expect(line.points.map((p) => [p.x, p.y])).toEqual([
      [20, 20],
      [80, 50],
    ]);
    expect(editor.addMark({ type: 'addNotch', segment: 3, fraction: 0.25 })).toBe(true);
    expect(piece(engine).notches[0]).toMatchObject({ segment: 3, fraction: 0.25, distance: 25, x: 100, y: 25 });

    // The line's points and segments are in the index: the point inspector and the Select tool use them.
    const segment = line.segments[0].start;
    expect(editor.segment(segment)).toMatchObject({ piece: 1, line: line.id, kind: 'line' });
    editor.selectEdit([], [segment]);
    expect(editor.selectedLines).toEqual([line.id]);
    expect(editor.deleteLabel).toBe('Delete internal line');
    expect(editor.deleteSelection()).toBe(true);
    expect(piece(engine).internalLines).toEqual([]);
    expect(engine.snapshot?.undo).toBe('undo.deleteInternalLine');

    const notch = piece(engine).notches[0].id;
    editor.selectNotches([notch]);
    expect([editor.selectedNotches, editor.selected, editor.selectedPoints]).toEqual([[notch], [1], []]);
    expect(editor.deleteLabel).toBe('Delete notch');
    expect(editor.deleteSelection()).toBe(true);
    expect(piece(engine).notches).toEqual([]);
    expect(editor.selectedNotches).toEqual([]);
    editor.undo();
    expect(piece(engine).notches).toHaveLength(1);
  });

  it('a point of an internal line is a point: it moves and its deletion deletes a line of 2 points', async () => {
    const { engine, editor } = await setup();
    editor.addMark({
      type: 'addInternalLine',
      piece: 1,
      points: [
        { x: 20, y: 20 },
        { x: 80, y: 50 },
      ],
    });
    const id = piece(engine).internalLines[0].points[1].id;
    expect(editor.point(id)).toMatchObject({ x: 80, y: 50, piece: 1 });
    expect(editor.movePoint(id, 90, 90)).toBe(true);
    expect(editor.point(id)).toMatchObject({ x: 90, y: 90 });
    // Outside the piece: refused, with the engine's message.
    expect(editor.movePoint(id, 150, 90)).toBe(false);
    expect(toasts.items.at(-1)?.text).toContain('inside its piece');
    editor.selectEdit([id], []);
    expect(editor.deleteSelection()).toBe(true);
    expect(piece(engine).internalLines).toEqual([]);
  });
});

describe('MarksPanel', () => {
  it('sets the grain angle with the field and the presets, and centers a drawn grainline', async () => {
    const { engine, editor, user } = await setup();
    editor.select([1]);
    flushSync();
    const angle = screen.getByRole('spinbutton', { name: 'Grain angle' }) as HTMLInputElement;
    expect(angle.value).toBe('0.0');
    await user.click(screen.getByRole('button', { name: 'Bias 45°' }));
    expect(piece(engine).grainline.angle).toBe(45);
    expect(engine.snapshot?.undo).toBe('undo.changeGrainAngle');
    expect(screen.getByRole('button', { name: 'Bias 45°' }).getAttribute('aria-pressed')).toBe('true');
    await user.click(screen.getByRole('button', { name: 'Horizontal' }));
    expect(piece(engine).grainline.angle).toBe(90);
    await user.clear(angle);
    await user.type(angle, '135{Enter}');
    expect(piece(engine).grainline.angle, 'kept in (-90, 90]').toBe(-45);
    await user.click(screen.getByRole('button', { name: 'Vertical' }));
    expect(piece(engine).grainline.angle).toBe(0);

    expect(screen.queryByRole('button', { name: 'Center grainline' })).toBeNull();
    engine.dispatch({ type: 'setGrainline', piece: 1, angle: 30, placement: { center: { x: 20, y: 30 }, length: 40 } });
    flushSync();
    expect(piece(engine).grainline).toMatchObject({ automatic: false, center: { x: 20, y: 30 }, length: 40 });
    await user.click(screen.getByRole('button', { name: 'Center grainline' }));
    expect(piece(engine).grainline).toMatchObject({ angle: 30, automatic: true, center: { x: 50, y: 50 } });
  });

  it('shows the counts, and moves and deletes the selected notch', async () => {
    const { engine, editor, user } = await setup();
    editor.addMark({ type: 'addNotch', segment: 3, fraction: 0.25 });
    editor.addMark({ type: 'addNotch', segment: 4, fraction: 0.5 });
    flushSync();
    expect(screen.getByTestId('notch-count').textContent).toBe('2');
    expect(screen.getByTestId('line-count').textContent).toBe('0');
    const notch = piece(engine).notches[0].id;
    editor.selectNotches([notch]);
    flushSync();
    const distance = screen.getByRole('spinbutton', { name: 'Distance from the segment start' }) as HTMLInputElement;
    expect(distance.value).toBe('25.0');
    await user.clear(distance);
    await user.type(distance, '60{Enter}');
    expect(piece(engine).notches[0]).toMatchObject({ fraction: 0.6, x: 100, y: 60 });
    expect(engine.snapshot?.undo).toBe('undo.moveNotch');
    await user.click(screen.getByRole('button', { name: 'Delete notch' }));
    expect(piece(engine).notches).toHaveLength(1);
  });
});
