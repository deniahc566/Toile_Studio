// The finer cloth of a final picture (v2 ticket 32, crates/web/src/fine.rs): made, settled and kept
// as the drape of the pictures. The design and its cloth in the view do not change. Loaded when the
// first one is asked for.

import type { Engine } from '../generated/toile_web.js';
import { MockupError, orAbort, turn, type StillCanvas } from './render.js';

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
    // Until the cloth is still (or has had its time) and its collar lies on it.
    let stop = false;
    for (;;) {
      const [frames, done] = canvas.stepFine(stop);
      // The cloth started again (it blew up, fine.rs): its frames count from 0.
      if (frames < last) {
        last = 0;
        stop = false;
        moved = performance.now();
      }
      if (frames > last) {
        last = frames;
        moved = performance.now();
        onshare(Math.min(1, frames / MAX_FRAMES));
      }
      if (done) break;
      const stuck = performance.now() - moved > STUCK_MS;
      // The collar does not come either: the cloth is taken as it is.
      if (stuck && stop) break;
      // No frame ever came: there is no finer cloth to take.
      if (stuck && last === 0) throw new MockupError('mockup.failed');
      if (!stop && (stuck || frames >= MAX_FRAMES)) {
        stop = true;
        moved = performance.now();
      }
      await turn(8);
      signal.throwIfAborted();
    }
    // The read goes to the same solver, which may answer no more: Cancel must still get through.
    const kept = await orAbort(canvas.keepFine(), signal);
    if (!kept) throw new MockupError('mockup.failed');
  } finally {
    canvas.dropFine();
    worker?.terminate();
  }
}
