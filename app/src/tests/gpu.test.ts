import { afterEach, describe, expect, it, vi } from 'vitest';
import type { Gpu } from '../generated/toile_web.js';
import { GpuStartError, GpuStore, GpuUnsupportedError, noGraphicsAdvice, startFailure } from '../gpu.svelte.js';
import { openGraphics, openWasmGpu, type GraphicsOpeners } from '../wasm-gpu.js';

afterEach(() => vi.restoreAllMocks());

const fakeGpu = (api: 'webgpu' | 'webgl2') => ({ api, onLost: () => {} }) as unknown as Gpu;
const noWebGl2 = () => {
  const error = new Error('This browser gives no WebGL2 context.');
  error.name = 'NoWebGl2';
  return error;
};

describe('GpuStore', () => {
  it('is unsupported without navigator.gpu and WebGL2 (jsdom has neither)', async () => {
    const gpu = new GpuStore();
    expect(gpu.status).toBe('loading');
    await gpu.load(openWasmGpu);
    expect(gpu.status).toBe('unsupported');
    expect(gpu.gpu).toBeNull();
    expect(gpu.api).toBeNull();
  });

  it('has failed if no API starts, and says which', async () => {
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    const gpu = new GpuStore();
    await gpu.load(() => Promise.reject(new GpuStartError(['webgpu', 'webgl2'], [])));
    expect(gpu.status).toBe('failed');
    expect(gpu.failure).toBe('WebGPU and WebGL2 cannot start on this device.');
    expect(warn).toHaveBeenCalled();
    const other = new GpuStore();
    await other.load(() => Promise.reject(new Error('WebGPU gives no adapter')));
    expect(other.status).toBe('failed');
    expect(other.failure).toBe('The graphics device cannot start.');
  });

  it('is ready with a device, and lost when the browser loses it', async () => {
    let lose = () => {};
    const device = { api: 'webgpu', onLost: (callback: () => void) => (lose = callback) } as unknown as Gpu;
    const gpu = new GpuStore();
    await gpu.load(async () => device);
    expect(gpu.status).toBe('ready');
    expect(gpu.gpu).toBe(device);
    expect(gpu.api).toBe('webgpu');
    expect(gpu.canSimulate).toBe(true);
    lose();
    expect(gpu.status).toBe('lost');
    expect(gpu.gpu).toBeNull();
    expect(gpu.canSimulate).toBe(false);
  });

  it('simulates with WebGL2 too (on the CPU, ticket 41)', async () => {
    const gpu = new GpuStore();
    await gpu.load(async () => fakeGpu('webgl2'));
    expect(gpu.status).toBe('ready');
    expect(gpu.api).toBe('webgl2');
    expect(gpu.canSimulate).toBe(true);
  });

  it('tells unsupported from failed by the error class', () => {
    expect(new GpuUnsupportedError()).toBeInstanceOf(Error);
    expect(new GpuStartError(['webgl2'], [])).toBeInstanceOf(Error);
  });
});

describe('openGraphics', () => {
  function openers(over: Partial<GraphicsOpeners>): GraphicsOpeners {
    return {
      hasWebGpu: true,
      hasWebGl2: true,
      webGpu: async () => fakeGpu('webgpu'),
      webGl2: () => fakeGpu('webgl2'),
      ...over,
    };
  }

  it('opens WebGPU first, and does not touch WebGL2 then', async () => {
    const webGl2 = vi.fn(() => fakeGpu('webgl2'));
    expect((await openGraphics(openers({ webGl2 }))).api).toBe('webgpu');
    expect(webGl2).not.toHaveBeenCalled();
  });

  it('opens WebGL2 without navigator.gpu (Safari 17)', async () => {
    const webGpu = vi.fn(async () => fakeGpu('webgpu'));
    expect((await openGraphics(openers({ hasWebGpu: false, webGpu }))).api).toBe('webgl2');
    expect(webGpu).not.toHaveBeenCalled();
  });

  it('opens WebGL2 when WebGPU gives no adapter or device', async () => {
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    const gpu = await openGraphics(openers({ webGpu: () => Promise.reject(new Error('WebGPU gives no adapter')) }));
    expect(gpu.api).toBe('webgl2');
    expect(warn).toHaveBeenCalled();
  });

  it('is unsupported with neither API, or a canvas that gives no WebGL2 context', async () => {
    await expect(openGraphics(openers({ hasWebGpu: false, hasWebGl2: false }))).rejects.toBeInstanceOf(GpuUnsupportedError);
    const webGl2 = () => {
      throw noWebGl2();
    };
    await expect(openGraphics(openers({ hasWebGpu: false, webGl2 }))).rejects.toBeInstanceOf(GpuUnsupportedError);
  });

  it('has failed when the APIs that the browser has do not start', async () => {
    vi.spyOn(console, 'warn').mockImplementation(() => {});
    const webGpu = () => Promise.reject(new Error('WebGPU gives no device'));
    const webGl2 = () => {
      throw new Error('WebGL2 gives no adapter');
    };
    await expect(openGraphics(openers({ webGpu, webGl2 }))).rejects.toThrow('WebGPU and WebGL2 cannot start on this device.');
    await expect(openGraphics(openers({ hasWebGpu: false, webGl2 }))).rejects.toThrow('WebGL2 cannot start on this device.');
    await expect(openGraphics(openers({ webGpu, hasWebGl2: false }))).rejects.toThrow('WebGPU cannot start on this device.');
    // WebGPU did not start and the canvas gives no WebGL2 context: WebGPU is what failed.
    const none = () => {
      throw noWebGl2();
    };
    const error = await openGraphics(openers({ webGpu, webGl2: none })).catch((e: unknown) => e);
    expect(error).toBeInstanceOf(GpuStartError);
    expect((error as GpuStartError).apis).toEqual(['webgpu']);
  });
});

describe('startFailure', () => {
  it('names the APIs that did not start', () => {
    expect(startFailure(['webgl2'])).toBe('WebGL2 cannot start on this device.');
    expect(startFailure([])).toBe('The graphics device cannot start.');
  });
});

describe('noGraphicsAdvice', () => {
  const ipadSafari = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.5 Safari/605.1.15';
  it('asks an iPad for iPadOS 17.5, also when Safari gives a Mac user agent', () => {
    const advice = 'This iPad does not have WebGPU or WebGL2. Update iPadOS to version 17.5 or later.';
    expect(noGraphicsAdvice({ userAgent: ipadSafari, platform: 'MacIntel', maxTouchPoints: 5 })).toBe(advice);
    // Chrome on an iPad (it uses the system's WebKit too).
    const chrome = 'Mozilla/5.0 (iPad; CPU OS 17_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) CriOS/126.0 Mobile/15E148 Safari/604.1';
    expect(noGraphicsAdvice({ userAgent: chrome, platform: 'iPad', maxTouchPoints: 5 })).toBe(advice);
  });

  it('asks an iPhone for iOS 17.5', () => {
    const ua = 'Mozilla/5.0 (iPhone; CPU iPhone OS 14_8 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/14.1 Mobile/15E148 Safari/604.1';
    expect(noGraphicsAdvice({ userAgent: ua, platform: 'iPhone', maxTouchPoints: 5 })).toBe(
      'This iPhone does not have WebGPU or WebGL2. Update iOS to version 17.5 or later.',
    );
  });

  it('names the current browsers on a computer (a Mac has no touch points)', () => {
    const advice = 'This browser does not have WebGPU or WebGL2. Use the latest version of Safari, Chrome, Edge or Firefox.';
    expect(noGraphicsAdvice({ userAgent: ipadSafari, platform: 'MacIntel', maxTouchPoints: 0 })).toBe(advice);
    expect(noGraphicsAdvice({ userAgent: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) Firefox/128.0', platform: 'Win32', maxTouchPoints: 10 })).toBe(advice);
  });
});
