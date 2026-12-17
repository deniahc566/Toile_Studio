// The cloth worker without WebGPU (ticket 41): ViewportView starts one for a 3D canvas that
// simulates on the CPU (ViewportCanvas.wantsClothWorker) at the first Simulate, and gives it to the
// canvas (setClothWorker). Start-up and drawing start no worker.
import { wasmModule } from '../wasm-engine.js';
import type { ClothWorkerInit } from './cloth-worker.js';

/** A new cloth worker that has `module` (the compiled engine module): messages sent now wait for it. */
export async function startClothWorker(module: () => Promise<WebAssembly.Module>): Promise<Worker> {
  const compiled = await module();
  const worker = new Worker(new URL('./cloth-worker.ts', import.meta.url), { type: 'module' });
  worker.postMessage({ type: 'init', module: compiled } satisfies ClothWorkerInit);
  return worker;
}

/** A cloth worker with the page's engine module. */
export function startAppClothWorker(): Promise<Worker> {
  return startClothWorker(wasmModule);
}
