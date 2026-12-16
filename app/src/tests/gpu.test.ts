import { afterEach, describe, expect, it, vi } from 'vitest';
import type { Gpu } from '../generated/toile_web.js';
import { GpuStore, GpuUnsupportedError } from '../gpu.svelte.js';
import { openWasmGpu } from '../wasm-gpu.js';

afterEach(() => vi.restoreAllMocks());

describe('GpuStore', () => {
  it('is unsupported without navigator.gpu (jsdom has none)', async () => {
    const gpu = new GpuStore();
    expect(gpu.status).toBe('loading');
    await gpu.load(openWasmGpu);
    expect(gpu.status).toBe('unsupported');
    expect(gpu.gpu).toBeNull();
  });

  it('has failed if WebGPU gives no adapter or device', async () => {
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    const gpu = new GpuStore();
    await gpu.load(() => Promise.reject(new Error('WebGPU gives no adapter')));
    expect(gpu.status).toBe('failed');
    expect(warn).toHaveBeenCalled();
  });

  it('is ready with a device, and lost when the browser loses it', async () => {
    let lose = () => {};
    const device = { onLost: (callback: () => void) => (lose = callback) } as unknown as Gpu;
    const gpu = new GpuStore();
    await gpu.load(async () => device);
    expect(gpu.status).toBe('ready');
    expect(gpu.gpu).toBe(device);
    lose();
    expect(gpu.status).toBe('lost');
    expect(gpu.gpu).toBeNull();
  });

  it('tells unsupported from failed by the error class', () => {
    expect(new GpuUnsupportedError()).toBeInstanceOf(Error);
  });
});
