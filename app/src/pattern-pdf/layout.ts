// Where the pieces go on the sheet, and how the sheet is cut into pages (v2 ticket 09). All mm,
// x right and y down from the sheet's top left.

import type { Pattern, PatternPiece, PatternVariant } from '../generated/toile_web.js';

export type PaperId = 'a4' | 'letter' | 'a0';

export interface Paper {
  id: PaperId;
  /** Portrait, mm. */
  width: number;
  height: number;
}

export const PAPERS: Readonly<Record<PaperId, Paper>> = {
  a4: { id: 'a4', width: 210, height: 297 },
  letter: { id: 'letter', width: 215.9, height: 279.4 },
  a0: { id: 'a0', width: 841, height: 1189 },
};

/** The blank border of a page: no printer prints to the edge, and the pages' crosses are inside it. */
export const MARGIN = 10;
/** How far a page's drawing goes into its neighbour's: the strip where two pages show the same thing. */
export const OVERLAP = 10;
/** Room round a piece for its labels and notches, mm. */
export const ITEM_PAD = 6;
/** The space between two pieces on the sheet, mm. */
export const ITEM_GAP = 8;

export interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** The box round a piece at every size (its cutting lines, else its stitching lines), with room for labels. */
export function pieceBox(piece: PatternPiece): Box {
  let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
  const add = (points: ArrayLike<number>) => {
    for (let i = 0; i + 1 < points.length; i += 2) {
      x0 = Math.min(x0, points[i]);
      x1 = Math.max(x1, points[i]);
      y0 = Math.min(y0, points[i + 1]);
      y1 = Math.max(y1, points[i + 1]);
    }
  };
  for (const variant of piece.variants) {
    add(variant.stitch);
    if (variant.cutting) add(variant.cutting);
    add(variant.grain);
  }
  if (!Number.isFinite(x0)) [x0, y0, x1, y1] = [0, 0, 0, 0];
  return { x: x0 - ITEM_PAD, y: y0 - ITEM_PAD, width: x1 - x0 + 2 * ITEM_PAD, height: y1 - y0 + 2 * ITEM_PAD };
}

/** A box on a sheet: the index of the item, its sheet, and the place of its top left corner. */
export interface Placed {
  index: number;
  sheet: number;
  x: number;
  y: number;
}

export interface Packing {
  placed: Placed[];
  /** The width used and the height of the tallest sheet, mm. */
  width: number;
  height: number;
  sheets: number;
}

/**
 * Puts boxes in rows (shelves) on sheets `width` wide; a row goes to the next sheet when it would
 * pass `sheetHeight`. The tallest boxes come first (the first box first, with `firstStays`). A box
 * wider than the sheet sticks out.
 */
export function pack(boxes: readonly Box[], width: number, sheetHeight = Infinity, firstStays = false): Packing {
  const order = boxes.map((_, index) => index).sort((a, b) => boxes[b].height - boxes[a].height || a - b);
  // The first box (the instructions) is at the top left whatever its height.
  if (firstStays) order.splice(0, order.length, 0, ...order.filter((index) => index !== 0));
  const placed: Placed[] = [];
  let [x, y, shelf, sheet, used, tall] = [0, 0, 0, 0, 0, 0];
  for (const index of order) {
    const box = boxes[index];
    if (x > 0 && x + box.width > width) {
      [x, y, shelf] = [0, y + shelf + ITEM_GAP, 0];
    }
    if (y > 0 && y + box.height > sheetHeight) {
      tall = Math.max(tall, y + shelf);
      [x, y, shelf, sheet] = [0, 0, 0, sheet + 1];
    }
    placed.push({ index, sheet, x, y });
    x += box.width + ITEM_GAP;
    shelf = Math.max(shelf, box.height);
    used = Math.max(used, x - ITEM_GAP);
  }
  placed.sort((a, b) => a.index - b.index);
  return { placed, width: used, height: Math.max(tall, y + shelf), sheets: sheet + 1 };
}

/** How a sheet is cut into pages of one paper size. */
export interface TilePlan {
  paper: Paper;
  /** What one page shows, mm. */
  windowWidth: number;
  windowHeight: number;
  /** The distance between two pages' windows (the window less the overlap). */
  stepX: number;
  stepY: number;
  cols: number;
  rows: number;
}

export function tilePlan(paper: Paper, sheetWidth: number, sheetHeight: number): TilePlan {
  const windowWidth = paper.width - 2 * MARGIN;
  const windowHeight = paper.height - 2 * MARGIN;
  const [stepX, stepY] = [windowWidth - OVERLAP, windowHeight - OVERLAP];
  return {
    paper,
    windowWidth,
    windowHeight,
    stepX,
    stepY,
    cols: Math.max(1, Math.ceil((sheetWidth - OVERLAP) / stepX)),
    rows: Math.max(1, Math.ceil((sheetHeight - OVERLAP) / stepY)),
  };
}

/** The top left of the window of the page at row `row` and column `col`, on the sheet. */
export function tileOrigin(plan: TilePlan, row: number, col: number): { x: number; y: number } {
  return { x: col * plan.stepX, y: row * plan.stepY };
}

/** The lines that a piece draws, as point lists (to know which pages have ink). */
export function* pieceLines(piece: PatternPiece): Generator<ArrayLike<number>> {
  for (const variant of piece.variants) {
    yield variant.stitch;
    if (variant.cutting) yield variant.cutting;
    yield variant.grain;
    yield* variant.lines;
  }
}

/** The pages (indices `row * cols + col`) that show some of these lines, the lines at `(dx, dy)`. */
export function inkedTiles(plan: TilePlan, lines: Iterable<{ points: ArrayLike<number>; dx: number; dy: number }>): Set<number> {
  const inked = new Set<number>();
  const { cols, rows, stepX, stepY, windowWidth, windowHeight } = plan;
  const range = (low: number, high: number, step: number, window: number, count: number): [number, number] => [
    Math.max(0, Math.ceil((low - window) / step)),
    Math.min(count - 1, Math.floor(high / step)),
  ];
  for (const { points, dx, dy } of lines) {
    for (let i = 0; i + 3 < points.length; i += 2) {
      const [ax, ay, bx, by] = [points[i] + dx, points[i + 1] + dy, points[i + 2] + dx, points[i + 3] + dy];
      const [c0, c1] = range(Math.min(ax, bx), Math.max(ax, bx), stepX, windowWidth, cols);
      const [r0, r1] = range(Math.min(ay, by), Math.max(ay, by), stepY, windowHeight, rows);
      for (let r = r0; r <= r1; r++) for (let c = c0; c <= c1; c++) inked.add(r * cols + c);
    }
  }
  return inked;
}

export interface Arrangement {
  /** For each piece of the pattern: its sheet and the shift that puts it there. */
  items: { sheet: number; dx: number; dy: number }[];
  /** On A0: where the instructions' box goes (the first sheet). */
  info: { x: number; y: number } | null;
  width: number;
  height: number;
  sheets: number;
  /** For a tiled paper: the plan, and the pages that have ink in row-major order. */
  plan: TilePlan | null;
  pages: { row: number; col: number }[];
}

/**
 * Arranges the pieces: on A0, in rows on sheets of the paper's size (the `reserved` box, the
 * instructions, goes first at the top left); on A4 or Letter, in rows as wide as `cols` windows,
 * trying a few widths and taking the one with the fewest pages.
 */
export function arrange(pattern: Pattern, paper: Paper, reserved: Box | null): Arrangement {
  const boxes = pattern.pieces.map(pieceBox);
  const lay = (width: number, sheetHeight: number) => {
    const all = reserved ? [reserved, ...boxes] : boxes;
    const packing = pack(all, width, sheetHeight, reserved !== null);
    const shift = reserved ? 1 : 0;
    const items = boxes.map((box, i) => {
      const at = packing.placed[i + shift];
      return { sheet: at.sheet, dx: at.x - box.x, dy: at.y - box.y };
    });
    return { packing, items, info: reserved ? packing.placed[0] : null };
  };
  if (paper.id === 'a0') {
    const laid = lay(paper.width - 2 * MARGIN, paper.height - 2 * MARGIN);
    return {
      items: laid.items,
      info: laid.info,
      width: paper.width - 2 * MARGIN,
      height: paper.height - 2 * MARGIN,
      sheets: laid.packing.sheets,
      plan: null,
      pages: [],
    };
  }
  let best: { plan: TilePlan; items: Arrangement['items']; pages: Arrangement['pages']; height: number } | null = null;
  for (let cols = 1; cols <= 6; cols++) {
    const base = tilePlan(paper, 0, 0);
    const width = cols * base.stepX + OVERLAP;
    const laid = lay(width, Infinity);
    const plan = tilePlan(paper, laid.packing.width, laid.packing.height);
    const lines = pattern.pieces.flatMap((piece, i) =>
      [...pieceLines(piece)].map((points) => ({ points, dx: laid.items[i].dx, dy: laid.items[i].dy })),
    );
    const inked = inkedTiles(plan, lines);
    const pages = [...inked].sort((a, b) => a - b).map((index) => ({ row: Math.floor(index / plan.cols), col: index % plan.cols }));
    if (!best || pages.length < best.pages.length || (pages.length === best.pages.length && laid.packing.height < best.height)) {
      best = { plan, items: laid.items, pages, height: laid.packing.height };
    }
  }
  const { plan, items, pages } = best!;
  return { items, info: null, width: plan.cols * plan.stepX + OVERLAP, height: plan.rows * plan.stepY + OVERLAP, sheets: 1, plan, pages };
}

/** The sizes drawn: the ones asked, else the one size that the pieces of a design have now (none: []). */
export function sizeLabels(pattern: Pattern): string[] {
  if (pattern.sizes.length > 0) return pattern.sizes;
  const sizes = new Set<string>();
  for (const piece of pattern.pieces) for (const variant of piece.variants) if (variant.size) sizes.add(variant.size);
  return [...sizes];
}

export type { PatternVariant };
