// The meshes of the pieces (ticket 11) as the UI sees them. The meshes themselves stay in Rust,
// next to the engine (crates/web/src/meshes.rs): this store only moves jobs and results between
// the engine and the mesh worker, and keeps the status for the status bar and the inspector.
//
// While Show mesh is on, each project change asks for a round: the engine gives jobs for the
// pieces whose mesh is out of date (at most MAX_JOBS out, one per piece), the runner meshes them
// off the main thread, and each result goes back to the engine. Rounds are at most every
// MESH_INTERVAL ms, so during a drag a piece is meshed again about 10 times a second (or as fast
// as the worker goes), and once more for the final geometry. The 3D view (placed pieces, ticket
// 14) and the simulation (ticket 13) also need meshes: they turn meshing on with `setNeeded`.
import type { EngineStore } from '../engine.svelte.js';
import type { MeshJob, MeshStatus, PieceId } from '../generated/toile_web.js';

/** The part of the wasm Engine that meshing uses (see crates/web/src/meshes.rs). */
export interface MeshEngine {
  meshJobs(limit: number): MeshJob[];
  acceptMesh(id: number, bytes: Uint8Array): boolean;
  failMesh(id: number, message: string): boolean;
  cancelMeshJobs(): void;
  meshStatus(): MeshStatus;
  /** Coarse meshes while a slider moves (v2 ticket 04). */
  setCoarseMeshes?(coarse: boolean): void;
}

/** The result of one job: the mesh bytes, or a message for the user. `crashed`: the mesher stopped. */
export type MeshResult = { id: number; bytes: Uint8Array } | { id: number; error: string; crashed?: boolean };

/** Runs mesh jobs somewhere else (the mesh worker) and calls `onresult` with each result. */
export interface MeshRunner {
  onresult: (result: MeshResult) => void;
  /** The runner cannot run jobs (the worker did not start). */
  onstop: (error: string) => void;
  run(job: MeshJob): void;
  stop(): void;
}

/** At most this many jobs are out: the worker has the next job while the page takes a result. */
export const MAX_JOBS = 2;
/** The least time between two rounds of jobs, ms. */
export const MESH_INTERVAL = 100;

/** Vertex and triangle counts of some pieces' meshes. */
export interface MeshCounts {
  vertices: number;
  triangles: number;
  /** Pieces whose mesh is out of date. */
  meshing: number;
  /** Pieces that cannot be meshed. */
  failed: number;
}

export class MeshStore {
  /** Show mesh (View menu, M): the 2D canvas draws the meshes. Meshing runs while it is on. */
  show = $state(false);
  /** The meshes of the open project; null until the first round. */
  status: MeshStatus | null = $state.raw(null);
  /** Why meshing stopped (the mesh worker did not start), or null. */
  stopped: string | null = $state(null);
  /** Coarse meshes (v2 ticket 04): while a slider of the design editor moves, the pieces mesh at twice their edge length. */
  coarse = $state(false);
  /** Called when a mesh or an error arrives: the canvas draws again. */
  onchange: () => void = () => {};

  #engine: () => EngineStore;
  #newRunner: (() => MeshRunner) | null;
  #runner: MeshRunner | null = null;
  #timer: ReturnType<typeof setTimeout> | null = null;
  #last = -Infinity;
  /** Why meshing runs without Show mesh (for example '3d': the 3D view shows placed pieces). */
  #needed = new Set<string>();

  /** `runner` makes the runner on the first job; without it, nothing is meshed (tests). */
  constructor(engine: () => EngineStore, runner: (() => MeshRunner) | null) {
    this.#engine = engine;
    this.#newRunner = runner;
  }

  get #core(): MeshEngine | null {
    const store = this.#engine();
    const core = store.status === 'ready' ? store.core : null;
    return core && 'meshJobs' in core ? (core as unknown as MeshEngine) : null;
  }

  setShow(show: boolean): void {
    this.show = show;
    this.update();
  }

  /** Meshing runs while Show mesh is on or something else needs the meshes (`reason` names it). */
  setNeeded(reason: string, needed: boolean): void {
    if (this.#needed.has(reason) === needed) return;
    if (needed) this.#needed.add(reason);
    else this.#needed.delete(reason);
    this.update();
  }

  /**
   * Coarse meshes on or off (v2 ticket 04): while a slider moves, the cloth follows with about a
   * quarter of the vertices; off, the pieces are meshed at their own edge length again and the
   * cloth goes on with the fine meshes.
   */
  setCoarse(coarse: boolean): void {
    if (this.coarse === coarse) return;
    this.coarse = coarse;
    this.#call((core) => core.setCoarseMeshes?.(coarse));
    this.update();
  }

  /** True while meshing runs. */
  get active(): boolean {
    return this.show || this.#needed.size > 0;
  }

  /** The counts of the pieces in `pieces` (all pieces if it is empty). */
  counts(pieces: PieceId[] = []): MeshCounts {
    const counts: MeshCounts = { vertices: 0, triangles: 0, meshing: 0, failed: 0 };
    const only = new Set(pieces);
    for (const piece of this.status?.pieces ?? []) {
      if (only.size > 0 && !only.has(piece.piece)) continue;
      counts.vertices += piece.vertices;
      counts.triangles += piece.triangles;
      if (piece.state === 'meshing') counts.meshing += 1;
      if (piece.state === 'failed') counts.failed += 1;
    }
    return counts;
  }

  /** The status of one piece's mesh, or null. */
  piece(id: PieceId) {
    return this.status?.pieces.find((piece) => piece.piece === id) ?? null;
  }

  /** The project changed (or Show mesh): a round soon, at most every MESH_INTERVAL ms. */
  update(): void {
    if (!this.active || this.#timer !== null) return;
    const wait = Math.max(0, this.#last + MESH_INTERVAL - performance.now());
    this.#timer = setTimeout(() => {
      this.#timer = null;
      this.#round();
    }, wait);
  }

  #round() {
    const core = this.#core;
    if (!this.active || !core) return;
    this.#last = performance.now();
    this.#call(() => {
      if (this.#newRunner && this.stopped === null) {
        const jobs = core.meshJobs(MAX_JOBS);
        if (jobs.length > 0) {
          const runner = (this.#runner ??= this.#start(this.#newRunner));
          for (const job of jobs) runner.run(job);
        }
      }
      this.status = core.meshStatus();
    });
  }

  #start(newRunner: () => MeshRunner): MeshRunner {
    const runner = newRunner();
    runner.onresult = (result) => this.#result(result);
    runner.onstop = (error) => {
      console.error('The mesh worker stopped:', error);
      this.stopped = 'Meshing is not available. Reload the page.';
      this.#runner = null;
      this.#call((core) => {
        core.cancelMeshJobs();
        this.status = core.meshStatus();
      });
    };
    return runner;
  }

  #result(result: MeshResult) {
    this.#call((core) => {
      if ('bytes' in result) {
        core.acceptMesh(result.id, result.bytes);
      } else {
        core.failMesh(result.id, result.error);
        // The other jobs in the stopped worker are lost: they go out again.
        if (result.crashed) core.cancelMeshJobs();
      }
      this.status = core.meshStatus();
    });
    this.onchange();
    this.update();
  }

  /** Calls the engine. A Rust panic stops the engine (its state is not safe after it). */
  #call(run: (core: MeshEngine) => void) {
    const core = this.#core;
    if (!core) return;
    try {
      run(core);
    } catch (error) {
      if (error instanceof WebAssembly.RuntimeError) this.#engine().crash(error);
      else console.error(error);
    }
  }
}
