// Runs mesh jobs in the mesh worker (mesh-worker.ts). It starts the worker on the first job and
// starts a new one if the worker stopped (a Rust panic in the mesher).
import type { MeshJob } from '../generated/toile_web.js';
import type { MeshResponse } from './protocol.js';
import type { MeshResult, MeshRunner } from './meshes.svelte.js';

export class WorkerMeshRunner implements MeshRunner {
  onresult: (result: MeshResult) => void = () => {};
  onstop: (error: string) => void = () => {};
  #module: () => Promise<WebAssembly.Module>;
  #worker: Worker | null = null;
  /** The jobs that wait until the worker has the module. */
  #waiting: MeshJob[] | null = null;

  /** `module` gives the compiled engine module (wasm-engine.ts). */
  constructor(module: () => Promise<WebAssembly.Module>) {
    this.#module = module;
  }

  run(job: MeshJob): void {
    const worker = (this.#worker ??= this.#start());
    if (this.#waiting) this.#waiting.push(job);
    else post(worker, job);
  }

  stop(): void {
    this.#worker?.terminate();
    this.#worker = null;
    this.#waiting = null;
  }

  #start(): Worker {
    const worker = new Worker(new URL('../engine-worker.ts', import.meta.url), { type: 'module', name: 'mesh-worker' });
    worker.onmessage = (event: MessageEvent<MeshResponse>) => {
      if (worker !== this.#worker) return;
      const answer = event.data;
      if (answer.type === 'mesh') {
        this.onresult({ id: answer.id, bytes: answer.bytes });
      } else if (answer.type === 'error') {
        this.onresult({ id: answer.id, error: answer.error, crashed: answer.crashed });
        // The other jobs in this worker are lost: the next job starts a new worker.
        if (answer.crashed) this.stop();
      } else {
        this.stop();
        this.onstop(answer.error);
      }
    };
    worker.onerror = (event) => {
      event.preventDefault();
      if (worker !== this.#worker) return;
      this.stop();
      this.onstop(event.message || 'The mesh worker did not start.');
    };
    // The jobs wait here until the worker has the module (init is its first message).
    this.#waiting = [];
    this.#module().then(
      (module) => {
        if (worker !== this.#worker) return;
        worker.postMessage({ type: 'init', module });
        for (const job of this.#waiting ?? []) post(worker, job);
        this.#waiting = null;
      },
      (error: unknown) => {
        if (worker !== this.#worker) return;
        this.stop();
        this.onstop(String(error));
      },
    );
    return worker;
  }
}

function post(worker: Worker, job: MeshJob) {
  worker.postMessage({ type: 'mesh', id: job.id, input: job.input }, [job.input.buffer]);
}
