// Where the handles on the garment go (v2 ticket 08), and which values they take. No DOM.

export interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** A handle is 44 px to touch; two keep 8 px between them; 8 px from the edges of the view. */
export const HANDLE_SIZE = 44;
export const HANDLE_GAP = 8;
const EDGE = 8;

/**
 * The centres of handles that want to be at `wanted`, CSS px of the view: inside it, clear of the
 * `blocked` boxes (the view's own things) and of each other, moved up or down the least.
 */
export function placeHandles(wanted: readonly { x: number; y: number }[], size: { width: number; height: number }, blocked: readonly Box[] = []): { x: number; y: number }[] {
  const half = HANDLE_SIZE / 2;
  const within = (value: number, extent: number) => Math.min(Math.max(value, half + EDGE), Math.max(half + EDGE, extent - half - EDGE));
  const boxes: Box[] = [...blocked];
  return wanted.map((want) => {
    const x = within(want.x, size.width);
    const start = within(want.y, size.height);
    const free = (y: number) =>
      boxes.every((b) => x + half + HANDLE_GAP <= b.left || x - half - HANDLE_GAP >= b.right || y + half + HANDLE_GAP <= b.top || y - half - HANDLE_GAP >= b.bottom);
    // The nearest free height: the wanted one, then just over or under a box in the way.
    const candidates = [start, ...boxes.flatMap((b) => [b.top - half - HANDLE_GAP, b.bottom + half + HANDLE_GAP])]
      .filter((y) => y === within(y, size.height) && free(y))
      .sort((a, b) => Math.abs(a - start) - Math.abs(b - start));
    const y = candidates[0] ?? start;
    boxes.push({ left: x - half, top: y - half, right: x + half, bottom: y + half });
    return { x, y };
  });
}

/** A value of a number option: a multiple of its step, in its range. */
export function snapValue(value: number, option: { min: number; max: number; step: number }): number {
  const stepped = Math.round(value / option.step) * option.step;
  return Math.round(Math.min(option.max, Math.max(option.min, stepped)) * 1000) / 1000;
}
