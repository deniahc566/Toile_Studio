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

/** The parts of `navigator` that `noWebGpuAdvice` reads. */
export interface NavigatorLike {
  userAgent: string;
  platform?: string;
  maxTouchPoints?: number;
}

/**
 * What to do when the browser has no WebGPU. On an iPad or an iPhone every browser uses the
 * system's WebKit, so another browser does not help: only a system update (26 or later) does.
 * iPadOS Safari gives a Mac user agent; its touch points tell it from a Mac.
 */
export function noWebGpuAdvice(nav: NavigatorLike): string {
  const ua = nav.userAgent;
  const ipad = /iPad/.test(ua) || ((nav.platform === 'MacIntel' || /Macintosh/.test(ua)) && (nav.maxTouchPoints ?? 0) > 1);
  if (ipad) return 'This iPad does not have WebGPU. Update iPadOS to version 26 or later.';
  if (/iPhone|iPod/.test(ua)) return 'This iPhone does not have WebGPU. Update iOS to version 26 or later.';
  return 'This browser does not have WebGPU. Use Safari 26 or later, Chrome or Edge.';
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
