// The graphics device as the UI sees it (ticket 40): WebGPU when the browser has it, else WebGL2.
// With WebGPU one device serves all canvases and the cloth solver; with WebGL2 each canvas opens
// its own (crates/web/src/gpu.rs) and the cloth simulates on the CPU in a worker (ticket 41).
// Without either, the canvases show a message and the rest of the app works.
import type { Gpu } from './generated/toile_web.js';
import { t } from './i18n/i18n.svelte.js';

export type GpuStatus = 'loading' | 'ready' | 'unsupported' | 'failed' | 'lost';

/** The graphics API that the canvases draw with (`Gpu.api`). */
export type GraphicsApi = 'webgpu' | 'webgl2';

/** The browser has neither WebGPU nor WebGL2. (Its message is for the console; noGraphicsAdvice is for the user.) */
export class GpuUnsupportedError extends Error {
  constructor() {
    super('This browser does not have WebGPU or WebGL2.');
    this.name = 'GpuUnsupportedError';
  }
}

/** The browser has WebGPU or WebGL2 (or both), but none of them started. */
export class GpuStartError extends Error {
  /** The APIs that the browser has and that did not start. */
  readonly apis: GraphicsApi[];
  readonly causes: unknown[];

  constructor(apis: GraphicsApi[], causes: unknown[]) {
    super(startFailure(apis));
    this.name = 'GpuStartError';
    this.apis = apis;
    this.causes = causes;
  }
}

const API_NAMES: Record<GraphicsApi, string> = { webgpu: 'WebGPU', webgl2: 'WebGL2' };

/** The name of an API in the UI: "WebGPU" or "WebGL2". */
export function graphicsApiName(api: GraphicsApi): string {
  return API_NAMES[api];
}

/** The message when the APIs that the browser has did not start, in the language in use. */
export function startFailure(apis: GraphicsApi[]): string {
  const names = apis.map(graphicsApiName);
  if (names.length === 0) return t('gpu.cannotStart');
  return t('gpu.apisCannotStart', { apis: names.join(t('gpu.and')) });
}

/** The parts of `navigator` that `noGraphicsAdvice` reads. */
export interface NavigatorLike {
  userAgent: string;
  platform?: string;
  maxTouchPoints?: number;
}

/**
 * What to do when the browser has neither WebGPU nor WebGL2. On an iPad or an iPhone every browser
 * uses the system's WebKit, so another browser does not help: a system update does (Safari has
 * WebGL2 from version 15; the app is checked against Safari 17.5). iPadOS Safari gives a Mac user
 * agent; its touch points tell it from a Mac.
 */
export function noGraphicsAdvice(nav: NavigatorLike): string {
  const ua = nav.userAgent;
  const ipad = /iPad/.test(ua) || ((nav.platform === 'MacIntel' || /Macintosh/.test(ua)) && (nav.maxTouchPoints ?? 0) > 1);
  if (ipad) return t('gpu.adviceIpad');
  if (/iPhone|iPod/.test(ua)) return t('gpu.adviceIphone');
  return t('gpu.adviceBrowser');
}

export class GpuStore {
  status: GpuStatus = $state('loading');
  /** The device, when `status` is `ready`. */
  gpu: Gpu | null = $state.raw(null);
  /** The API of the device; it stays after the device is lost. */
  api: GraphicsApi | null = $state(null);
  /** The APIs that did not start, when `status` is `failed`. */
  #failed: GraphicsApi[] = $state([]);

  /** The message when `status` is `failed`, in the language in use. */
  get failure(): string {
    return startFailure(this.#failed);
  }

  /** True when the device is ready: the cloth simulates on the GPU (WebGPU) or on the CPU (WebGL2, ticket 41). */
  get canSimulate(): boolean {
    return this.status === 'ready';
  }

  async load(open: () => Promise<Gpu>): Promise<void> {
    try {
      const gpu = await open();
      gpu.onLost(() => {
        this.status = 'lost';
        this.gpu = null;
      });
      this.gpu = gpu;
      this.api = gpu.api;
      this.status = 'ready';
    } catch (error) {
      if (error instanceof GpuUnsupportedError) {
        this.status = 'unsupported';
      } else {
        console.warn(error);
        this.#failed = error instanceof GpuStartError ? error.apis : [];
        this.status = 'failed';
      }
    }
  }
}
