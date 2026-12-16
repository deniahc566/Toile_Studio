import { describe, expect, it } from 'vitest';
import { sizeFromCss, sizeFromEntry } from '../pattern/canvas-size.js';
import { formatZoom } from '../pattern/zoom.js';

const entry = (width: number, height: number, device?: [number, number]) =>
  ({
    contentRect: { width, height },
    contentBoxSize: [{ inlineSize: width, blockSize: height }],
    devicePixelContentBoxSize: device ? [{ inlineSize: device[0], blockSize: device[1] }] : undefined,
  }) as unknown as ResizeObserverEntry;

describe('canvas size', () => {
  it('uses the exact device size when the browser gives it', () => {
    expect(sizeFromEntry(entry(478.5, 709, [957, 1418]), 2)).toEqual({ width: 478.5, height: 709, pixelWidth: 957, pixelHeight: 1418 });
    // Pixel snapping can make the device size one pixel different from CSS size × ratio.
    expect(sizeFromEntry(entry(100.3, 50.5, [151, 75]), 1.5).pixelWidth).toBe(151);
  });

  it('else uses CSS size × devicePixelRatio, rounded (Safari)', () => {
    expect(sizeFromEntry(entry(478.5, 709), 3)).toEqual({ width: 478.5, height: 709, pixelWidth: 1436, pixelHeight: 2127 });
    expect(sizeFromCss(10.2, 10.7, 1)).toEqual({ width: 10.2, height: 10.7, pixelWidth: 10, pixelHeight: 11 });
  });

  it('ignores a device size that does not agree with the ratio (device emulation)', () => {
    expect(sizeFromEntry(entry(479, 709, [479, 709]), 2)).toEqual({ width: 479, height: 709, pixelWidth: 958, pixelHeight: 1418 });
  });
});

describe('formatZoom', () => {
  it('shows a whole percent, with one decimal below 10 %', () => {
    expect(formatZoom(1)).toBe('100 %');
    expect(formatZoom(0.38864)).toBe('39 %');
    expect(formatZoom(64)).toBe('6400 %');
    expect(formatZoom(0.085)).toBe('8.5 %');
    expect(formatZoom(0.02)).toBe('2.0 %');
  });
});
