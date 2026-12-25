// The UI state of the sizes of a pattern (v2 ticket 33): what was copied, and how a drag on the
// nest works. None of it is in the project.
import type { PieceId, Point, PointId } from '../generated/toile_web.js';

export const gradingUi: {
  /** A drag on the nest changes only the size on the avatar. */
  oneSize: boolean;
  /** The design, of which open project, that the point or the piece below was copied in. */
  scope: string;
  /** The point or the piece whose steps "Paste" gives. */
  point: PointId | null;
  piece: PieceId | null;
  flipX: boolean;
  flipY: boolean;
} = $state({ oneSize: false, scope: '', point: null, piece: null, flipX: false, flipY: false });

/** Two steps are the same, to the precision of the fields. */
const same = (a: Point, b: Point) => Math.abs(a.x - b.x) < 0.05 && Math.abs(a.y - b.y) < 0.05;

/** The step from the size `row` to the next one. */
export function rowStep(steps: readonly Point[], row: number): Point {
  const a = steps[row];
  const b = steps[row + 1];
  return a && b ? { x: b.x - a.x, y: b.y - a.y } : { x: 0, y: 0 };
}

/** True if each size is the same step from the one before. */
export function evenSteps(steps: readonly Point[]): boolean {
  return steps.length < 3 || steps.slice(1, -1).every((_, i) => same(rowStep(steps, i + 1), rowStep(steps, 0)));
}

/** True if every point has the same step in `row`. */
export function sameRow(points: readonly (readonly Point[])[], row: number): boolean {
  return points.every((steps) => same(rowStep(steps, row), rowStep(points[0], row)));
}

/** The name that a new size gets: the next of the usual letters, else its number. */
export function nextSizeName(names: readonly string[]): string {
  const usual = ['XS', 'S', 'M', 'L', 'XL', 'XXL', 'XXXL'];
  const last = usual.indexOf(names[names.length - 1] ?? '');
  const free = usual.slice(last + 1).find((name) => !names.includes(name));
  if (free) return free;
  let n = names.length + 1;
  while (names.includes(String(n))) n += 1;
  return String(n);
}
