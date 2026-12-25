// The finer cloth of a final picture (v2 ticket 32, crates/web/src/fine.rs): made, settled and kept
// as the drape of the pictures. The design and its cloth in the view do not change. Loaded when the
// first one is asked for.

import type { Engine } from '../generated/toile_web.js';
import { MockupError, type StillCanvas } from './render.js';

/** The longest that the finer cloth settles, in frames of the simulation (1/60 s of the drape). */
const MAX_FRAMES = 180;
/** The longest wait for a frame before the cloth is taken as it is, ms. */
const STUCK_MS = 120_000;

export async function settleFine(canvas: StillCanvas, engine: Engine, signal: AbortSignal, onshare: (share: number) => void): Promise<void> {
  const worker = canvas.fineNeedsWorker ? await (await import('../viewport/cloth-solver.js')).startAppClothWorker() : null;
  try {
    signal.throwIfAborted();
    canvas.startFine(engine, worker);
    let last = 0;
    let moved = performance.now();
    for (;;) {
      const [frames, atRest] = canvas.stepFine();
      if (frames > last) {
        last = frames;
        moved = performance.now();
        onshare(Math.min(1, frames / MAX_FRAMES));
      }
      if (atRest || frames >= MAX_FRAMES || performance.now() - moved > STUCK_MS) break;
      await new Promise((resolve) => setTimeout(resolve, 8));
      signal.throwIfAborted();
    }
    const kept = await canvas.keepFine();
    signal.throwIfAborted();
    if (!kept) throw new MockupError('mockup.failed');
  } finally {
    canvas.dropFine();
    worker?.terminate();
  }
}
