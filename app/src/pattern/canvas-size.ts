// The size of a canvas in CSS and device pixels, so that the backing store has one texel per
// device pixel (no stretch, no blur). Chrome, Edge and Firefox give the exact device size
// (ResizeObserver device-pixel-content-box); Safari does not, so it is CSS size × devicePixelRatio,
// rounded. Rust clamps the device size to the GPU's largest texture.

export interface CanvasSize {
  /** The content box, CSS px. */
  width: number;
  height: number;
  /** The backing store, device px. */
  pixelWidth: number;
  pixelHeight: number;
}

/**
 * The size from a ResizeObserver entry. The exact device size is used only if it agrees with
 * CSS size × `ratio` (within rounding): Chromium's device emulation (deviceScaleFactor in tests)
 * reports a devicePixelContentBoxSize without the emulated ratio.
 */
export function sizeFromEntry(entry: ResizeObserverEntry, ratio: number): CanvasSize {
  const box = entry.contentBoxSize?.[0];
  // The canvas is never in a vertical writing mode, so inline is width and block is height.
  const width = box ? box.inlineSize : entry.contentRect.width;
  const height = box ? box.blockSize : entry.contentRect.height;
  const estimate = sizeFromCss(width, height, ratio);
  const device = entry.devicePixelContentBoxSize?.[0];
  const agrees =
    device &&
    Math.abs(device.inlineSize - estimate.pixelWidth) <= 1 &&
    Math.abs(device.blockSize - estimate.pixelHeight) <= 1;
  return agrees ? { width, height, pixelWidth: device.inlineSize, pixelHeight: device.blockSize } : estimate;
}

/** The size when only the CSS size is known. */
export function sizeFromCss(width: number, height: number, ratio: number): CanvasSize {
  return { width, height, pixelWidth: Math.round(width * ratio), pixelHeight: Math.round(height * ratio) };
}

/**
 * Calls `onSize` now (in the first ResizeObserver callback) and each time the canvas size or the
 * device pixel ratio changes. Returns a function that stops it.
 */
export function observeCanvasSize(canvas: HTMLElement, onSize: (size: CanvasSize) => void): () => void {
  const observer = new ResizeObserver((entries) => {
    const entry = entries[entries.length - 1];
    if (entry) onSize(sizeFromEntry(entry, window.devicePixelRatio || 1));
  });
  let exact = true;
  try {
    observer.observe(canvas, { box: 'device-pixel-content-box' });
  } catch {
    exact = false;
    observer.observe(canvas, { box: 'content-box' });
  }

  // Without device-pixel-content-box (Safari), the observer does not see a new devicePixelRatio
  // (browser zoom, a window moved to another screen) if the CSS size stays the same.
  let media: MediaQueryList | null = null;
  const onRatio = () => {
    const rect = canvas.getBoundingClientRect();
    onSize(sizeFromCss(rect.width, rect.height, window.devicePixelRatio || 1));
    watchRatio();
  };
  const watchRatio = () => {
    media?.removeEventListener('change', onRatio);
    media = window.matchMedia(`(resolution: ${window.devicePixelRatio || 1}dppx)`);
    media.addEventListener('change', onRatio);
  };
  if (!exact) watchRatio();

  return () => {
    observer.disconnect();
    media?.removeEventListener('change', onRatio);
  };
}
