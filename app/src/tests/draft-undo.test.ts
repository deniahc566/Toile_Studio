// Ticket 43: a draft without a keyboard. Undo and Redo act on the draft of the 2D tools first (the
// Editor asks the Tools), the Edit menu's text says so, the overlay's buttons do what the keys do,
// and the hints name the keys only with a keyboard. The fake canvas has the rule of the Rust one
// (crates/engine/src/draft.rs, tested there): a removed point comes back only at the same project
// revision and before a new point.
import { afterEach, describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import { Editor } from '../editor.svelte.js';
import { EngineStore } from '../engine.svelte.js';
import type { Command, DraftClick, DraftSnapshot } from '../generated/toile_web.js';
import { setLocale } from '../i18n/i18n.svelte.js';
import { KeyboardSeen, hintsNameKeys } from '../input/keyboard.svelte.js';
import { Tools, type ToolCanvas, type ToolPointer } from '../pattern/tools.svelte.js';
import DraftActionsHarness from './DraftActionsHarness.svelte';
import { openNodeEngine } from './wasm-node.js';

class FakeCanvas implements ToolCanvas {
  points: { x: number; y: number }[] = [];
  removed: { x: number; y: number }[] = [];
  removedAt = -1;
  constructor(readonly revision: () => number) {}

  setSnap() {}
  pieceAt() {
    return undefined;
  }
  draft(): DraftSnapshot {
    const n = this.points.length;
    return { pointCount: n, canClose: n >= 3, closing: false, canPutBack: this.removed.length > 0 && this.removedAt === this.revision() };
  }
  draftMove() {
    return this.draft();
  }
  draftLeave() {}
  draftClick(x: number, y: number): DraftClick {
    this.points.push({ x, y });
    this.removed = [];
    return 'added';
  }
  draftBack() {
    const point = this.points.pop();
    if (!point) return false;
    if (this.removedAt !== this.revision()) this.removed = [];
    this.removedAt = this.revision();
    this.removed.push(point);
    return true;
  }
  draftPutBack() {
    if (this.removedAt !== this.revision()) this.removed = [];
    const point = this.removed.pop();
    if (point) this.points.push(point);
    return point !== undefined;
  }
  draftClear() {
    this.points = [];
    this.removed = [];
  }
  draftCommand(name: string): Command | null {
    return this.points.length >= 3 ? { type: 'addPiece', name, points: this.points } : null;
  }
}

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
  const canvas = new FakeCanvas(() => engine.snapshot?.revision ?? 0);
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
    // The project changed: Redo cannot put a draft point back. (The app reads the draft again
    // after each change: PatternView.invalidate.)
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
    // Without refresh the draft says it can put back; Rust (here the fake) says no, and Redo has no command to redo.
    expect(editor.redo()).toBe(false);
    expect(canvas.points).toHaveLength(1);
    editor.undo();
    tap([50, 50]);
    expect(tools.activeDraft?.redoLabel).toBeNull();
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

describe('the draft overlay (ticket 43)', () => {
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

  it('Enter on a button presses that button: it does not go to the window as the draft key', async () => {
    const { tools, tap } = await setup();
    render(DraftActionsHarness, { props: { tools } });
    tap([0, 0], [100, 0], [100, 100]);
    flushSync();
    const keys: string[] = [];
    const listen = (event: KeyboardEvent) => keys.push(event.key);
    window.addEventListener('keydown', listen);
    const remove = screen.getByRole('button', { name: 'Remove last point' });
    remove.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
    remove.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    window.removeEventListener('keydown', listen);
    expect(keys).toEqual(['Escape']);
  });
});

describe('a keyboard (ticket 43)', () => {
  it('a key outside a text field is a keyboard; the hints name the keys with one, or at compact density', () => {
    const keydown = (target: EventTarget) => {
      const event = new KeyboardEvent('keydown', { key: 'a' });
      Object.defineProperty(event, 'target', { value: target });
      return event;
    };
    const keyboard = new KeyboardSeen();
    const field = document.createElement('input');
    keyboard.note(keydown(field));
    expect(keyboard.seen, 'the on-screen keyboard types into text fields').toBe(false);
    keyboard.note(keydown(document.body));
    expect(keyboard.seen).toBe(true);

    expect(hintsNameKeys(false, 'touch')).toBe(false);
    expect(hintsNameKeys(true, 'touch')).toBe(true);
    expect(hintsNameKeys(false, 'compact')).toBe(true);
  });
});
