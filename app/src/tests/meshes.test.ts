import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { EngineStore } from '../engine.svelte.js';
import { meshPiece, type MeshJob } from '../generated/toile_web.js';
import { MESH_INTERVAL, MeshStore, type MeshResult, type MeshRunner } from '../mesh/meshes.svelte.js';
import { openNodeEngine } from './wasm-node.js';

/** Runs the jobs on this thread when the test says so (the app uses the mesh worker). */
class InlineRunner implements MeshRunner {
  onresult: (result: MeshResult) => void = () => {};
  onstop: (error: string) => void = () => {};
  jobs: MeshJob[] = [];
  started = 0;

  run(job: MeshJob): void {
    this.jobs.push(job);
  }

  stop(): void {}

  /** Meshes the waiting jobs; `crash` makes the first one crash like a Rust panic. */
  finish(crash = false): void {
    const jobs = this.jobs;
    this.jobs = [];
    for (const [index, job] of jobs.entries()) {
      if (crash && index === 0) {
        this.onresult({ id: job.id, error: 'mesh.failed', crashed: true });
        return;
      }
      try {
        this.onresult({ id: job.id, bytes: meshPiece(job.input) });
      } catch (error) {
        this.onresult({ id: job.id, error: (error as { key: string }).key });
      }
    }
  }
}

const rectangle = (x: number, width: number, height: number) => [
  { x, y: 0 },
  { x: x + width, y: 0 },
  { x: x + width, y: height },
  { x, y: height },
];

async function setup() {
  const engine = new EngineStore();
  await engine.load(async () => openNodeEngine());
  engine.dispatch({ type: 'newProject', name: 'Untitled' });
  const runner = new InlineRunner();
  const meshes = new MeshStore(
    () => engine,
    () => {
      runner.started += 1;
      return runner;
    },
  );
  /** As App does: a round request after each command. */
  const dispatch = (command: Parameters<EngineStore['dispatch']>[0]) => {
    const ok = engine.dispatch(command);
    meshes.update();
    return ok;
  };
  const round = () => vi.advanceTimersByTime(MESH_INTERVAL + 1);
  return { engine, meshes, runner, dispatch, round };
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
});
afterEach(() => vi.useRealTimers());

describe('MeshStore', () => {
  it('meshes while something else needs the meshes (the 3D view, ticket 14), without Show mesh', async () => {
    const { meshes, runner, dispatch, round } = await setup();
    dispatch({ type: 'addPiece', name: 'Piece', points: rectangle(0, 400, 300) });
    meshes.setNeeded('3d', true);
    expect(meshes.active).toBe(true);
    expect(meshes.show).toBe(false);
    round();
    expect(runner.jobs).toHaveLength(1);
    runner.finish();
    expect(meshes.counts().vertices).toBeGreaterThan(0);

    meshes.setNeeded('3d', false);
    expect(meshes.active).toBe(false);
    dispatch({ type: 'addPiece', name: 'Piece', points: rectangle(500, 100, 100) });
    round();
    expect(runner.jobs).toHaveLength(0);
  });

  it('meshes nothing while Show mesh is off', async () => {
    const { meshes, runner, dispatch, round } = await setup();
    dispatch({ type: 'addPiece', name: 'Piece', points: rectangle(0, 400, 300) });
    round();
    expect(runner.started).toBe(0);
    expect(meshes.status).toBeNull();
  });

  it('meshes while any reason needs the meshes (the 3D view and the simulation)', async () => {
    const { meshes, runner, dispatch, round } = await setup();
    dispatch({ type: 'addPiece', name: 'Piece', points: rectangle(0, 400, 300) });
    meshes.setNeeded('3d', true);
    meshes.setNeeded('simulation', true);
    meshes.setNeeded('3d', false);
    expect(meshes.active).toBe(true);
    round();
    expect(runner.jobs).toHaveLength(1);
    meshes.setNeeded('simulation', false);
    expect(meshes.active).toBe(false);
  });

  it('meshes each piece once and again when it changes', async () => {
    const { engine, meshes, runner, dispatch, round } = await setup();
    dispatch({ type: 'addPiece', name: 'Piece', points: rectangle(0, 400, 300) });
    dispatch({ type: 'addPiece', name: 'Piece', points: rectangle(500, 200, 200) });
    const changed = vi.fn();
    meshes.onchange = changed;
    meshes.setShow(true);
    round();
    expect(runner.jobs.map((job) => job.piece)).toEqual([1, 6]);
    expect(meshes.status?.meshing).toBe(true);
    runner.finish();
    expect(changed).toHaveBeenCalledTimes(2);
    expect(meshes.status?.meshing).toBe(false);
    const all = meshes.counts();
    expect(all.vertices).toBeGreaterThan(300);
    expect(all.triangles).toBeGreaterThan(all.vertices);
    expect(meshes.counts([6]).vertices).toBeLessThan(all.vertices);

    // Nothing changed: no new job.
    round();
    expect(runner.jobs).toEqual([]);

    // A smaller edge length: more vertices.
    const before = meshes.counts([1]).vertices;
    dispatch({ type: 'setMeshEdgeLength', pieces: [1], length: 10 });
    expect(engine.snapshot?.project?.pieces[0].meshEdgeLength).toBe(10);
    round();
    expect(runner.jobs.map((job) => job.piece)).toEqual([1]);
    runner.finish();
    expect(meshes.counts([1]).vertices).toBeGreaterThan(3 * before);
    expect(runner.started).toBe(1);
  });

  it('asks for a round at most every interval', async () => {
    const { meshes, runner, dispatch, round } = await setup();
    dispatch({ type: 'addPiece', name: 'Piece', points: rectangle(0, 400, 300) });
    meshes.setShow(true);
    round();
    runner.finish();
    // A drag: many moves, one job at a time for the piece.
    for (let step = 1; step <= 10; step++) {
      dispatch({ type: 'movePoints', points: [4], delta: { x: 1, y: 0 } });
      vi.advanceTimersByTime(10);
    }
    expect(runner.jobs.length).toBe(1);
    dispatch({ type: 'movePoints', points: [4], delta: { x: 1, y: 0 } });
    round();
    expect(runner.jobs.length).toBe(1);
    // The result is for an older geometry: the piece is meshed again for the last one.
    runner.finish();
    expect(meshes.status?.meshing).toBe(true);
    round();
    expect(runner.jobs.length).toBe(1);
    runner.finish();
    expect(meshes.status?.meshing).toBe(false);
  });

  it('shows why a piece cannot be meshed, and meshes it when it is fixed', async () => {
    const { meshes, runner, dispatch, round } = await setup();
    dispatch({ type: 'addPiece', name: 'Piece', points: rectangle(0, 200, 100) });
    meshes.setShow(true);
    round();
    runner.finish();
    // Points 4 and 5 change sides: the outline crosses itself.
    dispatch({ type: 'setPointPosition', point: 4, position: { x: -10, y: 100 } });
    dispatch({ type: 'setPointPosition', point: 5, position: { x: 210, y: 100 } });
    round();
    runner.finish();
    expect(meshes.piece(1)).toMatchObject({
      state: 'failed',
      vertices: 0,
      error: 'mesh.outlineCrosses',
    });
    expect(meshes.counts().failed).toBe(1);
    dispatch({ type: 'undo' });
    dispatch({ type: 'undo' });
    round();
    runner.finish();
    expect(meshes.piece(1)).toMatchObject({ state: 'ready', error: null });
  });

  it('sends the jobs again after the mesher crashed', async () => {
    const { meshes, runner, dispatch, round } = await setup();
    dispatch({ type: 'addPiece', name: 'Piece', points: rectangle(0, 400, 300) });
    dispatch({ type: 'addPiece', name: 'Piece', points: rectangle(500, 200, 200) });
    meshes.setShow(true);
    round();
    expect(runner.jobs.length).toBe(2);
    runner.finish(true);
    expect(meshes.piece(1)?.state).toBe('failed');
    expect(meshes.piece(6)?.state).toBe('meshing');
    round();
    expect(runner.jobs.map((job) => job.piece)).toEqual([6]);
    runner.finish();
    expect(meshes.piece(6)?.state).toBe('ready');
  });
});
