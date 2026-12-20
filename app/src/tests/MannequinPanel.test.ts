import { afterEach, describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import { toasts } from '@toile/ui';
import MannequinPanel from '../MannequinPanel.svelte';
import { Editor } from '../editor.svelte.js';
import { EngineStore } from '../engine.svelte.js';
import { errorText } from '../i18n/i18n.svelte.js';
import { openNodeEngine } from './wasm-node.js';

async function setup() {
  const engine = new EngineStore();
  await engine.load(async () => openNodeEngine());
  engine.dispatch({ type: 'newProject', name: 'Untitled' });
  engine.dispatch({
    type: 'addPiece',
    name: 'Piece',
    points: [
      { x: 0, y: 0 },
      { x: 100, y: 0 },
      { x: 100, y: 100 },
    ],
  });
  const editor = new Editor(() => engine);
  render(MannequinPanel, { props: { editor, engine } });
  return { engine, editor, user: userEvent.setup() };
}

const mannequin = (engine: EngineStore) => engine.snapshot!.project!.mannequin;
const field = (name: string) => screen.getByRole('spinbutton', { name }) as HTMLInputElement;

afterEach(() => toasts.clear());

describe('MannequinPanel (ticket 44)', () => {
  it('shows the measurements when no piece is selected; each change is one undo step; Reset measurements', async () => {
    const { engine, editor, user } = await setup();
    expect(screen.getByRole('heading', { name: 'Avatar' })).toBeTruthy();
    expect(field('Avatar height').value).toBe('175.0');
    expect(field('Avatar bust').value).toBe('88.0');
    expect(field('Avatar waist').value).toBe('70.0');
    expect(field('Avatar hip').value).toBe('96.0');
    const reset = screen.getByRole('button', { name: 'Reset measurements' }) as HTMLButtonElement;
    expect(reset.disabled).toBe(true);

    await user.clear(field('Avatar height'));
    await user.type(field('Avatar height'), '162{Enter}');
    expect(mannequin(engine)).toEqual({ height: 162, bust: 88, waist: 70, hip: 96, neck: 34, shoulder: 38, backLength: 41, armLength: 59 });
    expect(engine.snapshot?.undo).toBe('undo.changeMannequin');
    await user.clear(field('Avatar hip'));
    await user.type(field('Avatar hip'), '104.5{Enter}');
    expect(mannequin(engine)).toEqual({ height: 162, bust: 88, waist: 70, hip: 104.5, neck: 34, shoulder: 38, backLength: 41, armLength: 59 });

    // A value out of the range is clamped to it (the engine's range: 150–195 cm).
    await user.clear(field('Avatar height'));
    await user.type(field('Avatar height'), '230{Enter}');
    expect(mannequin(engine).height).toBe(195);

    (document.activeElement as HTMLElement).blur();
    engine.dispatch({ type: 'undo' });
    flushSync();
    expect(field('Avatar height').value).toBe('162.0');
    expect(reset.disabled).toBe(false);
    await user.click(reset);
    expect(mannequin(engine)).toEqual({ height: 175, bust: 88, waist: 70, hip: 96, neck: 34, shoulder: 38, backLength: 41, armLength: 59 });
    engine.dispatch({ type: 'undo' });
    expect(mannequin(engine).hip).toBe(104.5);

    // With a piece selected, the piece's sections have the inspector.
    editor.select([1]);
    flushSync();
    expect(screen.queryByRole('heading', { name: 'Avatar' })).toBeNull();
  });

  it('the engine refuses a measurement out of its range with a message', async () => {
    const { engine } = await setup();
    expect(engine.dispatch({ type: 'setMannequin', mannequin: { height: 175, bust: 88, waist: 40, hip: 96, neck: 34, shoulder: 38, backLength: 41, armLength: 59 } })).toBe(false);
    expect(mannequin(engine).waist).toBe(70);
    let message = '';
    try {
      engine.core!.dispatch({ type: 'setMannequin', mannequin: { height: 175, bust: 88, waist: 40, hip: 96, neck: 34, shoulder: 38, backLength: 41, armLength: 59 } });
    } catch (error) {
      message = errorText(error, 'engine.refused');
    }
    expect(message).toBe('The avatar waist is not valid. Type a value from 56 to 112 cm.');
  });
});
