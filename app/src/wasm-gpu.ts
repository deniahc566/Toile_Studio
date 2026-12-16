// Starts WebGPU in the wasm module (crates/web). Call it after openWasmEngine(): that loads the module.
import { Gpu } from './generated/toile_web.js';
import { GpuUnsupportedError } from './gpu.svelte.js';

export async function openWasmGpu(): Promise<Gpu> {
  if (typeof navigator === 'undefined' || !('gpu' in navigator) || !navigator.gpu) throw new GpuUnsupportedError();
  return Gpu.init();
}
