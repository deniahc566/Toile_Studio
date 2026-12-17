// Where the names of the placement points go in the 3D pane (ticket 62): no two labels over each
// other, every label inside the pane, a short leader line when a label had to move away from its
// dot, and dots only when the pane is narrow. A greedy placement, as a map places its names: the
// selected piece's point first, then from the top down; each label takes the first free place of
// beside its dot (away from the middle of the points), on the other side, then one, two or three
// label heights up or down. A label that finds no place is not shown (its dot is). Pure, so tests
// can call it.

export interface MarkerLabel {
  key: string;
  /** The dot, CSS px from the top left corner of the pane. */
  x: number;
  y: number;
  /** The label's width, CSS px. */
  width: number;
}

/** A marker with its label's place: the box (its height is LABEL_HEIGHT) and the leader line. */
export type PlacedLabel<T extends MarkerLabel> = T & {
  left: number;
  top: number;
  /** The label moved up or down from its dot: a line from the dot (`from`) to the label's near edge (`to`). */
  leader: { from: [number, number]; to: [number, number] } | null;
};

export interface LabelArea {
  width: number;
  height: number;
}

/** CSS px: the label's height, the space from the dot's center to the label, between labels and at the pane's edges. */
export const LABEL_HEIGHT = 18;
const OFFSET = 10;
const GAP = 2;
const MARGIN = 4;
/** The dot's half size (12 px box). */
const DOT = 6;
/** A pane narrower than this shows dots only (and the selected piece's point name). */
export const NARROW_PANE = 360;

interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

const overlaps = (a: Box, b: Box, gap = 0) =>
  a.left < b.right + gap && b.left < a.right + gap && a.top < b.bottom + gap && b.top < a.bottom + gap;

/** The labels' places for the markers in an area of `area` CSS px. `first`: the key to place first (the selected piece's point). */
export function layoutLabels<T extends MarkerLabel>(markers: readonly T[], area: LabelArea, first: string | null = null): PlacedLabel<T>[] {
  const shown = area.width < NARROW_PANE ? markers.filter((marker) => marker.key === first) : [...markers];
  if (shown.length === 0) return [];
  const middle = markers.reduce((sum, marker) => sum + marker.x, 0) / markers.length;
  const dots: Box[] = markers.map((m) => ({ left: m.x - DOT, top: m.y - DOT, right: m.x + DOT, bottom: m.y + DOT }));
  const order = shown.sort((a, b) => (a.key === first ? -1 : b.key === first ? 1 : a.y - b.y || a.x - b.x));
  const placed: (Box & { marker: T; leader: boolean })[] = [];
  const steps = [0, -1, 1, -2, 2, -3, 3];
  for (const marker of order) {
    const width = Math.min(marker.width, area.width - 2 * MARGIN);
    const sides = marker.x < middle - 4 ? (['left', 'right'] as const) : (['right', 'left'] as const);
    search: for (const step of steps) {
      for (const side of sides) {
        const left = side === 'right' ? marker.x + OFFSET : marker.x - OFFSET - width;
        const top = marker.y - LABEL_HEIGHT / 2 + step * (LABEL_HEIGHT + GAP);
        const box = { left, top, right: left + width, bottom: top + LABEL_HEIGHT };
        if (box.left < MARGIN || box.top < MARGIN || box.right > area.width - MARGIN || box.bottom > area.height - MARGIN) continue;
        if (placed.some((other) => overlaps(box, other, GAP)) || dots.some((dot) => overlaps(box, dot))) continue;
        placed.push({ ...box, marker, leader: step !== 0 });
        break search;
      }
    }
  }
  return placed.map(({ marker, left, top, right, leader }) => ({
    ...marker,
    left,
    top,
    width: right - left,
    leader: leader ? { from: [marker.x, marker.y], to: [left > marker.x ? left : right, top + LABEL_HEIGHT / 2] } : null,
  }));
}
