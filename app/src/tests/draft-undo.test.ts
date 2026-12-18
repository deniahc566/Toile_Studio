// Ticket 43: a draft without a keyboard. Undo and Redo act on the draft of the 2D tools first (the
// Editor asks the Tools), the Edit menu's text says so, and the overlay's buttons do what the keys
// do. When Redo may put a point back is Rust's rule (RedoStack, crates/engine/src/redo.rs): the
// fake canvas only gives Rust's answer (`refusePutBack` after a change of the project).
import { afterEach, describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import { Editor } from '../editor.svelte.js';
import { EngineStore } from '../engine.svelte.js';
import { setLocale } from '../i18n/i18n.svelte.js';
import { Tools, type ToolPointer } from '../pattern/tools.svelte.js';
import { FakeToolCanvas } from './fake-canvas.js';
import DraftActionsHarness from './DraftActionsHarness.svelte';
import { openNodeEngine } from './wasm-node.js';

const mouse = (x: number, y: number): ToolPointer => ({
  pointerId: 1,
  pointerType: 'mouse',
  button: 0,
  x,
  y,
  shiftKey: false,
  ctrlKey: false,
  metaKey: false,
});

async function setup() {
  const engine = new EngineStore();
  await engine.load(async () => openNodeEngine());
  engine.dispatch({ type: 'newProject', name: 'Untitled' });
  const editor: Editor = new Editor(
    () => engine,
    () => tools.activeDraft,
  );
  const tools: Tools = new Tools(editor);
  const canvas = new FakeToolCanvas();
  tools.attach(canvas);
  tools.setTool('draw');
  const tap = (...points: [number, number][]) => points.forEach(([x, y]) => tools.pointerDown(mouse(x, y)));
  return { engine, editor, tools, canvas, tap };
}

afterEach(() => setLocale('en', null));

describe('Undo and Redo with a draft (ticket 43)', () => {
  it('Undo removes the draft points one a press, then undoes the last command; Redo puts a point back first', async () => {
    const { engine, editor, tools, canvas, tap } = await setup();
    expect(editor.canUndo, 'a new project: nothing to undo').toBe(false);
    tap([0, 0]);
    expect(editor.canUndo, 'the header button works on the draft').toBe(true);
    expect(editor.undoText).toBe('Undo point');
    expect(editor.undo()).toBe(true);
    expect(canvas.points).toEqual([]);
    expect(editor.canUndo).toBe(false);
    expect([editor.canRedo, editor.redoText]).toEqual([true, 'Redo point']);
    expect(editor.redo()).toBe(true);
    expect(canvas.points).toHaveLength(1);

    // A piece (one command), then a new draft.
    tap([100, 0], [100, 100]);
    expect(tools.close()).toBe(true);
    expect(engine.snapshot?.project?.pieceCount).toBe(1);
    expect(editor.undoText).toBe('Undo add piece');
    tap([200, 0], [300, 0], [300, 100]);
    expect(editor.undoText).toBe('Undo point');
    editor.undo();
    editor.undo();
    expect(canvas.points).toHaveLength(1);
    expect(engine.snapshot?.project?.pieceCount, 'Undo did not touch the piece').toBe(1);
    expect(editor.redo()).toBe(true);
    expect(canvas.points).toHaveLength(2);
    editor.undo();
    editor.undo();
    expect(canvas.points).toEqual([]);
    expect(editor.undoText, 'no draft: Undo is for the commands again').toBe('Undo add piece');
    expect(editor.redoText).toBe('Redo point');
    expect(editor.undo()).toBe(true);
    expect(engine.snapshot?.project?.pieceCount).toBe(0);
    // The project changed: Rust no longer puts a draft point back. The app reads the draft again
    // after each change (PatternView.invalidate), and Redo goes to the command.
    canvas.refusePutBack = true;
    tools.refresh();
    expect(editor.redoText).toBe('Redo add piece');
    expect(editor.redo()).toBe(true);
    expect(engine.snapshot?.project?.pieceCount).toBe(1);
    expect(canvas.points, 'no point came back').toEqual([]);
  });

  it('a stale draft Redo goes to the command, and a new point ends Redo', async () => {
    const { engine, editor, tools, canvas, tap } = await setup();
    tap([0, 0], [100, 0], [100, 100]);
    tools.close();
    tap([200, 0], [300, 0]);
    editor.undo();
    engine.dispatch({ type: 'renamePiece', piece: engine.snapshot!.project!.pieces[0].id, name: 'Front' });
    canvas.refusePutBack = true;
    // Without refresh the draft says it can put back; Rust says no, and Redo has no command to redo.
    expect(editor.redo()).toBe(false);
    expect(canvas.points).toHaveLength(1);
    canvas.refusePutBack = false;
    editor.undo();
    expect(tools.activeDraft?.redoLabel).toBe('draft.point');
    tap([50, 50]);
    expect(tools.activeDraft?.redoLabel, 'a new point').toBeNull();
    expect(editor.redoText).toBe('Redo');
  });

  it('the Edit menu text in Vietnamese', async () => {
    const { editor, tap } = await setup();
    setLocale('vi', null);
    tap([0, 0]);
    expect(editor.undoText).toBe('Hoàn tác: thêm điểm');
    editor.undo();
    expect(editor.redoText).toBe('Làm lại: thêm điểm');
  });
});

describe('the draft buttons (ticket 43; in the 2D pane header since ticket 62)', () => {
  it('shows only with a draft; its buttons remove the last point, cancel and close the piece', async () => {
    const { engine, tools, canvas, tap } = await setup();
    const user = userEvent.setup();
    let focusLost = 0;
    render(DraftActionsHarness, { props: { tools, onfocuslost: () => focusLost++ } });
    expect(screen.queryByRole('group', { name: 'Draw piece' })).toBeNull();
    tap([0, 0], [100, 0]);
    flushSync();
    const group = screen.getByRole('group', { name: 'Draw piece' });
    expect([...group.querySelectorAll('button')].map((b) => b.textContent?.trim())).toEqual(['Remove last point', 'Cancel']);
    tap([100, 100]);
    flushSync();
    expect([...group.querySelectorAll('button')].map((b) => b.textContent?.trim())).toEqual(['Remove last point', 'Cancel', 'Close piece']);

    await user.click(screen.getByRole('button', { name: 'Remove last point' }));
    expect(canvas.points).toHaveLength(2);
    expect(screen.queryByRole('button', { name: 'Close piece' })).toBeNull();
    tap([100, 100]);
    flushSync();
    await user.click(screen.getByRole('button', { name: 'Close piece' }));
    expect(engine.snapshot?.project?.pieceCount).toBe(1);
    expect(screen.queryByRole('group', { name: 'Draw piece' })).toBeNull();
    expect(focusLost, 'the pressed button is gone: the canvas gets the focus').toBe(1);

    tap([0, 0]);
    flushSync();
    await user.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(canvas.points).toEqual([]);
    expect(screen.queryByRole('group')).toBeNull();
  });

  it('a click that the browser moved onto a button from a tap next to it does nothing', async () => {
    const { tools, canvas, tap } = await setup();
    render(DraftActionsHarness, { props: { tools } });
    tap([0, 0], [100, 0]);
    flushSync();
    const remove = screen.getByRole('button', { name: 'Remove last point' });
    // Chromium's touch adjustment: the pointer went down on the canvas, the click comes to the button.
    remove.dispatchEvent(new MouseEvent('click', { bubbles: true, detail: 1 }));
    expect(canvas.points).toHaveLength(2);
    // From the keyboard (detail 0), and after a press on the button, it acts.
    remove.dispatchEvent(new MouseEvent('click', { bubbles: true, detail: 0 }));
    expect(canvas.points).toHaveLength(1);
    remove.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }));
    remove.dispatchEvent(new MouseEvent('click', { bubbles: true, detail: 1 }));
    expect(canvas.points).toHaveLength(0);
  });

  it('Enter on a focused button is that button\'s key, not the draft\'s (isShortcutBlocked); Esc is the draft\'s', async () => {
    const { tools, canvas, tap } = await setup();
    render(DraftActionsHarness, { props: { tools } });
    tap([0, 0], [100, 0], [100, 100]);
    flushSync();
    const cancel = screen.getByRole('button', { name: 'Cancel' });
    const keydown = (key: string) => {
      const event = new KeyboardEvent('keydown', { key, bubbles: true });
      cancel.dispatchEvent(event);
      return tools.keydown(event);
    };
    expect(keydown('Enter'), 'Enter presses Cancel, it does not close the piece').toBe(false);
    expect(canvas.points).toHaveLength(3);
    expect(keydown('Escape')).toBe(true);
    expect(canvas.points).toEqual([]);
  });
});
