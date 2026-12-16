// The split between the 2D and the 3D pane in a wide window: the share of the 2D pane (0 to 1).
// Each pane keeps at least MIN_PANE CSS px. No DOM, so tests can call it.

export const DEFAULT_SPLIT = 0.5;
/** CSS px: room for the pane header and a usable canvas. */
export const MIN_PANE = 240;
/** Arrow keys move the split by 2 % (Shift: 10 %). */
export const KEY_STEP = 0.02;
export const KEY_STEP_LARGE = 0.1;

/** The smallest and the largest share for a layout `width` CSS px wide. */
export function splitLimits(width: number, minPane = MIN_PANE): { min: number; max: number } {
  if (!(width > 0) || width <= 2 * minPane) return { min: DEFAULT_SPLIT, max: DEFAULT_SPLIT };
  const min = minPane / width;
  return { min, max: 1 - min };
}

export function clampSplit(split: number, width: number, minPane = MIN_PANE): number {
  const { min, max } = splitLimits(width, minPane);
  if (!Number.isFinite(split)) return DEFAULT_SPLIT;
  return Math.min(max, Math.max(min, split));
}

/** The share for a pointer at `x` CSS px from the left edge of a layout `width` wide. */
export function splitAt(x: number, width: number, minPane = MIN_PANE): number {
  return clampSplit(width > 0 ? x / width : DEFAULT_SPLIT, width, minPane);
}

/** The share after a key on the focused separator, or null for other keys. */
export function splitAfterKey(
  key: string,
  shiftKey: boolean,
  split: number,
  width: number,
  minPane = MIN_PANE,
): number | null {
  const step = shiftKey ? KEY_STEP_LARGE : KEY_STEP;
  const { min, max } = splitLimits(width, minPane);
  switch (key) {
    case 'ArrowLeft':
    case 'ArrowDown':
      return clampSplit(split - step, width, minPane);
    case 'ArrowRight':
    case 'ArrowUp':
      return clampSplit(split + step, width, minPane);
    case 'Home':
      return min;
    case 'End':
      return max;
    default:
      return null;
  }
}
