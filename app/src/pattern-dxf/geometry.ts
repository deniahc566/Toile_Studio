// The outlines of a pattern as a DXF file needs them: y up, the mirror line of a piece on a fold
// as the first edge of its boundary, the notches as points of the boundary, and each point marked
// as a turn point (a corner) or a curve point.

export type Point = [number, number];

const SAME = 1e-4;

export const distance = (a: Point, b: Point) => Math.hypot(a[0] - b[0], a[1] - b[1]);

/** `[x0, y0, …]` of the pattern (y down) as points with y up, without a point twice in a row. */
export function points(flat: readonly number[], closed: boolean): Point[] {
  const out: Point[] = [];
  for (let i = 0; i + 1 < flat.length; i += 2) {
    const p: Point = [flat[i], -flat[i + 1]];
    if (out.length === 0 || distance(out[out.length - 1], p) > SAME) out.push(p);
  }
  if (closed && out.length > 1 && distance(out[0], out[out.length - 1]) <= SAME) out.pop();
  return out;
}

/**
 * A closed line that has an edge on the fold line `a`–`b`, turned so that its first two points are
 * the ends of that edge (ASTM D6673: the boundary's first or last two points are the mirror line).
 * Other points on the fold line are inside that edge and go away.
 */
export function mirrorFirst(ring: readonly Point[], a: Point, b: Point): Point[] {
  const length = distance(a, b);
  const [ux, uy] = [(b[0] - a[0]) / length, (b[1] - a[1]) / length];
  const on = ring
    .map((p, i) => ({ i, across: (p[0] - a[0]) * -uy + (p[1] - a[1]) * ux, along: (p[0] - a[0]) * ux + (p[1] - a[1]) * uy }))
    .filter((q) => Math.abs(q.across) < 1e-3)
    .sort((x, y) => x.along - y.along);
  if (on.length < 2) return [...ring];
  const [first, last] = [on[0].i, on[on.length - 1].i];
  const inner = new Set(on.slice(1, -1).map((q) => q.i));
  const n = ring.length;
  /** The next point that stays. */
  const next = (i: number) => {
    let j = (i + 1) % n;
    while (inner.has(j)) j = (j + 1) % n;
    return j;
  };
  // The edge goes from `start` straight to the other end.
  const start = next(first) === last ? first : last;
  const out: Point[] = [];
  for (let i = start; out.length < n - inner.size; i = next(i)) out.push(ring[i]);
  return out;
}

/**
 * Makes the point of the closed line nearest to `p` one of its points (a notch is on a point of
 * the boundary, as in the files of other pattern software) and returns it. `skipFirst`: the first
 * edge is the mirror line, which has no notch.
 */
export function addOnLine(ring: Point[], p: Point, skipFirst = false): Point {
  let best = { edge: 0, at: ring[0], off: Infinity };
  for (let i = skipFirst ? 1 : 0; i < ring.length; i++) {
    const [a, b] = [ring[i], ring[(i + 1) % ring.length]];
    const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
    const t = Math.max(0, Math.min(1, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy || 1)));
    const at: Point = [a[0] + dx * t, a[1] + dy * t];
    const off = distance(at, p);
    if (off < best.off) best = { edge: i, at, off };
  }
  for (const end of [ring[best.edge], ring[(best.edge + 1) % ring.length]]) {
    if (distance(end, best.at) < 0.01) return end;
  }
  ring.splice(best.edge + 1, 0, best.at);
  return best.at;
}

/** A turn sharper than this (degrees) is a corner, however short its edges. */
const SHARP = 30;
/** A curve is flattened to 0.01 mm: a turn whose edges would leave a curve farther than this is a corner. */
const CORNER_SAG = 0.03;
/** Below this turn (degrees) a point is on a straight line: neither a turn nor a curve point. */
const STRAIGHT = 0.05;

/** The turn points (corners, and the ends of an open line) and the curve points of a line. */
export function turnAndCurvePoints(line: readonly Point[], closed: boolean): { turn: Point[]; curve: Point[] } {
  const turn: Point[] = [];
  const curve: Point[] = [];
  const n = line.length;
  for (let i = 0; i < n; i++) {
    if (!closed && (i === 0 || i === n - 1)) {
      turn.push(line[i]);
      continue;
    }
    const [a, p, b] = [line[(i + n - 1) % n], line[i], line[(i + 1) % n]];
    const [ux, uy, vx, vy] = [p[0] - a[0], p[1] - a[1], b[0] - p[0], b[1] - p[1]];
    const angle = Math.abs(Math.atan2(ux * vy - uy * vx, ux * vx + uy * vy));
    const degrees = (angle * 180) / Math.PI;
    if (degrees < STRAIGHT) continue;
    const sag = (angle * Math.max(Math.hypot(ux, uy), Math.hypot(vx, vy))) / 8;
    (degrees > SHARP || sag > CORNER_SAG ? turn : curve).push(p);
  }
  return { turn, curve };
}

/** The point half way along a polyline and the direction of the line there, degrees. */
export function halfWay(points: ArrayLike<number>): { x: number; y: number; angle: number } {
  const lengths: number[] = [];
  for (let i = 0; i + 3 < points.length; i += 2) lengths.push(Math.hypot(points[i + 2] - points[i], points[i + 3] - points[i + 1]));
  let left = lengths.reduce((sum, length) => sum + length, 0) / 2;
  let i = 0;
  while (i < lengths.length - 1 && left > lengths[i]) left -= lengths[i++];
  const [x0, y0, x1, y1] = [points[2 * i], points[2 * i + 1], points[2 * i + 2], points[2 * i + 3]];
  const t = lengths[i] > 0 ? left / lengths[i] : 0;
  return { x: x0 + (x1 - x0) * t, y: y0 + (y1 - y0) * t, angle: (Math.atan2(y1 - y0, x1 - x0) * 180) / Math.PI };
}
