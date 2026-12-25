// Ticket 47: the Dart and Pleat tools, the darts and pleats in the editor (with the real engine)
// and the inspector's numbers.
import { afterEach, describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import { toasts } from '@toile/ui';
import DartsPanel from '../DartsPanel.svelte';
import { removedDartsMessage } from '../darts.js';
import { Editor } from '../editor.svelte.js';
import { EngineStore } from '../engine.svelte.js';
import type { Command } from '../generated/toile_web.js';
import { markHint } from '../pattern/hints.js';
import { DART_NOT_ON_OUTLINE, type DartCanvas, type DartHost } from '../pattern/dart-tools.svelte.js';
import { Tools, type ToolPointer } from '../pattern/tools.svelte.js';
import { FakeToolCanvas, overlayButtons, press } from './fake-canvas.js';
import { openNodeEngine } from './wasm-node.js';

const pointer = (x: number, y: number, pointerType = 'mouse', pointerId = 1): ToolPointer => ({
  pointerId,
  pointerType,
  button: 0,
  x,
  y,
  shiftKey: false,
  ctrlKey: false,
  metaKey: false,
});

/** A canvas whose outline is the line y = 0: a press there starts a dart at x; the apex follows the pointer. */
class FakeCanvas extends FakeToolCanvas implements DartCanvas {
  press: { x: number; apex: [number, number] | null } | null = null;

  dartStart(x: number, y: number): boolean {
    this.calls.push(`start ${x} ${y}`);
    this.press = y === 0 ? { x, apex: null } : null;
    return this.press !== null;
  }
  dartTo(x: number, y: number) {
    if (this.press && y >= 5) this.press.apex = [x, y];
  }
  dartEnd(): Command | null {
    const press = this.press;
    this.press = null;
    if (!press) return null;
    const [ax, ay] = press.apex ?? [press.x, 80];
    const length = Math.hypot(ax - press.x, ay);
    const angle = (Math.atan2(ax - press.x, ay) * 180) / Math.PI;
    return { type: 'addDart', segment: 2, position: press.x, width: 20, length, angle };
  }
  dartCancel() {
    this.calls.push('cancel');
    this.press = null;
  }
  pleatCommand(x: number, y: number): Command | null {
    return y === 0 ? { type: 'addPleat', segment: 2, position: x, kind: 'knife', depth: 20, length: 150 } : null;
  }
}

class FakeHost implements DartHost {
  canEdit = true;
  selected: number[] = [];
  added: Command[] = [];
  warnings: string[] = [];
  select(pieces: number[]) {
    this.selected = pieces;
  }
  addPiece() {
    return true;
  }
  addDart(command: Command) {
    this.added.push(command);
    return true;
  }
  warn(key: string) {
    this.warnings.push(key);
  }
}

function tools() {
  const host = new FakeHost();
  const canvas = new FakeCanvas();
  const tools = new Tools(host, undefined, null, null, host);
  tools.attach(canvas, null, null, canvas);
  return { host, canvas, tools };
}

describe('the Dart and Pleat tools', () => {
  it('a press on an edge and a drag put a dart with its apex at the pointer; a click gives the default dart', () => {
    const { host, canvas, tools: t } = tools();
    t.setTool('dart');
    expect(t.pointerDown(pointer(100, 0))).toBe(true);
    t.pointerMove(pointer(100, 40));
    t.pointerMove(pointer(130, 40));
    t.pointerUp(pointer(130, 40));
    expect(host.added).toHaveLength(1);
    expect(host.added[0]).toMatchObject({ type: 'addDart', position: 100, length: 50 });
    // A click: the default dart.
    t.pointerDown(pointer(60, 0));
    t.pointerUp(pointer(60, 0));
    expect(host.added[1]).toMatchObject({ type: 'addDart', position: 60, length: 80, angle: 0 });
    // Away from the outline: a warning, no dart.
    t.pointerDown(pointer(60, 30));
    t.pointerUp(pointer(60, 30));
    expect(host.warnings).toEqual([DART_NOT_ON_OUTLINE]);
    expect(host.added).toHaveLength(2);
    expect(canvas.calls.filter((c) => c.startsWith('start'))).toHaveLength(3);
  });

  it('Esc and another tool cancel a dart drag; a finger tap gives the default dart, a finger drag pans', () => {
    const { host, canvas, tools: t } = tools();
    t.setTool('dart');
    t.pointerDown(pointer(100, 0));
    t.pointerMove(pointer(100, 40));
    expect(t.keydown(new KeyboardEvent('keydown', { key: 'Escape' }))).toBe(true);
    t.pointerUp(pointer(100, 40));
    expect(host.added).toEqual([]);
    expect(canvas.calls).toContain('cancel');
    t.pointerDown(pointer(100, 0));
    t.setTool('select');
    expect(host.added).toEqual([]);
    // A finger: a tap is a click.
    t.setTool('dart');
    expect(t.pointerDown(pointer(80, 0, 'touch', 5))).toBe(false);
    t.pointerUp(pointer(80, 0, 'touch', 5));
    expect(host.added).toEqual([{ type: 'addDart', segment: 2, position: 80, width: 20, length: 80, angle: 0 }]);
    t.pointerDown(pointer(80, 0, 'touch', 6));
    t.pointerMove(pointer(140, 30, 'touch', 6));
    t.pointerUp(pointer(140, 30, 'touch', 6));
    expect(host.added).toHaveLength(1);
  });

  it('while the press of the Dart tool is down, the draft overlay has Cancel (ticket 43): it stops the dart', () => {
    const { host, tools: t } = tools();
    t.setTool('dart');
    expect(t.activeDraft?.open).toBe(false);
    t.pointerDown(pointer(100, 0, 'pen'));
    t.pointerMove(pointer(100, 50, 'pen'));
    expect(overlayButtons(t)).toEqual(['cancel']);
    expect(t.activeDraft?.actions[0].shortcut).toBe('Esc');
    expect(press(t, 'cancel')).toBe(true);
    expect(overlayButtons(t)).toBeNull();
    t.pointerUp(pointer(100, 50, 'pen'));
    expect(host.added).toEqual([]);
    expect(t.activeDraft?.undoLabel).toBeNull();
  });

  it('the Pleat tool adds a knife pleat where a click or a tap is on an edge', () => {
    const { host, tools: t } = tools();
    t.setTool('pleat');
    t.pointerDown(pointer(120, 0));
    t.pointerUp(pointer(70, 0, 'touch', 3));
    t.pointerDown(pointer(70, 0, 'touch', 4));
    t.pointerUp(pointer(70, 0, 'touch', 4));
    t.pointerDown(pointer(120, 30));
    expect(host.added).toEqual([
      { type: 'addPleat', segment: 2, position: 120, kind: 'knife', depth: 20, length: 150 },
      { type: 'addPleat', segment: 2, position: 70, kind: 'knife', depth: 20, length: 150 },
    ]);
    expect(host.warnings).toEqual([DART_NOT_ON_OUTLINE]);
  });

  it('each tool has its hint', () => {
    const line = { pointCount: 0, canFinish: false, finishing: false, piece: null, canPutBack: false, foldNote: null };
    expect(markHint('dart', line)).toBe('Click or tap a straight edge to add a dart. To put its apex, drag from the edge.');
    expect(markHint('pleat', line)).toBe('Click or tap a straight edge to add a knife pleat.');
  });
});

const rectangle = [
  { x: 0, y: 0 },
  { x: 300, y: 0 },
  { x: 300, y: 200 },
  { x: 0, y: 200 },
];

/** A 300 × 200 mm piece: points 2 (0, 0), 3 (300, 0), 4 (300, 200), 5 (0, 200). */
async function project() {
  const engine = new EngineStore();
  await engine.load(async () => openNodeEngine());
  engine.dispatch({ type: 'newProject', name: 'Untitled' });
  engine.dispatch({ type: 'addPiece', name: 'Piece', points: rectangle });
  const editor = new Editor(() => engine);
  return { engine, editor };
}

const piece = (engine: EngineStore) => engine.snapshot!.project!.pieces[0];

afterEach(() => toasts.clear());

describe('darts and pleats in the editor', () => {
  it('a new dart is selected; its numbers change in one undo step each; Delete closes it', async () => {
    const { engine, editor } = await project();
    expect(editor.addDart({ type: 'addDart', segment: 4, position: 150, width: 20, length: 80, angle: 0 })).toBe(true);
    const dart = piece(engine).darts[0];
    expect([editor.selectedDarts, editor.selected, editor.selectedPoints]).toEqual([[dart.id], [1], []]);
    expect(piece(engine).pointCount).toBe(7);
    expect(editor.setDart(dart.id, { width: 30 })).toBe(true);
    expect(engine.snapshot?.undo).toBe('undo.changeDart');
    expect(editor.dart(dart.id)).toMatchObject({ position: 150, width: 30, length: 80 });
    expect(editor.setDart(dart.id, { position: 100 })).toBe(true);
    expect(engine.snapshot?.undo).toBe('undo.moveDart');
    // Refused: off the edge. The engine says why; nothing changes.
    expect(editor.setDart(dart.id, { position: 5 })).toBe(false);
    expect(toasts.items.at(-1)?.text).toBe('The dart or the pleat does not fit on its segment. Make it narrower, or move it away from the ends.');
    expect(editor.dart(dart.id)?.position).toBeCloseTo(100, 9);
    expect(editor.deleteLabel).toBe('Delete dart');
    expect(editor.deleteSelection()).toBe(true);
    expect(piece(engine).darts).toEqual([]);
    expect(piece(engine).pointCount).toBe(4);
    expect(editor.selectedDarts).toEqual([]);
    editor.undo();
    expect(piece(engine).darts).toHaveLength(1);
  });

  it('a pleat: its kind, depth and direction change; another selection clears it', async () => {
    const { engine, editor } = await project();
    editor.addDart({ type: 'addPleat', segment: 2, position: 150, kind: 'knife', depth: 20, length: 150 });
    const pleat = piece(engine).pleats[0];
    expect(editor.selectedPleats).toEqual([pleat.id]);
    expect(pleat.points).toHaveLength(4);
    expect(editor.setPleat(pleat.id, { kind: 'box' })).toBe(true);
    expect(editor.pleat(pleat.id)?.points).toHaveLength(7);
    expect(editor.setPleat(pleat.id, { reverse: true })).toBe(true);
    expect(editor.pleat(pleat.id)?.reverse).toBe(true);
    expect(editor.setPleat(pleat.id, { depth: 15 })).toBe(true);
    expect(editor.pleat(pleat.id)?.depth).toBeCloseTo(15, 9);
    expect(engine.snapshot?.undo).toBe('undo.changePleat');
    expect(editor.deleteLabel).toBe('Delete pleat');
    editor.selectEdit([2], []);
    expect(editor.selectedPleats).toEqual([]);
  });

  it('a dart and a pleat selected together are deleted in one undo step', async () => {
    const { engine, editor } = await project();
    editor.addDart({ type: 'addDart', segment: 4, position: 150, width: 20, length: 80, angle: 0 });
    editor.addDart({ type: 'addPleat', segment: 2, position: 150, kind: 'knife', depth: 20, length: 150 });
    editor.selectDarts([piece(engine).darts[0].id], [piece(engine).pleats[0].id]);
    expect(editor.deleteLabel).toBe('Delete darts and pleats');
    toasts.clear();
    expect(editor.deleteSelection()).toBe(true);
    expect([piece(engine).darts, piece(engine).pleats]).toEqual([[], []]);
    expect(engine.snapshot?.undo).toBe('undo.deleteDartsAndPleats');
    // One message (ticket 62), with Undo: the deleted darts are not "removed" too.
    expect(toasts.items.map((item) => [item.text, item.action?.label])).toEqual([['Toile deleted 1 dart and 1 pleat.', 'Undo']]);
    toasts.items[0].action!.run();
    expect([piece(engine).darts.length, piece(engine).pleats.length]).toEqual([1, 1]);
  });

  it('a deleted point of a dart says what went in one message, with Undo', async () => {
    const { engine, editor } = await project();
    editor.addDart({ type: 'addDart', segment: 4, position: 150, width: 20, length: 80, angle: 0 });
    const segments = piece(engine).segments;
    const apex = segments[segments.findIndex((segment) => segment.start === 4) + 2].start;
    toasts.clear();
    expect(engine.dispatch({ type: 'deletePoints', points: [apex] })).toBe(true);
    expect(piece(engine).darts).toEqual([]);
    expect(toasts.items.map((item) => [item.text, item.action?.label])).toEqual([
      ['Toile deleted 1 point. Toile removed 1 dart. A dart needs its three points in a row on the outline.', 'Undo'],
    ]);
    toasts.items[0].action!.run();
    expect(piece(engine).darts).toHaveLength(1);
  });

  it('an edit that puts a point on a leg removes the dart and says so', async () => {
    const { engine, editor } = await project();
    editor.addDart({ type: 'addDart', segment: 4, position: 150, width: 20, length: 80, angle: 0 });
    const before = engine.snapshot;
    // The dart's first leg starts at the outline point after the hem's start (segment 4).
    const segments = piece(engine).segments;
    const leg = segments[segments.findIndex((segment) => segment.start === 4) + 1].start;
    expect(editor.insertPoint(leg, 0.5)).toBe(true);
    expect(piece(engine).darts).toEqual([]);
    const command: Command = { type: 'insertPoint', segment: leg, t: 0.5 };
    expect(removedDartsMessage(command, before, engine.snapshot)).toBe(
      'Toile removed 1 dart. A dart needs its three points in a row on the outline.',
    );
    expect(toasts.items.map((toast) => toast.text)).toContain(
      'Toile removed 1 dart. A dart needs its three points in a row on the outline.',
    );
    expect(removedDartsMessage({ type: 'undo' }, before, engine.snapshot)).toBeNull();
  });
});

describe('the inspector of a dart and a pleat', () => {
  it('shows the selected dart: a typed number is one command', async () => {
    const { engine, editor } = await project();
    editor.addDart({ type: 'addDart', segment: 4, position: 150, width: 20, length: 80, angle: 0 });
    render(DartsPanel, { props: { editor } });
    const user = userEvent.setup();
    const length = screen.getByRole('spinbutton', { name: 'Dart length' }) as HTMLInputElement;
    expect(length.value).toBe('80.0');
    // The range is the engine's (dartRanges).
    const angle = screen.getByRole('spinbutton', { name: 'Dart angle' });
    expect([angle.getAttribute('aria-valuemin'), angle.getAttribute('aria-valuemax')]).toEqual(['-75', '75']);
    expect(length.getAttribute('aria-valuemax')).toBe('1000');
    await user.clear(length);
    await user.type(length, '100{Enter}');
    flushSync();
    expect(piece(engine).darts[0].length).toBeCloseTo(100, 9);
    expect(engine.snapshot?.undo).toBe('undo.changeDart');
    await user.click(screen.getByRole('button', { name: 'Delete dart' }));
    expect(piece(engine).darts).toEqual([]);
  });

  it('shows the selected pleat with its type and Flip direction', async () => {
    const { engine, editor } = await project();
    editor.addDart({ type: 'addPleat', segment: 2, position: 150, kind: 'knife', depth: 20, length: 150 });
    render(DartsPanel, { props: { editor } });
    const user = userEvent.setup();
    expect((screen.getByRole('spinbutton', { name: 'Pleat depth' }) as HTMLInputElement).value).toBe('20.0');
    await user.click(screen.getByRole('button', { name: 'Flip direction' }));
    expect(piece(engine).pleats[0].reverse).toBe(true);
    await user.click(screen.getByRole('radio', { name: 'Box' }));
    expect(piece(engine).pleats[0].kind).toBe('box');
    await user.click(screen.getByRole('button', { name: 'Delete pleat' }));
    expect(piece(engine).pleats).toEqual([]);
  });
});
