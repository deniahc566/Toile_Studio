// The places of a dragged detail on the screen (v2 ticket 08). No DOM.
import type { GarmentPlace } from '../generated/toile_web.js';

/** How far (CSS px) from a place a drop still goes to it. */
export const DROP_REACH = 96;

/** The parts of a place's line that the camera sees, each of two points or more. */
export function visibleRuns(line: GarmentPlace['line']): [number, number][][] {
  const runs: [number, number][][] = [[]];
  for (const point of line) {
    if (point) runs[runs.length - 1].push(point);
    else runs.push([]);
  }
  return runs.filter((run) => run.length > 1);
}

/** The place nearest to `at` (what the camera sees of it), if it is within `reach`. */
export function nearestPlace(places: readonly GarmentPlace[], at: { x: number; y: number }, reach = DROP_REACH): GarmentPlace | null {
  let best: GarmentPlace | null = null;
  let distance = reach;
  for (const place of places) {
    for (const run of visibleRuns(place.line)) {
      for (let i = 1; i < run.length; i++) {
        const [[ax, ay], [bx, by]] = [run[i - 1], run[i]];
        const length = (bx - ax) ** 2 + (by - ay) ** 2;
        const s = length > 0 ? Math.min(1, Math.max(0, ((at.x - ax) * (bx - ax) + (at.y - ay) * (by - ay)) / length)) : 0;
        const d = Math.hypot(at.x - ax - s * (bx - ax), at.y - ay - s * (by - ay));
        if (d <= distance) [best, distance] = [place, d];
      }
    }
  }
  return best;
}
