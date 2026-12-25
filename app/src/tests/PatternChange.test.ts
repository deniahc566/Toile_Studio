import { afterEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { untrack } from 'svelte';
import { toasts } from '@toile/ui';
import { Editor } from '../editor.svelte.js';
import { EngineStore } from '../engine.svelte.js';
import type { Command } from '../generated/toile_web.js';
import PatternChange from '../reshape/PatternChange.svelte';
import { openNodeEngine } from './wasm-node.js';

const square = [
  { x: 0, y: 0 },
  { x: 100, y: 0 },
  { x: 100, y: 100 },
  { x: 0, y: 100 },
];

const frame = () => new Promise((resolve) => requestAnimationFrame(() => setTimeout(resolve)));

/** The panel over a selected square, with a canvas that says what it draws. */
async function setup() {
  const engine = new EngineStore();
  await engine.load(async () => openNodeEngine());
  engine.dispatch({ type: 'newProject', name: 'Untitled' });
  engine.dispatch({ type: 'addPiece', name: 'Piece', points: square });
  const editor = new Editor(() => engine);
  editor.select([1]);
  const preview = vi.fn((_command: Command | null) => ({ smoothed: 0, difference: 0 }));
  const view = {
    tools: { picker: null, pickerGrabs: null },
    preview,
    pick: () => null,
    // A place along the outline: from the first point, to the right.
    pointAlong: (_piece: number, at: number) => {
      // The canvas reads the engine itself: nothing here tells Svelte of a change.
      const first = untrack(() => engine.snapshot!.project!.pieces[0].points[0]);
      return { x: first.x + at, y: first.y };
    },
  };
  render(PatternChange, { props: { editor, view: view as never } });
  /** The first point of the first cut line of the last preview. */
  const drawn = () => {
    const command = preview.mock.lastCall?.[0];
    return command?.type === 'slashSpread' ? [command.lines].flat(2)[0] : undefined;
  };
  return { engine, user: userEvent.setup(), preview, drawn };
}

async function drawALine(user: ReturnType<typeof userEvent.setup>) {
  await user.click(screen.getByRole('button', { name: 'Slash and spread' }));
  await user.click(screen.getByRole('radio', { name: 'My own' }));
  await user.click(screen.getByRole('button', { name: 'Add an end' }));
  await user.click(screen.getByRole('button', { name: 'Add an end' }));
  await frame();
}

afterEach(() => toasts.clear());

describe('Change the pattern', () => {
  it('the preview follows an edit of the outline and an undo', async () => {
    const { engine, user, drawn } = await setup();
    await drawALine(user);
    expect(drawn()).toEqual({ x: 0, y: 0 });
    engine.dispatch({ type: 'movePoints', points: [engine.snapshot!.project!.pieces[0].points[0].id], delta: { x: -5, y: 0 } });
    await frame();
    expect(drawn()).toEqual({ x: -5, y: 0 });
    engine.dispatch({ type: 'undo' });
    await frame();
    expect(drawn()).toEqual({ x: 0, y: 0 });
  });

  it('many changes between two frames make one preview', async () => {
    const { engine, user, preview } = await setup();
    await drawALine(user);
    preview.mockClear();
    const point = engine.snapshot!.project!.pieces[0].points[0].id;
    for (let i = 0; i < 5; i++) {
      engine.dispatch({ type: 'movePoints', points: [point], delta: { x: -1, y: 0 } });
      await Promise.resolve();
    }
    await frame();
    expect(preview.mock.calls.length).toBe(1);
  });
});
