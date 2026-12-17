// Opens the graphics device in the wasm module (crates/web): WebGPU first, else WebGL2 (ticket 40).
// Call it after openWasmEngine(): that loads the module.
import { Gpu } from './generated/toile_web.js';
import { GpuStartError, GpuUnsupportedError, type GraphicsApi } from './gpu.svelte.js';

/** What the choice of API reads from the browser and the wasm module (tests give their own). */
export interface GraphicsOpeners {
  /** The browser has `navigator.gpu`. */
  hasWebGpu: boolean;
  /** The browser has `WebGL2RenderingContext`. A canvas can still give no context. */
  hasWebGl2: boolean;
  /** Opens WebGPU: `Gpu.init()`. Rejects if WebGPU gives no adapter or no device. */
  webGpu: () => Promise<Gpu>;
  /** Opens WebGL2: `Gpu.initWebGl2()`. Throws an error named "NoWebGl2" if a canvas gives no context. */
  webGl2: () => Gpu;
}

/**
 * The device of the first API that starts: WebGPU, then WebGL2. Throws `GpuUnsupportedError` if
 * the browser has neither, and `GpuStartError` if it has one or both and none of them starts.
 */
export async function openGraphics(openers: GraphicsOpeners): Promise<Gpu> {
  const failed: GraphicsApi[] = [];
  const causes: unknown[] = [];
  if (openers.hasWebGpu) {
    try {
      return await openers.webGpu();
    } catch (error) {
      // Chrome without a WebGPU adapter (a blocked GPU, headless), or a device that does not start.
      console.warn(error);
      failed.push('webgpu');
      causes.push(error);
    }
  }
  if (openers.hasWebGl2) {
    try {
      return openers.webGl2();
    } catch (error) {
      // A canvas that gives no WebGL2 context: as if the browser has no WebGL2.
      if (!(error instanceof Error && error.name === 'NoWebGl2')) {
        failed.push('webgl2');
        causes.push(error);
      }
    }
  }
  if (failed.length === 0) throw new GpuUnsupportedError();
  throw new GpuStartError(failed, causes);
}

/** The browser's graphics: what `main.ts` gives to `GpuStore.load`. */
export function openWasmGpu(): Promise<Gpu> {
  const hasWebGpu = typeof navigator !== 'undefined' && 'gpu' in navigator && !!navigator.gpu;
  const hasWebGl2 = typeof WebGL2RenderingContext !== 'undefined' && typeof document !== 'undefined';
  return openGraphics({ hasWebGpu, hasWebGl2, webGpu: () => Gpu.init(), webGl2: () => Gpu.initWebGl2() });
}
