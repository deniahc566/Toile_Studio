// WebGPU as the UI sees it: one device for all canvases (the 2D pattern now, the 3D view later).
// Without WebGPU the canvases show a message and the rest of the app works.
import type { Gpu } from './generated/toile_web.js';

export type GpuStatus = 'loading' | 'ready' | 'unsupported' | 'failed' | 'lost';

/** The browser has no `navigator.gpu`. */
export class GpuUnsupportedError extends Error {
  constructor() {
    super('This browser does not have WebGPU.');
    this.name = 'GpuUnsupportedError';
  }
}

export class GpuStore {
  status: GpuStatus = $state('loading');
  /** The device, when `status` is `ready`. */
  gpu: Gpu | null = $state.raw(null);

  async load(open: () => Promise<Gpu>): Promise<void> {
    try {
      const gpu = await open();
      gpu.onLost(() => {
        this.status = 'lost';
        this.gpu = null;
      });
      this.gpu = gpu;
      this.status = 'ready';
    } catch (error) {
      if (error instanceof GpuUnsupportedError) {
        this.status = 'unsupported';
      } else {
        console.warn(error);
        this.status = 'failed';
      }
    }
  }
}
