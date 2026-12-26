// Ticket 10: the seams store (selection, sew, flip, delete), the "Toile removed 1 seam." message,
// and the Sew tool's state and keys (the hit tests are in Rust: crates/web/src/pattern_sew.rs).
import { afterEach, describe, expect, it } from 'vitest';
import { toasts } from '@toile/ui';
import { EngineStore } from '../engine.svelte.js';
import { designTemplates, sizeCharts, type Command, type SewClick, type SewSnapshot } from '../generated/toile_web.js';
import { addDesign } from '../design/design.js';
import { Seams, removedSeamsMessage } from '../seams.svelte.js';
import { NO_SEW, SewTool, type SewCanvas } from '../pattern/sew-tool.svelte.js';
import { sewHint } from '../pattern/hints.js';
import { Tools, type ToolPointer } from '../pattern/tools.svelte.js';
import { overlayButtons, press } from './fake-canvas.js';
import { openNodeEngine } from './wasm-node.js';

const square = (x: number) => [
  { x, y: 0 },
  { x: x + 100, y: 0 },
  { x: x + 100, y: 100 },
  { x, y: 100 },
];

async function setup() {
  const engine = new EngineStore();
  await engine.load(async () => openNodeEngine());
  engine.dispatch({ type: 'newProject', name: 'Untitled' });
  engine.dispatch({ type: 'addPiece', name: 'Piece', points: square(0) });
  engine.dispatch({ type: 'addPiece', name: 'Piece', points: square(200) });
  const [first, second] = engine.snapshot!.project!.pieces;
  const seams = new Seams(() => engine);
  /** Side A: the right edge of the first piece. Side B: the left edge of the second piece. */
  const command: Command = {
    type: 'addSeam',
    a: { piece: first.id, from: first.points[1].id, to: first.points[2].id },
    b: { piece: second.id, from: second.points[3].id, to: second.points[0].id },
  };
  return { engine, seams, first, second, command };
}

const key = (k: string, init: KeyboardEventInit = {}) => new KeyboardEvent('keydown', { key: k, ...init });
const messages = () => toasts.items.map((t) => [t.tone, t.text]);

afterEach(() => toasts.clear());

describe('Seams', () => {
  it('sews two edges as one undo step and selects the new seam', async () => {
    const { engine, seams, first, second, command } = await setup();
    expect(seams.canEdit).toBe(true);
    expect(seams.sew(command)).toBe(true);
    expect(seams.list).toMatchObject([
      { number: 1, tag: 'S1', color: 0, a: { piece: first.id, length: 100 }, b: { piece: second.id, length: 100 } },
    ]);
    expect(seams.list[0]).toMatchObject({ difference: 0, unequal: false });
    expect(seams.selected).toEqual([seams.list[0].id]);
    expect(seams.pieceName(second.id)).toBe('Piece 2');
    expect(engine.snapshot?.undo).toBe('undo.sewEdges');
    engine.dispatch({ type: 'undo' });
    expect(seams.list).toEqual([]);
    expect(seams.selected, 'the selection keeps only seams in the project').toEqual([]);
    engine.dispatch({ type: 'redo' });
    expect(seams.selected).toHaveLength(1);
  });

  it('refuses the same edges twice, and shows why', async () => {
    const { seams, command } = await setup();
    seams.sew(command);
    expect(seams.sew(command)).toBe(false);
    expect(messages().at(-1)).toEqual(['danger', 'The two edges are already sewn together in seam S1.']);
  });

  it('flips a seam and deletes the selected seams', async () => {
    const { engine, seams, command } = await setup();
    seams.sew(command);
    const id = seams.list[0].id;
    const reversed = seams.list[0].reversed;
    expect(seams.flip(id)).toBe(true);
    expect(seams.list[0].reversed).toBe(!reversed);
    expect(engine.snapshot?.undo).toBe('undo.flipSeam');
    expect(seams.deleteSelected()).toBe(true);
    expect(seams.list).toEqual([]);
    expect(engine.snapshot?.undo).toBe('undo.deleteSeam');
    expect(seams.deleteSelected(), 'nothing is selected now').toBe(false);
  });

  it('folds a seam as one undo step (v2 ticket 25)', async () => {
    const { engine, seams, command } = await setup();
    seams.sew(command);
    const id = seams.list[0].id;
    expect(seams.setFold(id, -180)).toBe(true);
    expect(seams.list[0].fold).toBe(-180);
    expect(engine.snapshot?.undo).toBe('undo.setSeamFold');
    engine.dispatch({ type: 'undo' });
    expect(seams.list[0].fold).toBe(0);
  });

  it('Delete deletes the selected seams when no piece is selected; Esc clears the selection', async () => {
    const { seams, command } = await setup();
    seams.sew(command);
    expect(seams.keydown(key('Delete'), true), 'a selected piece takes the key').toBe(false);
    expect(seams.keydown(key('Escape'), false)).toBe(true);
    expect(seams.selected).toEqual([]);
    expect(seams.keydown(key('Delete'), false), 'no seam is selected').toBe(false);
    seams.select([seams.list[0].id]);
    expect(seams.keydown(key('Backspace'), false)).toBe(true);
    expect(seams.list).toEqual([]);
  });

  it('says "Toile removed 1 seam." when deleting a point removes a seam', async () => {
    const { engine, seams, first, command } = await setup();
    seams.sew(command);
    toasts.clear();
    engine.dispatch({ type: 'deletePoints', points: [first.points[2].id] });
    expect(seams.list).toEqual([]);
    // And the delete's own message, with Undo (ticket 62).
    expect(messages()).toEqual([
      ['info', 'Toile removed 1 seam.'],
      ['info', 'Toile deleted 1 point.'],
    ]);
    engine.dispatch({ type: 'undo' });
    expect(seams.list).toHaveLength(1);
    expect(messages(), 'no message for undo').toHaveLength(2);
  });

  it('sews an edge of the mirrored half of a folded piece, with undo and redo (ticket 36)', async () => {
    const { engine, seams, first, second } = await setup();
    // The first piece folded on its left edge (D → A): its mirrored half is from x = −100 to 0.
    engine.dispatch({ type: 'setFold', segment: first.points[3].id });
    const mirrored: Command = {
      type: 'addSeam',
      a: { piece: first.id, from: first.points[1].id, to: first.points[2].id, mirrored: true },
      b: { piece: second.id, from: second.points[3].id, to: second.points[0].id },
    };
    expect(seams.sew(mirrored)).toBe(true);
    expect(seams.list).toMatchObject([
      {
        tag: 'S1',
        a: { piece: first.id, from: first.points[1].id, to: first.points[2].id, mirrored: true, length: 100 },
        b: { piece: second.id, mirrored: false, length: 100 },
        mirrorSewn: false,
      },
    ]);
    expect(engine.snapshot?.undo).toBe('undo.sewEdges');
    engine.dispatch({ type: 'undo' });
    expect(seams.list).toEqual([]);
    engine.dispatch({ type: 'redo' });
    expect(seams.list[0].a.mirrored).toBe(true);
    // The same edge on the drawn half is another edge.
    const drawn: Command = {
      type: 'addSeam',
      a: { piece: first.id, from: first.points[1].id, to: first.points[2].id },
      b: { piece: second.id, from: second.points[1].id, to: second.points[2].id },
    };
    expect(seams.sew(drawn)).toBe(true);
    expect(seams.list.map((s) => s.a.mirrored)).toEqual([true, false]);
    // Without the fold there is no mirrored half: its seam goes, and the app says so.
    toasts.clear();
    engine.dispatch({ type: 'clearFold', piece: first.id });
    expect(seams.list.map((s) => s.tag)).toEqual(['S2']);
    expect(messages()).toEqual([['info', 'Toile removed 1 seam.']]);
  });

  it('a seam between two folded pieces sews its mirror too (ticket 36)', async () => {
    const { engine, seams, first, second } = await setup();
    engine.dispatch({ type: 'setFold', segment: first.points[3].id });
    engine.dispatch({ type: 'setFold', segment: second.points[3].id });
    const command: Command = {
      type: 'addSeam',
      a: { piece: first.id, from: first.points[1].id, to: first.points[2].id },
      b: { piece: second.id, from: second.points[1].id, to: second.points[2].id, mirrored: true },
    };
    expect(seams.sew(command)).toBe(true);
    expect(seams.list[0]).toMatchObject({ mirrorSewn: true, a: { mirrored: false }, b: { mirrored: true } });
    // The mirror is sewn already.
    expect(
      seams.sew({
        type: 'addSeam',
        a: { piece: first.id, from: first.points[1].id, to: first.points[2].id, mirrored: true },
        b: { piece: second.id, from: second.points[1].id, to: second.points[2].id },
      }),
    ).toBe(false);
    expect(messages().at(-1)).toEqual(['danger', 'The two edges are already sewn together in seam S1.']);
  });

  it('removedSeamsMessage counts the seams that a command removed', async () => {
    const { engine, seams, first, second, command } = await setup();
    seams.sew(command);
    const before = engine.snapshot;
    engine.dispatch({
      type: 'addSeam',
      a: { piece: first.id, from: first.points[3].id, to: first.points[0].id },
      b: { piece: second.id, from: second.points[1].id, to: second.points[2].id },
    });
    const two = engine.snapshot;
    expect(removedSeamsMessage(command, before, two)).toBeNull();
    engine.dispatch({ type: 'deletePieces', pieces: [first.id] });
    const after = engine.snapshot;
    expect(removedSeamsMessage({ type: 'deletePieces', pieces: [first.id] }, two, after)).toBe('Toile removed 2 seams.');
    expect(removedSeamsMessage({ type: 'undo' }, two, after)).toBeNull();
    expect(removedSeamsMessage({ type: 'deleteSeams', seams: [] }, two, after)).toBeNull();
  });

  it('says nothing about a join that makes two seams one again (v2 ticket 28)', async () => {
    const engine = new EngineStore();
    await engine.load(async () => openNodeEngine());
    engine.dispatch({ type: 'newProject', name: 'Untitled' });
    for (const x of [0, 100]) {
      const points = [[x, 0], [x + 100, 0], [x + 100, 100], [x, 100]].map(([px, py]) => ({ x: px, y: py }));
      engine.dispatch({ type: 'addPiece', points, name: 'Piece' });
    }
    const [first, second] = engine.snapshot!.project!.pieces;
    engine.dispatch({
      type: 'addSeam',
      a: { piece: first.id, from: first.points[1].id, to: first.points[2].id },
      b: { piece: second.id, from: second.points[3].id, to: second.points[0].id },
    });
    engine.dispatch({ type: 'cutPiece', piece: first.id, points: [{ x: 0, y: 40 }, { x: 100, y: 40 }] });
    expect(engine.snapshot!.project!.seams).toHaveLength(3);
    const before = engine.snapshot;
    const cut = engine.snapshot!.project!.seams[2];
    expect(engine.dispatch({ type: 'joinSeam', seam: cut.id })).toBe(true);
    expect(engine.snapshot!.project!.seams).toHaveLength(1);
    expect(removedSeamsMessage({ type: 'joinSeam', seam: cut.id }, before, engine.snapshot, engine.lostSeams())).toBeNull();
    expect(removedSeamsMessage({ type: 'joinSeam', seam: cut.id }, before, engine.snapshot, 1)).toBe('Toile removed 1 seam.');
  });

  it('says nothing about seams after a command of a design: another one is on screen, or its template made them again (v2 ticket 12)', async () => {
    const engine = new EngineStore();
    await engine.load(async () => openNodeEngine());
    engine.dispatch({ type: 'newProject', name: 'Untitled' });
    const messages: (string | null)[] = [];
    const send = (command: Command) => {
      const before = engine.snapshot;
      expect(engine.dispatch(command)).toBe(true);
      messages.push(removedSeamsMessage(command, before, engine.snapshot));
      return engine.snapshot!.project!;
    };
    const [tshirt, skirt] = ['t-shirt', 'a-line-skirt'].map((id) => designTemplates().find((t) => t.id === id)!);
    const chart = sizeCharts()[0];
    const [shirt] = send(addDesign(tshirt, chart, 'Cotton')).designs;
    // Without sleeves the T-shirt has fewer seams.
    const count = engine.snapshot!.project!.seams.length;
    expect(send({ type: 'setDesignDetail', design: shirt.id, attach: 'armhole', detail: null }).seams.length).toBeLessThan(count);
    send(addDesign(skirt, chart, 'Khaki'));
    send({ type: 'showDesign', design: shirt.id });
    send({ type: 'duplicateDesign', design: shirt.id });
    send({ type: 'deleteDesign', design: shirt.id });
    expect(messages).toEqual(messages.map(() => null));
  });
});

/** Side A is one edge after a sideA click; Undo steps back to no side A, Redo forward again (the steps are in Rust). */
class FakeSewCanvas implements SewCanvas {
  calls: string[] = [];
  state: SewSnapshot = NO_SEW;
  result: SewClick = { kind: 'sideA' };
  static readonly SIDE_A: SewSnapshot = { ...NO_SEW, side: 'b', length: 100, segments: 1, undo: 'edge' };
  sewClick(x: number, y: number, tolerance: number, extend: boolean): SewClick {
    this.calls.push(`click ${x} ${y} ${tolerance} ${extend}`);
    if (this.result.kind === 'sideA') this.state = FakeSewCanvas.SIDE_A;
    if (this.result.kind === 'sew') this.state = NO_SEW;
    return this.result;
  }
  sewUndo() {
    this.calls.push('undo');
    if (this.state.undo === null) return false;
    this.state = { ...NO_SEW, redo: 'edge' };
    return true;
  }
  sewRedo() {
    this.calls.push('redo');
    if (this.state.redo === null) return false;
    this.state = FakeSewCanvas.SIDE_A;
    return true;
  }
  sewHover(x: number, y: number) {
    this.calls.push(`hover ${x} ${y}`);
  }
  sewLeave() {
    this.calls.push('leave');
  }
  sewCancel() {
    this.calls.push('cancel');
    const had = this.state !== NO_SEW;
    this.state = NO_SEW;
    return had;
  }
  sewState() {
    return this.state;
  }
}

const pointer = (x: number, init: Partial<ToolPointer> = {}): ToolPointer => ({
  pointerId: 1,
  pointerType: 'mouse',
  x,
  y: 5,
  button: 0,
  shiftKey: false,
  ctrlKey: false,
  metaKey: false,
  ...init,
});

/** A Sew tool on a fake canvas, in Tools with the Sew tool active. */
function sewTools() {
  const tool = new SewTool({ canEdit: true, sew: () => true }, () => 8);
  const canvas = new FakeSewCanvas();
  tool.attach(canvas);
  const tools = new Tools({ canEdit: true, selected: [], select: () => {}, addPiece: () => true });
  tools.sew = tool;
  tools.setTool('sew');
  canvas.calls = [];
  return { tool, tools, canvas };
}

describe('SewTool', () => {
  it('picks side A, then sends the seam command of side B', () => {
    const sent: Command[] = [];
    const tool = new SewTool({ canEdit: true, sew: (c) => (sent.push(c), true) }, (type) => (type === 'touch' ? 20 : 8));
    const canvas = new FakeSewCanvas();
    tool.attach(canvas);
    tool.tap(pointer(10, { shiftKey: true }));
    expect(canvas.calls).toEqual(['click 10 5 8 true']);
    expect(tool.state).toMatchObject({ side: 'b', segments: 1 });
    expect(sewHint(tool.state)).toBe(
      'Side A: 1 edge, 100.0 mm. Click or tap an edge for side B, or the next edge to add it to side A. Select Cancel (Esc) to stop.',
    );
    const command: Command = { type: 'deleteSeams', seams: [] };
    canvas.result = { kind: 'sew', command };
    tool.tap(pointer(30, { pointerType: 'touch' }));
    expect(canvas.calls.at(-1)).toBe('click 30 5 20 false');
    expect(sent).toEqual([command]);
    expect(tool.state).toEqual(NO_SEW);
  });

  it('Esc cancels side A; without side A it leaves the key to others', () => {
    const { tool, tools, canvas } = sewTools();
    expect(tool.picking).toBe(false);
    expect(tools.keydown(key('Escape'))).toBe(false);
    tool.tap(pointer(10));
    expect(tool.picking).toBe(true);
    expect(tools.keydown(key('Escape'))).toBe(true);
    expect(canvas.calls).toContain('cancel');
    expect(tool.state).toEqual(NO_SEW);
  });

  it('does nothing without a project', () => {
    const tool = new SewTool({ canEdit: false, sew: () => true }, () => 8);
    const canvas = new FakeSewCanvas();
    tool.attach(canvas);
    tool.tap(pointer(10));
    tool.hover(pointer(10));
    expect(canvas.calls).toEqual([]);
  });

  it('Undo steps back side A, Redo picks it again (ticket 43); the Tools give the overlay and the steps', () => {
    const { tool, tools, canvas } = sewTools();
    const labels = () => [tools.activeDraft?.undoLabel, tools.activeDraft?.redoLabel];
    expect([overlayButtons(tools), ...labels()]).toEqual([null, null, null]);
    tool.tap(pointer(10));
    expect(overlayButtons(tools), 'Cancel only').toEqual(['cancel']);
    expect(labels()).toEqual(['draft.sewEdge', null]);
    expect(tools.activeDraft?.undo()).toBe(true);
    expect(canvas.calls.at(-1)).toBe('undo');
    expect(tool.state.side).toBe('a');
    expect(overlayButtons(tools), 'no side A: no overlay').toBeNull();
    expect(labels()).toEqual([null, 'draft.sewEdge']);
    expect(tools.activeDraft?.redo()).toBe(true);
    expect(tool.state.side).toBe('b');
    // Cancel (the overlay button and Esc) forgets side A.
    canvas.calls = [];
    expect(press(tools, 'cancel')).toBe(true);
    expect(canvas.calls).toContain('cancel');
    expect(overlayButtons(tools)).toBeNull();
  });

  it('tells the person what to click', () => {
    expect(sewHint(NO_SEW)).toBe('Click or tap an edge or line for side A, or click two of its points.');
    expect(sewHint({ ...NO_SEW, point: true })).toBe('Click or tap the last point of side A. Select Cancel (Esc) to stop.');
    expect(sewHint({ side: 'b', point: true, length: 100, segments: 1, tag: 'S1', undo: null, redo: null })).toBe(
      'Click or tap the last point of side B. Select Cancel (Esc) to stop.',
    );
  });
});
