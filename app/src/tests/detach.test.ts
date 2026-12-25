// v2 ticket 15: the question before the first change of a design's pieces or seams. One gate (in
// EngineStore) for every way to change them: these tests go through the same Editor and Seams calls
// as the tools, the panels and the keys, with the real engine.
import { afterEach, describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync, tick } from 'svelte';
import { toasts } from '@toile/ui';
import DetachDialog from '../design/DetachDialog.svelte';
import { addDesign, shownDesign } from '../design/design.js';
import { Editor } from '../editor.svelte.js';
import { EngineStore } from '../engine.svelte.js';
import { designTemplates, sizeCharts, type Command, type PieceSnapshot } from '../generated/toile_web.js';
import { setLocale } from '../i18n/i18n.svelte.js';
import { Seams } from '../seams.svelte.js';
import { LiveSlider } from '../studio/live-slider.js';
import { studioSubject } from '../studio/options.js';
import { openNodeEngine } from './wasm-node.js';

const tshirt = () => {
  const template = designTemplates().find((t) => t.id === 't-shirt')!;
  const chart = sizeCharts().find((c) => c.id === 'vn-women')!;
  return addDesign(template, chart, 'Cotton jersey');
};

async function emptyProject() {
  const engine = new EngineStore();
  await engine.load(async () => openNodeEngine());
  engine.dispatch({ type: 'newProject', name: 'T-shirt' });
  return engine;
}

async function setup() {
  const engine = await emptyProject();
  expect(engine.dispatch(tshirt())).toBe(true);
  const editor = new Editor(() => engine);
  const seams = new Seams(() => engine);
  return { engine, editor, seams };
}

const project = (engine: EngineStore) => engine.snapshot!.project!;
const live = (engine: EngineStore) => project(engine).designs.map((d) => d.live);
/** What "Cancel changes nothing" compares: the whole project and the history. */
const state = (engine: EngineStore) => JSON.stringify([project(engine), engine.snapshot!.undo, engine.snapshot!.redo]);
const front = (engine: EngineStore) => project(engine).pieces[1];
/** The longest straight edge of a piece that is not its fold line (room for a dart and a pleat). */
const edge = (piece: PieceSnapshot) =>
  piece.segments.filter((s) => s.kind === 'line' && s.start !== piece.fold).sort((a, b) => b.length - a.length)[0];

afterEach(() => {
  toasts.clear();
  setLocale('en', null);
});

/** One way to change the pieces or seams, as a tool, a panel or a key does it. */
type Way = (s: Awaited<ReturnType<typeof setup>>) => unknown;

const select = (s: Awaited<ReturnType<typeof setup>>) => s.editor.selectEdit([front(s.engine).points[1].id], []);

const WAYS: Record<string, Way> = {
  'an arrow key on a point': (s) => (select(s), s.editor.nudge(5, 0)),
  'the X field of a point': (s) => {
    const point = front(s.engine).points[1];
    return s.editor.movePoint(point.id, point.x + 5, point.y);
  },
  'the length of a segment': (s) => s.editor.setSegmentLength(edge(front(s.engine)).start, 123),
  'a line to a curve': (s) => s.editor.convertSegment(edge(front(s.engine)).start, 'cubic'),
  'add a point': (s) => s.editor.insertPoint(edge(front(s.engine)).start, 0.5),
  'delete a point': (s) => (select(s), s.editor.deleteSelection()),
  'delete a piece': (s) => (s.editor.select([front(s.engine).id]), s.editor.deleteSelected()),
  'a notch': (s) => s.editor.addMark({ type: 'addNotch', segment: edge(front(s.engine)).start, fraction: 0.5 }),
  'the fold line': (s) => s.editor.setFold(front(s.engine).fold!, false),
  unfold: (s) => s.editor.unfold(front(s.engine).id),
  'the seam allowance': (s) => s.editor.setAllowance([front(s.engine).id], 25),
  'the grainline': (s) => s.editor.setGrainAngle(front(s.engine).id, 45),
  'a dart': (s) => s.editor.addDart({ type: 'addDart', segment: edge(front(s.engine)).start, position: 60, width: 20, length: 60, angle: 0 }),
  'a pleat': (s) => s.editor.addDart({ type: 'addPleat', segment: edge(front(s.engine)).start, position: 60, kind: 'knife', depth: 20, length: 60 }),
  'flip a seam': (s) => s.seams.flip(project(s.engine).seams[0].id),
  'delete a seam': (s) => (s.seams.select([project(s.engine).seams[0].id]), s.seams.deleteSelected()),
  'draw a piece': (s) => s.editor.addPiece({ type: 'addPiece', name: 'Piece', points: [{ x: 0, y: 0 }, { x: 90, y: 0 }, { x: 0, y: 90 }] }),
};

describe('leave the template? (v2 ticket 15)', () => {
  it.each(Object.entries(WAYS))('%s: asks first; Cancel changes nothing; yes makes the change; Undo gives the template design back', async (_, way) => {
    const s = await setup();
    const { engine } = s;
    const before = state(engine);
    way(s);
    expect(engine.detach.question, 'a question').not.toBeNull();
    expect(state(engine)).toBe(before);
    engine.detach.cancel();
    expect(state(engine)).toBe(before);

    way(s);
    engine.detach.confirm();
    expect(live(engine)).toEqual([false]);
    const changed = JSON.stringify([project(engine).pieces, project(engine).seams]);
    expect(changed).not.toBe(JSON.stringify([JSON.parse(before)[0].pieces, JSON.parse(before)[0].seams]));
    // One undo step: the pieces, the seams and the template come back.
    engine.dispatch({ type: 'undo' });
    expect(JSON.stringify(project(engine))).toBe(JSON.stringify(JSON.parse(before)[0]));
    expect(live(engine)).toEqual([true]);
    // Redo does not ask again.
    engine.dispatch({ type: 'redo' });
    expect(engine.detach.question).toBeNull();
    expect(live(engine)).toEqual([false]);
  });

  it('a new seam asks too (a remake would drop it)', async () => {
    const s = await setup();
    const { engine, seams } = s;
    // Delete a seam (yes), then undo: the design follows its template again. Sew two free edges.
    const [back, frontPiece] = project(engine).pieces;
    const spans = (piece: PieceSnapshot) =>
      piece.segments.map((segment) => ({ piece: piece.id, from: segment.start, to: segment.end, mirrored: false }));
    let asked: Command | null = null;
    for (const a of spans(back)) {
      for (const b of spans(frontPiece)) {
        if (asked) break;
        const command: Command = { type: 'addSeam', a, b };
        const toastsBefore = toasts.items.length;
        const before = project(engine).seams.length;
        seams.sew(command);
        if (engine.detach.question) asked = command;
        else expect([project(engine).seams.length, toasts.items.length > toastsBefore]).toEqual([before, true]);
      }
    }
    expect(asked).not.toBeNull();
    engine.detach.confirm();
    expect(live(engine)).toEqual([false]);
    // The sender selects the new seam after the yes.
    expect(seams.selected).toEqual([project(engine).seams.at(-1)!.id]);
  });

  it('after the yes, the sender does what it does after a command (select the new point or piece)', async () => {
    const s = await setup();
    s.editor.select([front(s.engine).id]);
    const before = new Set(front(s.engine).points.map((p) => p.id));
    expect(s.editor.insertPoint(edge(front(s.engine)).start, 0.5)).toBe(false);
    s.engine.detach.confirm();
    expect(s.editor.selectedPoints).toEqual(front(s.engine).points.filter((p) => !before.has(p.id)).map((p) => p.id));
  });

  it('while the question is open nothing changes; a field that sends again keeps its last value', async () => {
    const s = await setup();
    const { engine, editor } = s;
    const id = front(engine).id;
    editor.setAllowance([id], 25);
    editor.setAllowance([id], 30);
    expect(editor.rename(id, 'Other')).toBe(false);
    engine.detach.confirm();
    expect(front(engine).allowance.width).toBe(30);
    expect(front(engine).name).toBe('Front');
  });

  it('a drag shows its change, goes back at the release and is made again after the yes', async () => {
    const { engine } = await setup();
    const point = () => front(engine).points[1];
    const before = state(engine);
    const x = point().x;
    const drag = () => {
      expect(engine.tryDispatch({ type: 'beginGesture' })).toBe(true);
      engine.tryDispatch({ type: 'movePoints', points: [point().id], delta: { x: 4, y: 0 } });
      engine.tryDispatch({ type: 'movePoints', points: [point().id], delta: { x: 3, y: 0 } });
      expect(point().x).toBeCloseTo(x + 7);
      expect(engine.tryDispatch({ type: 'commitGesture' })).toBe(false);
    };
    drag();
    expect(engine.detach.question).not.toBeNull();
    expect(state(engine)).toBe(before);
    engine.detach.cancel();
    expect(state(engine)).toBe(before);

    drag();
    engine.detach.confirm();
    expect(point().x).toBeCloseTo(x + 7);
    expect(live(engine)).toEqual([false]);
    expect(engine.snapshot!.undo).toBe('undo.movePoint');
    engine.dispatch({ type: 'undo' });
    expect(live(engine)).toEqual([true]);
    expect(point().x).toBeCloseTo(x);
  });

  it('a drag back to the start, or an Esc, asks nothing and the design stays on its template', async () => {
    const { engine } = await setup();
    const id = front(engine).points[1].id;
    const move = (x: number) => engine.tryDispatch({ type: 'movePoints', points: [id], delta: { x, y: 0 } });
    for (const end of ['commitGesture', 'cancelGesture'] as const) {
      engine.tryDispatch({ type: 'beginGesture' });
      move(16);
      if (end === 'commitGesture') move(-16);
      engine.tryDispatch({ type: end });
      expect(engine.detach.question).toBeNull();
      expect(live(engine)).toEqual([true]);
      expect(engine.snapshot!.undo).toBe('undo.addDesign');
    }
  });

  it('what a remake keeps does not ask: names, fabric, placement, layer, mesh, a whole piece, size, body, a detail', async () => {
    const { engine, editor } = await setup();
    const piece = front(engine);
    const id = piece.id;
    const [design] = project(engine).designs;
    expect(editor.rename(id, 'Front panel')).toBe(true);
    expect(editor.setLayer([id], 2)).toBe(true);
    expect(editor.addFabric('cotton-poplin', [id])).toBe(true);
    for (const command of [
      { type: 'setMeshEdgeLength', pieces: [id], length: 20 },
      { type: 'unplacePieces', pieces: [id] },
      { type: 'placePieces', pieces: [id] },
      { type: 'movePoints', points: piece.points.map((p) => p.id), delta: { x: 40, y: 0 } },
      { type: 'setDesignSize', design: design.id, size: { type: 'chart', chart: 'vn-women', size: 'L' } },
      { type: 'setMannequin', mannequin: { ...project(engine).mannequin, bust: 95 } },
      // A detail changes the recipe (v2 ticket 05): the pieces are made again, the design stays live.
      { type: 'setDesignDetail', design: design.id, attach: 'armhole', detail: 'sleeve-long', names: {} },
    ] as Command[]) {
      expect(engine.dispatch(command), command.type).toBe(true);
    }
    expect(engine.detach.question).toBeNull();
    expect(live(engine)).toEqual([true]);
  });

  it("a slider of the design editor asks nothing: its drag is one undo step and the design stays on its template (v2 ticket 04)", async () => {
    const { engine } = await setup();
    const slider = new LiveSlider({ dispatch: (c) => engine.dispatch(c), tryDispatch: (c) => engine.tryDispatch(c), setCoarse: () => {} });
    const before = JSON.stringify(project(engine).pieces);
    const design = shownDesign(project(engine).designs)!.id;
    const drags: ((value: number) => Command)[] = [
      (value) => ({ type: 'setDesignOption', design, option: 'length', value }),
      (value) => ({ type: 'setDetailOption', design, attach: 'armhole', option: 'sleeveLength', value: value - 40 }),
    ];
    for (const command of drags) {
      for (const value of [61, 62, 63]) slider.input(command(value));
      slider.commit(command(64));
      expect(engine.detach.question).toBeNull();
      expect(live(engine)).toEqual([true]);
      expect(JSON.stringify(project(engine).pieces)).not.toBe(before);
      engine.dispatch({ type: 'undo' });
      expect(JSON.stringify(project(engine).pieces)).toBe(before);
    }
  });

  it('after the yes the toolbar has no template options; Undo brings them back', async () => {
    const { engine, editor } = await setup();
    const ids = () =>
      studioSubject({ project: project(engine), selected: [], presets: [], defaultPreset: '', sizeCharts: sizeCharts(), dispatch: () => {} }).options.map((o) => o.id);
    expect(ids()).toContain('size');
    expect(ids()).toContain('option:fit');
    editor.setAllowance([front(engine).id], 25);
    engine.detach.confirm();
    // The size stays: it is now of the pattern's own size table (v2 ticket 33).
    expect(ids()).toEqual(['size', 'fabric']);
    expect(shownDesign(project(engine).designs)).toMatchObject({ name: 'T-shirt', live: false, options: [] });
    editor.undo();
    expect(ids()).toContain('size');
  });

  it('a project without a template design is never asked about: an older file opens as one detached design', async () => {
    const engine = await emptyProject();
    engine.dispatch({ type: 'addPiece', name: 'Piece', points: [{ x: 0, y: 0 }, { x: 100, y: 0 }, { x: 0, y: 100 }] });
    // The file as an MVP build (version 13) wrote it: pieces, no designs.
    const file = JSON.parse(new TextDecoder().decode(engine.save()!));
    file.version = 13;
    delete file.project.designs;
    engine.open(new TextEncoder().encode(JSON.stringify(file)));
    expect(project(engine).designs).toMatchObject([{ name: 'T-shirt', live: false, template: null }]);
    expect(project(engine).designs[0].pieces).toEqual([project(engine).pieces[0].id]);
    const editor = new Editor(() => engine);
    editor.selectEdit([project(engine).pieces[0].points[0].id], []);
    expect(editor.nudge(5, 0)).toBe(true);
    expect(engine.detach.question).toBeNull();
  });

  it('the dialog: Cancel changes nothing; "Leave template" makes the change; Vietnamese', async () => {
    const user = userEvent.setup();
    const { engine, editor } = await setup();
    render(DetachDialog, { props: { engine } });
    expect(screen.queryByRole('alertdialog')).toBeNull();
    const before = state(engine);
    editor.select([front(engine).id]);
    editor.deleteSelected();
    flushSync();
    const dialog = await screen.findByRole('alertdialog');
    expect(dialog.textContent).toContain('Leave the template?');
    expect(dialog.textContent).toContain('Undo puts the template back.');
    await user.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(engine.detach.question).toBeNull();
    expect(state(engine)).toBe(before);

    editor.deleteSelected();
    await tick();
    await user.click(await screen.findByRole('button', { name: 'Leave template' }));
    expect(project(engine).pieces).toHaveLength(5);
    expect(live(engine)).toEqual([false]);

    editor.undo();
    setLocale('vi', null);
    editor.select([front(engine).id]);
    editor.deleteSelected();
    await tick();
    expect((await screen.findByRole('alertdialog')).textContent).toContain('Tách khỏi mẫu thiết kế?');
    engine.detach.cancel();
  });
});
