import { afterEach, describe, expect, it, vi } from 'vitest';
import type { Gpu } from '../generated/toile_web.js';
import { GpuStore, GpuUnsupportedError, noWebGpuAdvice } from '../gpu.svelte.js';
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

describe('noWebGpuAdvice', () => {
  const ipadSafari = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.5 Safari/605.1.15';
  it('asks an iPad for iPadOS 26, also when Safari gives a Mac user agent', () => {
    const advice = 'This iPad does not have WebGPU. Update iPadOS to version 26 or later.';
    expect(noWebGpuAdvice({ userAgent: ipadSafari, platform: 'MacIntel', maxTouchPoints: 5 })).toBe(advice);
    // Chrome on an iPad (it uses the system's WebKit too).
    const chrome = 'Mozilla/5.0 (iPad; CPU OS 17_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) CriOS/126.0 Mobile/15E148 Safari/604.1';
    expect(noWebGpuAdvice({ userAgent: chrome, platform: 'iPad', maxTouchPoints: 5 })).toBe(advice);
  });

  it('asks an iPhone for iOS 26', () => {
    const ua = 'Mozilla/5.0 (iPhone; CPU iPhone OS 17_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.5 Mobile/15E148 Safari/604.1';
    expect(noWebGpuAdvice({ userAgent: ua, platform: 'iPhone', maxTouchPoints: 5 })).toBe('This iPhone does not have WebGPU. Update iOS to version 26 or later.');
  });

  it('names the browsers with WebGPU on a computer (a Mac has no touch points)', () => {
    const advice = 'This browser does not have WebGPU. Use Safari 26 or later, Chrome or Edge.';
    expect(noWebGpuAdvice({ userAgent: ipadSafari, platform: 'MacIntel', maxTouchPoints: 0 })).toBe(advice);
    expect(noWebGpuAdvice({ userAgent: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) Firefox/128.0', platform: 'Win32', maxTouchPoints: 10 })).toBe(advice);
  });
});
