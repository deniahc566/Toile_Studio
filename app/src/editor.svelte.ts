// Editing the project from the UI: the selection, and the commands on it (undo, redo, rename,
// delete, and the point and curve edits of ticket 05). The selection is UI state: it is not a
// command and not in the undo history. The 2D canvas draws it (PatternView.setSelection,
// setEditSelection) and the pieces list and the inspector show it.
//
// The selection has pieces, points and segments (a segment by its start point), or notches, or
// darts and pleats (ticket 47). The pieces of the selected points, segments, notches, darts and
// pleats are always selected too. Internal lines (ticket 08) have points and segments like
// outlines.
//
// Undo and Redo act on the draft first (ticket 43): while the outline, the internal line or the
// Sew tool's side A has points, Undo removes the last one (the draft source of the constructor:
// the 2D tools' active draft) and Redo puts it back while nothing else changed; else they undo
// and redo commands.
import type { ElasticTarget } from './allowance/elastic.js';
import { engineText, t, type MessageKey } from './i18n/i18n.svelte.js';
import { lowerFirst } from './format.js';
import { presetName } from './fabric/fabric.js';
import { isShortcutBlocked, toast } from '@toile/ui';
import type { EngineStore } from './engine.svelte.js';
import type {
  Command,
  DartId,
  DartSnapshot,
  FabricSnapshot,
  HandleEnd,
  InternalLineId,
  NotchId,
  NotchSnapshot,
  PieceId,
  PieceSnapshot,
  PleatId,
  PleatSnapshot,
  PointId,
  Weight,
  PointSnapshot,
  Run,
  SeamId,
  SegmentKind,
  SegmentSnapshot,
} from './generated/toile_web.js';
import { addMyFabric } from './fabric/my-fabrics.js';
import type { MyFabric } from './storage/types.js';
import type { DartHost } from './pattern/dart-tools.svelte.js';
import type { MarkHost } from './pattern/mark-tools.svelte.js';
import type { EditHost } from './pattern/select-tool.js';
import { isApple, isModShiftShortcut, isModShortcut } from './shortcuts.js';

/** A point of the project, with its piece (and its internal line, if it is a point of one). */
export interface PointInfo extends PointSnapshot {
  piece: PieceId;
  line?: InternalLineId;
}

/** A segment of the project, with its piece (and its internal line, if it is a segment of one). */
export interface SegmentInfo extends SegmentSnapshot {
  piece: PieceId;
  line?: InternalLineId;
}

/** A notch of the project, with its piece. */
export interface NotchInfo extends NotchSnapshot {
  piece: PieceId;
}

/** The step of the arrow keys, mm (Shift: 10 times). */
export const NUDGE_STEP = 1;

/** A draft that Undo and Redo act on before the commands (ticket 43): the 2D tools' active draft. */
export interface DraftHistory {
  /** What Undo takes from the draft, a key of the catalogs ("draft.point"); null: Undo undoes a command. */
  readonly undoLabel: MessageKey | null;
  /** What Redo puts back in the draft; null: Redo redoes a command. */
  readonly redoLabel: MessageKey | null;
  undo(): boolean;
  redo(): boolean;
}

export class Editor implements EditHost, MarkHost, DartHost {
  #store: () => EngineStore;
  /** Can keep IDs that are not in the project now (after an undo): `selected` leaves them out, and a redo selects them again. */
  #selection: PieceId[] = $state([]);
  /** The selected points and segments; the same rule as #selection. */
  #points: PointId[] = $state([]);
  #segments: PointId[] = $state([]);
  /** The selected notches (never with points or segments). */
  #notches: NotchId[] = $state([]);
  /** The selected darts and pleats (ticket 47; never with points, segments or notches). */
  #darts: DartId[] = $state([]);
  #pleats: PleatId[] = $state([]);

  #draft: () => DraftHistory | null;

  /**
   * `engine` gives the engine store (a function, so a component can pass its prop). `draft` gives
   * the draft that Undo and Redo act on first (ticket 43), or null.
   */
  constructor(engine: () => EngineStore, draft: () => DraftHistory | null = () => null) {
    this.#store = engine;
    this.#draft = draft;
  }

  get #engine(): EngineStore {
    return this.#store();
  }

  /** The pieces of the open project, in drawing order. */
  get pieces(): PieceSnapshot[] {
    return this.#engine.snapshot?.project?.pieces ?? [];
  }

  /** The fabrics of the open project (ticket 18). */
  get fabrics(): FabricSnapshot[] {
    return this.#engine.snapshot?.project?.fabrics ?? [];
  }

  /** Puts a fabric of the project (an ID) or the default fabric (null) on pieces: one undo step. */
  setFabric(pieces: PieceId[], fabric: number | null): boolean {
    return pieces.length > 0 && this.#engine.dispatch({ type: 'setPieceFabric', pieces, fabric });
  }

  /** Puts pieces on a layer (ticket 46; 0 to MAX_LAYER): one undo step. */
  setLayer(pieces: PieceId[], layer: number): boolean {
    return pieces.length > 0 && this.#engine.dispatch({ type: 'setPieceLayer', pieces, layer });
  }

  /** Adds a copy of a library fabric to the project and puts it on pieces: one undo step. */
  addFabric(preset: string, pieces: PieceId[]): boolean {
    return this.#engine.dispatch({ type: 'addFabric', preset, name: presetName(preset), pieces });
  }

  /** Adds a copy of a fabric of My fabrics to the project and puts it on pieces: one undo step (ticket 35). */
  addMyFabric(fabric: MyFabric, pieces: PieceId[]): boolean {
    return addMyFabric(this.#engine, fabric, pieces) !== null;
  }

  /** True if the engine is ready and a project is open. */
  get canEdit(): boolean {
    return this.#engine.status === 'ready' && this.#engine.snapshot?.project != null;
  }

  /** The selected pieces that are in the project, in list order. */
  readonly selectedPieces: PieceSnapshot[] = $derived.by(() => {
    const ids = new Set(this.#selection);
    return this.pieces.filter((piece) => ids.has(piece.id));
  });

  readonly selected: PieceId[] = $derived(this.selectedPieces.map((piece) => piece.id));

  /** Each point and segment of the project, by ID. */
  readonly #index = $derived.by(() => {
    const points = new Map<PointId, PointInfo>();
    const segments = new Map<PointId, SegmentInfo>();
    const notches = new Map<NotchId, NotchInfo>();
    const darts = new Map<DartId, DartSnapshot>();
    const pleats = new Map<PleatId, PleatSnapshot>();
    for (const piece of this.pieces) {
      for (const dart of piece.darts) darts.set(dart.id, dart);
      for (const pleat of piece.pleats) pleats.set(pleat.id, pleat);
      for (const point of piece.points) points.set(point.id, { ...point, piece: piece.id });
      for (const segment of piece.segments) segments.set(segment.start, { ...segment, piece: piece.id });
      for (const line of piece.internalLines ?? []) {
        for (const point of line.points) points.set(point.id, { ...point, piece: piece.id, line: line.id });
        for (const segment of line.segments) segments.set(segment.start, { ...segment, piece: piece.id, line: line.id });
      }
      for (const notch of piece.notches ?? []) notches.set(notch.id, { ...notch, piece: piece.id });
    }
    return { points, segments, notches, darts, pleats };
  });

  /** A point of the project by ID. */
  point(id: PointId): PointInfo | undefined {
    return this.#index.points.get(id);
  }

  /** A segment of the project by its start point. */
  segment(start: PointId): SegmentInfo | undefined {
    return this.#index.segments.get(start);
  }

  /** The selected points that are in the project, in a selected piece. */
  readonly selectedPointInfo: PointInfo[] = $derived(this.#present(this.#points, this.#index.points));
  readonly selectedPoints: PointId[] = $derived(this.selectedPointInfo.map((point) => point.id));
  /** The selected segments that are in the project, in a selected piece. */
  readonly selectedSegmentInfo: SegmentInfo[] = $derived(this.#present(this.#segments, this.#index.segments));
  readonly selectedSegments: PointId[] = $derived(this.selectedSegmentInfo.map((segment) => segment.start));

  /** The points that a drag or the arrow keys move: the selected points and the two points of each selected segment. */
  readonly movingPoints: PointId[] = $derived([
    ...new Set([...this.selectedPoints, ...this.selectedSegmentInfo.flatMap((s) => [s.start, s.end])]),
  ]);

  /** The selected notches that are in the project, in a selected piece. */
  readonly selectedNotchInfo: NotchInfo[] = $derived(this.#present(this.#notches, this.#index.notches));
  readonly selectedNotches: NotchId[] = $derived(this.selectedNotchInfo.map((notch) => notch.id));
  /** The selected darts and pleats that are in the project, in a selected piece (ticket 47). */
  readonly selectedDartInfo: DartSnapshot[] = $derived(this.#present(this.#darts, this.#index.darts));
  readonly selectedDarts: DartId[] = $derived(this.selectedDartInfo.map((dart) => dart.id));
  readonly selectedPleatInfo: PleatSnapshot[] = $derived(this.#present(this.#pleats, this.#index.pleats));
  readonly selectedPleats: PleatId[] = $derived(this.selectedPleatInfo.map((pleat) => pleat.id));
  /** The selected darts, then the selected pleats, as runs (the Select tool). */
  readonly selectedRuns: Run[] = $derived([
    ...this.selectedDarts.map((id): Run => ({ type: 'dart', id })),
    ...this.selectedPleats.map((id): Run => ({ type: 'pleat', id })),
  ]);
  /** The internal lines that have a selected segment. */
  readonly selectedLines: InternalLineId[] = $derived([
    ...new Set(this.selectedSegmentInfo.flatMap((s) => (s.line === undefined ? [] : [s.line]))),
  ]);

  #present<T extends { piece: PieceId }>(ids: number[], index: Map<number, T>): T[] {
    const pieces = new Set(this.selected);
    return ids.map((id) => index.get(id)).filter((item): item is T => item !== undefined && pieces.has(item.piece));
  }

  /** What Undo reverts: a key of the catalogs ("undo.addPiece"), or null. */
  get undoLabel(): string | null {
    return this.#engine.snapshot?.undo ?? null;
  }

  /** What Redo does again (a key of the catalogs), or null. */
  get redoLabel(): string | null {
    return this.#engine.snapshot?.redo ?? null;
  }

  get canUndo(): boolean {
    return this.#engine.status === 'ready' && (this.#draft()?.undoLabel != null || this.undoLabel !== null);
  }

  get canRedo(): boolean {
    return this.#engine.status === 'ready' && (this.#draft()?.redoLabel != null || this.redoLabel !== null);
  }

  /** The text of Undo in the Edit menu: "Undo point" while a draft has points, "Undo add piece", or "Undo". */
  get undoText(): string {
    return this.#historyText('undo', this.#draft()?.undoLabel ?? null, this.undoLabel);
  }

  /** The text of Redo in the Edit menu: "Redo point", "Redo add piece", or "Redo". */
  get redoText(): string {
    return this.#historyText('redo', this.#draft()?.redoLabel ?? null, this.redoLabel);
  }

  #historyText(verb: 'undo' | 'redo', draftKey: MessageKey | null, commandLabel: string | null): string {
    const action = draftKey ? t(draftKey) : commandLabel ? engineText({ key: commandLabel }) : null;
    if (action === null) return t(verb === 'undo' ? 'history.undo' : 'history.redo');
    return t(verb === 'undo' ? 'history.undoAction' : 'history.redoAction', { action: lowerFirst(action) });
  }

  /** Selects pieces. Selected points and segments of other pieces are no longer selected. */
  select(pieces: PieceId[]): void {
    const keep = new Set(pieces);
    const index = this.#index;
    const kept = <T extends { piece: PieceId }>(ids: number[], items: Map<number, T>) =>
      ids.filter((id) => keep.has(items.get(id)?.piece ?? -1));
    this.#setSelection({
      pieces: [...keep],
      points: kept(this.#points, index.points),
      segments: kept(this.#segments, index.segments),
      notches: kept(this.#notches, index.notches),
      darts: kept(this.#darts, index.darts),
      pleats: kept(this.#pleats, index.pleats),
    });
  }

  /** Selects points, segments and pieces. The pieces of the points and segments are selected too. */
  selectEdit(points: PointId[], segments: PointId[], pieces: PieceId[] = []): void {
    const index = this.#index;
    this.#setSelection({
      pieces: this.#owners(pieces, [points, index.points], [segments, index.segments]),
      points: [...new Set(points)],
      segments: [...new Set(segments)],
    });
  }

  /** Selects notches and pieces (no points or segments). The pieces of the notches are selected too. */
  selectNotches(notches: NotchId[], pieces: PieceId[] = []): void {
    this.#setSelection({
      pieces: this.#owners(pieces, [notches, this.#index.notches]),
      notches: [...new Set(notches)],
    });
  }

  /** Selects darts, pleats and pieces (ticket 47; no points, segments or notches). Their pieces are selected too. */
  selectDarts(darts: DartId[], pleats: PleatId[], pieces: PieceId[] = []): void {
    const index = this.#index;
    this.#setSelection({
      pieces: this.#owners(pieces, [darts, index.darts], [pleats, index.pleats]),
      darts: [...new Set(darts)],
      pleats: [...new Set(pleats)],
    });
  }

  /** Selects darts and pleats given as runs (the Select tool): see selectDarts. */
  selectRuns(runs: Run[], pieces: PieceId[] = []): void {
    const ids = (type: Run['type']) => runs.flatMap((run) => (run.type === type ? [run.id] : []));
    this.selectDarts(ids('dart'), ids('pleat'), pieces);
  }

  clearSelection(): void {
    this.#setSelection({});
  }

  /** Sets the whole selection: the pieces and what is selected in them (nothing of a kind not given). */
  #setSelection(selection: {
    pieces?: PieceId[];
    points?: PointId[];
    segments?: PointId[];
    notches?: NotchId[];
    darts?: DartId[];
    pleats?: PleatId[];
  }): void {
    this.#selection = selection.pieces ?? [];
    this.#points = selection.points ?? [];
    this.#segments = selection.segments ?? [];
    this.#notches = selection.notches ?? [];
    this.#darts = selection.darts ?? [];
    this.#pleats = selection.pleats ?? [];
  }

  /** `pieces` and the pieces of the items (each a list of IDs with its index), once each. */
  #owners(pieces: PieceId[], ...lists: [number[], Map<number, { piece: PieceId }>][]): PieceId[] {
    const owners = new Set(pieces);
    for (const [ids, items] of lists) for (const id of ids) owners.add(items.get(id)?.piece ?? -1);
    owners.delete(-1);
    return [...owners];
  }

  /** Removes the draft's last point (ticket 43), else undoes the last command. */
  undo(): boolean {
    if (this.#engine.status !== 'ready') return false;
    const draft = this.#draft();
    if (draft?.undoLabel && draft.undo()) return true;
    return this.undoLabel !== null && this.#engine.dispatch({ type: 'undo' });
  }

  /** Puts back the draft's point that Undo removed while nothing else changed, else redoes the last undone command. */
  redo(): boolean {
    if (this.#engine.status !== 'ready') return false;
    const draft = this.#draft();
    if (draft?.redoLabel && draft.redo()) return true;
    return this.redoLabel !== null && this.#engine.dispatch({ type: 'redo' });
  }

  /**
   * Sends `command` and does `after` when the engine has applied it: now, or after the yes to
   * "leave the template?" (v2 ticket 15; then `later` too). False if it is not applied now.
   */
  #send(command: Command, after: () => void, later?: () => void): boolean {
    const done = () => {
      after();
      later?.();
    };
    if (!this.#engine.dispatch(command, done)) return false;
    after();
    return true;
  }

  /** Sends an addPiece command and selects the new piece. False if the engine refused it. */
  addPiece(command: Command, later?: () => void): boolean {
    const before = new Set(this.pieces.map((piece) => piece.id));
    const select = () => this.select(this.pieces.filter((piece) => !before.has(piece.id)).map((piece) => piece.id));
    return this.#send(command, select, later);
  }

  /** False if the engine refused the name (it shows why). */
  rename(piece: PieceId, name: string): boolean {
    return this.#engine.dispatch({ type: 'renamePiece', piece, name });
  }

  /** Deletes the selected pieces (one undo step; the engine store says so, with Undo). */
  deleteSelected(): boolean {
    const pieces = this.selected;
    return pieces.length > 0 && this.#engine.dispatch({ type: 'deletePieces', pieces });
  }

  // ---- Cut, join, duplicate, rotate and mirror (v2 ticket 28: reshape/) ----

  /** Sends `command` and selects the pieces that it makes, with `also`. */
  #reshape(command: Command, also: PieceId[] = [], later?: () => void): boolean {
    const before = new Set(this.pieces.map((piece) => piece.id));
    const made = () => this.pieces.filter((piece) => !before.has(piece.id)).map((piece) => piece.id);
    return this.#send(command, () => this.selectEdit([], [], [...also, ...made()]), later);
  }

  /** A pattern change (v2 ticket 29): the pieces it makes are selected with `piece`. */
  changePattern(command: Command, piece: PieceId, later?: () => void): boolean {
    return this.#reshape(command, [piece], later);
  }

  /** Traces a new piece (v2 ticket 30) and selects it. False if the engine refused it. */
  tracePiece(command: Command, later?: () => void): boolean {
    return this.#reshape(command, [], later);
  }

  /** True if a seam starts or ends at this outline point. */
  seamEndsAt(point: PointId): boolean {
    const seams = this.#engine.snapshot?.project?.seams ?? [];
    return seams.some((s) => [s.a.from, s.a.to, s.b.from, s.b.to].includes(point));
  }

  /** Rounds the corner at an outline point (v2 ticket 30). False if the engine refused it. */
  roundCorner(point: PointId, radius: number, sewn: boolean): boolean {
    return this.#send({ type: 'roundCorner', point, radius, sewn }, () => {});
  }

  /** Cuts a piece along one of its internal lines. */
  cutAlongLine(line: InternalLineId): boolean {
    const piece = this.pieces.find((p) => p.internalLines?.some((l) => l.id === line));
    return piece !== undefined && this.#reshape({ type: 'cutAlongLine', line }, [piece.id]);
  }

  /** Joins the two pieces of a seam, and says what the one piece keeps if the two differed. */
  joinSeam(seam: SeamId): boolean {
    const found = this.#engine.snapshot?.project?.seams.find((s) => s.id === seam);
    if (!found) return false;
    const two = this.pieces.filter((piece) => piece.id === found.a.piece || piece.id === found.b.piece);
    const look = (p: PieceSnapshot) => JSON.stringify([p.fabric, p.print, p.grainline.angle, p.layer]);
    const differ = two.length === 2 && look(two[0]) !== look(two[1]);
    const after = () => {
      const kept = this.pieces.find((piece) => two.some((p) => p.id === piece.id));
      if (!kept) return;
      this.select([kept.id]);
      if (differ) toast(t('reshape.joinKept', { name: kept.name }), { tone: 'warning' });
    };
    return this.#send({ type: 'joinSeam', seam }, after);
  }

  duplicate(pieces: PieceId[] = this.selected): boolean {
    return pieces.length > 0 && this.#reshape({ type: 'duplicatePieces', pieces });
  }

  mirror(axis: 'horizontal' | 'vertical', pieces: PieceId[] = this.selected): boolean {
    return pieces.length > 0 && this.#engine.dispatch({ type: 'mirrorPieces', pieces, axis });
  }

  /** Turns the pieces, degrees clockwise on the screen. */
  rotate(angle: number, pieces: PieceId[] = this.selected): boolean {
    return pieces.length > 0 && angle % 360 !== 0 && this.#engine.dispatch({ type: 'rotatePieces', pieces, angle });
  }

  // ---- Points and curves (ticket 05) ----

  /** Sends one command of a drag: the engine changes now, and a refused command shows no message. */
  liveEdit(command: Command): boolean {
    return this.#engine.tryDispatch(command);
  }

  /** Puts a point at (x, y) mm. */
  movePoint(point: PointId, x: number, y: number): boolean {
    return this.#engine.dispatch({ type: 'setPointPosition', point, position: { x, y } });
  }

  /** Moves the selected points (and the points of the selected segments) by (dx, dy) mm. */
  nudge(dx: number, dy: number): boolean {
    const points = this.movingPoints;
    return points.length > 0 && this.#engine.dispatch({ type: 'movePoints', points, delta: { x: dx, y: dy } });
  }

  /** Gives a segment a length in mm: its end point moves along the segment. */
  setSegmentLength(segment: PointId, length: number): boolean {
    return this.#engine.dispatch({ type: 'setSegmentLength', segment, length });
  }

  /** Makes a segment a line or a curve. */
  convertSegment(segment: PointId, kind: SegmentKind): boolean {
    return this.#engine.dispatch({ type: 'convertSegment', segment, kind });
  }

  /** Puts a curve handle at (x, y) mm. */
  moveHandle(segment: PointId, handle: HandleEnd, x: number, y: number): boolean {
    return this.#engine.dispatch({ type: 'moveHandle', segment, handle, position: { x, y } });
  }

  /** Adds a point on a segment at the parameter t (0 < t < 1) and selects it. */
  insertPoint(segment: PointId, t: number): boolean {
    const before = new Set(this.#index.points.keys());
    const select = () => this.selectEdit([...this.#index.points.keys()].filter((id) => !before.has(id)), []);
    return this.#send({ type: 'insertPoint', segment, t }, select);
  }

  /** Deletes the selected points (one undo step). Each piece keeps 3 or more points. */
  deletePoints(): boolean {
    const points = this.selectedPoints;
    if (points.length === 0 || !this.#engine.dispatch({ type: 'deletePoints', points })) return false;
    this.#points = [];
    return true;
  }

  // ---- Internal lines, notches and grainline (ticket 08) ----

  /** The Cut tool's cutPiece (v2 ticket 28): selects both parts. False if the engine refused it. */
  cut(command: Command, later?: () => void): boolean {
    return command.type === 'cutPiece' && this.#reshape(command, [command.piece], later);
  }

  /** Sends addInternalLine or addNotch (one undo step) and selects the piece. False if the engine refused it. */
  addMark(command: Command, later?: () => void): boolean {
    const select = () => {
      const piece =
        command.type === 'addInternalLine' ? command.piece : command.type === 'addNotch' ? this.segment(command.segment)?.piece : undefined;
      if (piece !== undefined) this.selectEdit([], [], [piece]);
    };
    return this.#send(command, select, later);
  }

  /** Says why a click of a tool did nothing (a key of the catalogs). */
  warn(key: MessageKey): void {
    toast(t(key), { tone: 'warning' });
  }

  /** Deletes internal lines (one undo step). */
  deleteLines(lines: InternalLineId[] = this.selectedLines): boolean {
    if (lines.length === 0 || !this.#engine.dispatch({ type: 'deleteInternalLines', lines })) return false;
    this.#segments = this.#segments.filter((id) => this.#index.segments.has(id));
    this.#points = this.#points.filter((id) => this.#index.points.has(id));
    return true;
  }

  /**
   * The fold angle of internal lines, degrees from -180 to 180: toward the right side of the cloth
   * if positive, toward its wrong side if negative (v2 ticket 23). One undo step.
   */
  setFoldAngle(angle: number, lines: InternalLineId[] = this.selectedLines): boolean {
    return lines.length > 0 && this.#engine.dispatch({ type: 'setFoldAngle', lines, angle });
  }

  /** Deletes the selected notches (one undo step). */
  deleteNotches(): boolean {
    const notches = this.selectedNotches;
    if (notches.length === 0 || !this.#engine.dispatch({ type: 'deleteNotches', notches })) return false;
    this.#notches = [];
    return true;
  }

  /** A notch by ID. */
  notch(id: NotchId): NotchInfo | undefined {
    return this.#index.notches.get(id);
  }

  /** Moves a notch along its segment to `distance` mm from the segment's start point. */
  moveNotchTo(id: NotchId, distance: number): boolean {
    const notch = this.notch(id);
    const length = notch ? this.segment(notch.segment)?.length : undefined;
    if (!notch || !length) return false;
    const fraction = Math.min(1, Math.max(0, distance / length));
    return this.#engine.dispatch({ type: 'moveNotch', notch: id, segment: notch.segment, fraction });
  }

  /** The grain angle in degrees: 0 along the pattern's y axis, 90 horizontal, 45 bias ("/"). */
  setGrainAngle(piece: PieceId, angle: number): boolean {
    return this.#engine.dispatch({ type: 'setGrainAngle', piece, angle });
  }

  /** Puts the grainline back at the center of the piece (its angle stays). */
  centerGrainline(piece: PieceId): boolean {
    const angle = this.pieces.find((p) => p.id === piece)?.grainline.angle ?? 0;
    return this.#engine.dispatch({ type: 'setGrainline', piece, angle, placement: null });
  }

  // ---- Darts and pleats (ticket 47) ----

  /** Sends addDart or addPleat (one undo step) and selects the new dart or pleat. False if the engine refused it. */
  addDart(command: Command): boolean {
    const darts = new Set(this.#index.darts.keys());
    const pleats = new Set(this.#index.pleats.keys());
    return this.#send(command, () =>
      this.selectDarts(
        [...this.#index.darts.keys()].filter((id) => !darts.has(id)),
        [...this.#index.pleats.keys()].filter((id) => !pleats.has(id)),
      ),
    );
  }

  dart(id: DartId): DartSnapshot | undefined {
    return this.#index.darts.get(id);
  }

  pleat(id: PleatId): PleatSnapshot | undefined {
    return this.#index.pleats.get(id);
  }

  /** New numbers for a dart (mm and degrees; what is not given stays). One undo step. */
  setDart(id: DartId, change: Partial<Pick<DartSnapshot, 'position' | 'width' | 'length' | 'angle'>>): boolean {
    const dart = this.dart(id);
    if (!dart) return false;
    const { position, width, length, angle } = { ...dart, ...change };
    return this.#engine.dispatch({ type: 'setDart', dart: id, position, width, length, angle });
  }

  /** New numbers for a pleat (what is not given stays). One undo step. */
  setPleat(id: PleatId, change: Partial<Pick<PleatSnapshot, 'position' | 'kind' | 'depth' | 'length' | 'reverse'>>): boolean {
    const pleat = this.pleat(id);
    if (!pleat) return false;
    const { position, kind, depth, length, reverse } = { ...pleat, ...change };
    return this.#engine.dispatch({ type: 'setPleat', pleat: id, position, kind, depth, length, reverse });
  }

  /** Closes the selected darts and deletes the selected pleats (one undo step). */
  deleteDarts(): boolean {
    const darts = this.selectedDarts;
    const pleats = this.selectedPleats;
    if (darts.length === 0 && pleats.length === 0) return false;
    if (!this.#engine.dispatch({ type: 'deleteDartsAndPleats', darts, pleats })) return false;
    this.#darts = [];
    this.#pleats = [];
    return true;
  }

  // ---- Fold line (ticket 09: fold/fold.ts) ----

  /** Makes a straight outline segment the fold line of its piece (on), or removes the piece's fold line (off). */
  setFold(segment: PointId, on: boolean): boolean {
    const piece = this.segment(segment)?.piece;
    if (piece === undefined) return false;
    return this.#engine.dispatch(on ? { type: 'setFold', segment } : { type: 'clearFold', piece });
  }

  /** Makes a folded piece a normal piece with the full outline (one undo step). */
  unfold(piece: PieceId): boolean {
    return this.#engine.dispatch({ type: 'unfold', piece });
  }

  // ---- Seam allowance (ticket 07: allowance/allowance.ts) ----

  /** Gives pieces a seam allowance, mm (0 to 100; 0: none). One undo step. */
  setAllowance(pieces: PieceId[], width: number): boolean {
    return pieces.length > 0 && this.#engine.dispatch({ type: 'setAllowance', pieces, width });
  }

  /** The interfacing of pieces (v2 ticket 27), or null: none. One undo step. */
  setInterfacing(pieces: PieceId[], weight: Weight | null): boolean {
    return pieces.length > 0 && this.#engine.dispatch({ type: 'setInterfacing', pieces, weight });
  }

  /** An interfaced strip along an outline segment, `width` mm wide, or (weight null) none. */
  setEdgeInterfacing(segment: PointId, width: number, weight: Weight | null): boolean {
    return this.#engine.dispatch({ type: 'setEdgeInterfacing', segment, width, weight });
  }

  /** Gives outline segments a seam allowance of their own, mm, or (null) their piece's again. One undo step. */
  setSegmentAllowance(segments: PointId[], width: number | null): boolean {
    return segments.length > 0 && this.#engine.dispatch({ type: 'setSegmentAllowance', segments, width });
  }

  /** Puts an elastic on an edge or a line (v2 ticket 37), cut to `ratio` of its length (1: none). One undo step. */
  setElastic(target: ElasticTarget, ratio: number): boolean {
    return this.#engine.dispatch({ type: 'setElastic', ...target, ratio });
  }

  /** What the Delete key deletes: the selected darts and pleats, notches or points, the internal lines of the selected segments, else the selected pieces. */
  get deleteLabel(): string {
    const darts = this.selectedDarts.length;
    const pleats = this.selectedPleats.length;
    if (darts > 0 && pleats > 0) return t('undo.deleteDartsAndPleats');
    if (darts > 0) return t(darts > 1 ? 'undo.deleteDarts' : 'undo.deleteDart');
    if (pleats > 0) return t(pleats > 1 ? 'undo.deletePleats' : 'undo.deletePleat');
    const notches = this.selectedNotches.length;
    if (notches > 0) return t(notches > 1 ? 'undo.deleteNotches' : 'undo.deleteNotch');
    const points = this.selectedPoints.length;
    if (points > 0) return t(points > 1 ? 'undo.deletePoints' : 'undo.deletePoint');
    const lines = this.selectedLines.length;
    if (lines > 0) return t(lines > 1 ? 'undo.deleteInternalLines' : 'undo.deleteInternalLine');
    return t(this.selected.length > 1 ? 'undo.deletePieces' : 'undo.deletePiece');
  }

  /** Deletes the selected darts and pleats, or notches, or points, else the internal lines of the selected segments, else the selected pieces (with selected outline segments only: nothing). */
  deleteSelection(): boolean {
    if (this.selectedDarts.length > 0 || this.selectedPleats.length > 0) return this.deleteDarts();
    if (this.selectedNotches.length > 0) return this.deleteNotches();
    if (this.selectedPoints.length > 0) return this.deletePoints();
    if (this.selectedLines.length > 0) return this.deleteLines();
    if (this.selectedSegments.length > 0) return false;
    return this.deleteSelected();
  }

  /** Mod+D duplicates the selected pieces; Shift+H and Shift+T mirror them, Shift+R turns them 90°. */
  #reshapeKey(event: KeyboardEvent): boolean {
    if (isModShortcut(event, 'd')) {
      this.duplicate();
      return true;
    }
    if (!event.shiftKey || event.ctrlKey || event.metaKey || event.altKey) return false;
    const key = event.key.toLowerCase();
    if (key === 'h') this.mirror('horizontal');
    else if (key === 't') this.mirror('vertical');
    else if (key === 'r') this.rotate(90);
    else return false;
    return true;
  }

  /**
   * The edit shortcuts: Mod+Z undo, Shift+Mod+Z (and Ctrl+Y off Apple devices) redo, Delete or
   * Backspace deletes the selected pieces, Esc clears the selection. Returns true if it used the
   * key (then prevent its default).
   */
  keydown(event: KeyboardEvent): boolean {
    if (event.defaultPrevented || event.repeat || isShortcutBlocked(event.target, event)) return false;
    if (isModShortcut(event, 'z')) {
      this.undo();
      return true;
    }
    if (isModShiftShortcut(event, 'z') || (!isApple && isModShortcut(event, 'y'))) {
      this.redo();
      return true;
    }
    const plain = !event.ctrlKey && !event.metaKey && !event.altKey;
    if (this.selected.length > 0 && this.#reshapeKey(event)) return true;
    if (plain && (event.key === 'Delete' || event.key === 'Backspace') && this.selected.length > 0) {
      this.deleteSelection();
      return true;
    }
    if (plain && event.key === 'Escape' && this.selected.length > 0) {
      this.clearSelection();
      return true;
    }
    // Arrow keys move the selected points, while the canvas (or nothing) has the focus.
    const arrow = ARROWS[event.key];
    const target = event.target;
    const onCanvas = target instanceof HTMLCanvasElement || target === document.body || target === null;
    if (plain && arrow && onCanvas && this.movingPoints.length > 0) {
      const step = event.shiftKey ? 10 * NUDGE_STEP : NUDGE_STEP;
      this.nudge(arrow[0] * step, arrow[1] * step);
      return true;
    }
    return false;
  }
}

const ARROWS: Record<string, [number, number]> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};
