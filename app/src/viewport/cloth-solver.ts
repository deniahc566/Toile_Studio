// The cloth worker without WebGPU (ticket 41): ViewportView starts one for a 3D canvas that
// simulates on the CPU (ViewportCanvas.wantsClothWorker) at the first Simulate, and gives it to the
// canvas (setClothWorker). Start-up and drawing start no worker.
import { wasmModule } from '../wasm-engine.js';
import type { ClothWorkerInit } from './cloth-worker.js';

/** A new cloth worker that has the page's engine module (compiled once): messages sent now wait for it. */
export async function startAppClothWorker(): Promise<Worker> {
  const compiled = await wasmModule();
  const worker = new Worker(new URL('../engine-worker.ts', import.meta.url), { type: 'module', name: 'cloth-worker' });
  worker.postMessage({ type: 'init', module: compiled } satisfies ClothWorkerInit);
  return worker;
}
