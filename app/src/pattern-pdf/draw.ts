// What the pattern PDF draws (v2 ticket 09): a piece at each size, the instructions with the test
// square, the legend, the page map, and the marks round each page. All mm, y down.

import type { MessageValues } from '@toile/ui';
import type { MessageKey } from '../i18n/i18n.svelte.js';
import type { Pattern, PatternPiece, PatternVariant } from '../generated/toile_web.js';
import { foldDegrees } from '../pattern/fold-degrees.js';
import { Content } from './content.js';
import type { PdfFont } from './font.js';
import { MARGIN, OVERLAP, type Arrangement, type TilePlan } from './layout.js';

export type PdfKey = Extract<MessageKey, `pdf.${string}`>;
/** The text of a key in the language in use. */
export type Translate = (key: PdfKey, values?: MessageValues) => string;

/** What every drawing function needs. */
export interface Job {
  pattern: Pattern;
  name: string;
  font: PdfFont;
  tr: Translate;
  /** The paper's name for the instructions ("A4"). */
  paperName: string;
  /** The sizes drawn (empty: one size, or none). */
  sizes: string[];
}

/** The side of the test square, mm: printed at 100 % it measures this much. */
export const TEST_SQUARE = 50;

const CUT_WIDTH = 0.45;
const STITCH_WIDTH = 0.2;
const LINE_GRAY = 0.35;
/** The dashes of a fold: toward the right side of the cloth dashed, toward the wrong side dash-dot-dot. */
const FOLD_RIGHT_DASH = [6, 3];
const FOLD_WRONG_DASH = [6, 2, 1, 2, 1, 2];
const FOLD_ANGLE_WIDTH = 0.3;
/** The dashes of the sizes, from the smallest: solid, dashed, dotted, dash-dot, long dash, dash-dot-dot. */
const SIZE_DASHES: readonly (readonly number[])[] = [[], [4, 1.8], [0.5, 1.7], [6, 1.6, 0.5, 1.6], [9, 2.4], [2.6, 1.6, 0.5, 1.6, 0.5, 1.6]];
/** The stitching line of a piece with one size. */
const STITCH_DASH = [2.5, 1.5];

export function sizeDash(index: number): readonly number[] {
  return SIZE_DASHES[index % SIZE_DASHES.length];
}

/** The name of a piece; a pair has both names ("Left sleeve / Right sleeve"). */
export function pieceTitle(piece: PatternPiece): string {
  return piece.names.length > 1 ? piece.names.join(' / ') : piece.name;
}

/** The label of how many to cut: "Cut 2", "Cut 1 on the fold", "Cut 2, one turned over". */
export function cutLabel(job: Job, piece: PatternPiece): string {
  const values = { count: piece.cut };
  if (piece.onFold) return job.tr('pdf.cutFold', values);
  if (piece.mirrored && piece.cut > 2) return job.tr('pdf.cutPairs', values);
  return piece.mirrored && piece.cut > 1 ? job.tr('pdf.cutMirrored', values) : job.tr('pdf.cut', values);
}

// --- one piece ------------------------------------------------------------------------------

/** The words on a fold line: its angle and the side it folds toward. */
export function foldWords(job: Job, angle: number): string {
  return job.tr(angle > 0 ? 'pdf.foldRight' : 'pdf.foldWrong', { angle: foldDegrees(angle) });
}

/** The point half way along a polyline and the direction of the line there, degrees. */
function halfWay(points: ArrayLike<number>): { x: number; y: number; angle: number } {
  const lengths: number[] = [];
  for (let i = 0; i + 3 < points.length; i += 2) lengths.push(Math.hypot(points[i + 2] - points[i], points[i + 3] - points[i + 1]));
  let left = lengths.reduce((sum, length) => sum + length, 0) / 2;
  let i = 0;
  while (i < lengths.length - 1 && left > lengths[i]) left -= lengths[i++];
  const [x0, y0, x1, y1] = [points[2 * i], points[2 * i + 1], points[2 * i + 2], points[2 * i + 3]];
  const t = lengths[i] > 0 ? left / lengths[i] : 0;
  return { x: x0 + (x1 - x0) * t, y: y0 + (y1 - y0) * t, angle: (Math.atan2(y1 - y0, x1 - x0) * 180) / Math.PI };
}

/** The words of a fold along its line, just above it, reading left to right (or bottom to top). */
function labelFold(c: Content, job: Job, points: ArrayLike<number>, angle: number, dx: number, dy: number): void {
  const middle = halfWay(points);
  let turn = middle.angle;
  if (turn > 90 || turn <= -90) turn += turn > 0 ? -180 : 180;
  const [upX, upY] = [Math.sin((turn * Math.PI) / 180), -Math.cos((turn * Math.PI) / 180)];
  c.text(job.font, foldWords(job, angle), middle.x + dx + upX * 1.2, middle.y + dy + upY * 1.2, 3, { angle: turn, align: 'center' });
}

/** An elastic's line: long dashes and dots (v2 ticket 37). */
const ELASTIC_DASH = [4, 1, 0.5, 1];

/** "Elastic 85 %: cut 58.2 cm" beside the middle of the edge, under it (a fold's words are over). */
function labelElastic(c: Content, job: Job, piece: PatternPiece, i: number, dx: number, dy: number): void {
  const elastic = piece.variants[0].elastics![i];
  const lengths = piece.variants.map((variant) => {
    const cm = job.number((variant.elastics?.[i]?.length ?? 0) / 10, 1);
    return piece.variants.length > 1 ? `${variant.size} ${cm}` : cm;
  });
  const text = job.tr('pdf.elastic', { percent: job.number(elastic.ratio * 100, 0), lengths: lengths.join(' · ') });
  const middle = halfWay(elastic.points);
  let turn = middle.angle;
  if (turn > 90 || turn <= -90) turn += turn > 0 ? -180 : 180;
  const [upX, upY] = [Math.sin((turn * Math.PI) / 180), -Math.cos((turn * Math.PI) / 180)];
  c.text(job.font, text, middle.x + dx - upX * 4, middle.y + dy - upY * 4, 3, { angle: turn, align: 'center' });
}

/** True if the point is on the line through the fold segment (to 0.02 mm). */
function onLine(fold: readonly number[], x: number, y: number): boolean {
  const [x0, y0, x1, y1] = fold;
  const length = Math.hypot(x1 - x0, y1 - y0);
  return length > 0 && Math.abs(((x - x0) * (y1 - y0) - (y - y0) * (x1 - x0)) / length) < 0.02;
}

/** Strokes a closed outline. An edge along the fold line is not an edge of the cloth, so it is left out. */
function strokeOutline(c: Content, points: ArrayLike<number>, fold: readonly number[] | null, dx: number, dy: number): void {
  const n = points.length / 2;
  if (!fold) {
    c.polyline(points, true, dx, dy);
    return;
  }
  const along = (i: number) => onLine(fold, points[2 * i], points[2 * i + 1]) && onLine(fold, points[2 * ((i + 1) % n)], points[2 * ((i + 1) % n) + 1]);
  // Start just after an edge on the fold, so that no run goes round the start.
  let start = -1;
  for (let i = 0; i < n; i++) if (along(i)) start = (i + 1) % n;
  if (start < 0) {
    c.polyline(points, true, dx, dy);
    return;
  }
  let run: number[] = [];
  for (let step = 0; step < n; step++) {
    const i = (start + step) % n;
    run.push(points[2 * i], points[2 * i + 1]);
    // An edge on the fold ends the run at its start point; the next run starts at its end point.
    if (along(i)) {
      if (run.length >= 4) c.polyline(run, false, dx, dy);
      run = [];
    }
  }
}

/** The middle of the area of a closed polyline (the mean of its points where it has no area). */
function centroid(points: ArrayLike<number>): [number, number] {
  const n = points.length / 2;
  let [area, cx, cy] = [0, 0, 0];
  for (let i = 0; i < n; i++) {
    const [x0, y0, x1, y1] = [points[2 * i], points[2 * i + 1], points[2 * ((i + 1) % n)], points[2 * ((i + 1) % n) + 1]];
    const cross = x0 * y1 - x1 * y0;
    area += cross;
    cx += (x0 + x1) * cross;
    cy += (y0 + y1) * cross;
  }
  if (Math.abs(area) < 1e-9) {
    let [sx, sy] = [0, 0];
    for (let i = 0; i < n; i++) [sx, sy] = [sx + points[2 * i], sy + points[2 * i + 1]];
    return [sx / Math.max(n, 1), sy / Math.max(n, 1)];
  }
  return [cx / (3 * area), cy / (3 * area)];
}

/** The largest x where a closed polyline crosses the horizontal line `y`, or null. */
function rightCrossing(points: ArrayLike<number>, y: number): number | null {
  const n = points.length / 2;
  let best: number | null = null;
  for (let i = 0; i < n; i++) {
    const [x0, y0, x1, y1] = [points[2 * i], points[2 * i + 1], points[2 * ((i + 1) % n)], points[2 * ((i + 1) % n) + 1]];
    if ((y0 <= y && y1 > y) || (y1 <= y && y0 > y)) {
      const x = x0 + ((y - y0) / (y1 - y0)) * (x1 - x0);
      if (best === null || x > best) best = x;
    }
  }
  return best;
}

function arrow(c: Content, x0: number, y0: number, x1: number, y1: number, both = true): void {
  const angle = (Math.atan2(y1 - y0, x1 - x0) * 180) / Math.PI;
  c.line(x0, y0, x1, y1);
  c.arrowhead(x1, y1, angle);
  if (both) c.arrowhead(x0, y0, angle + 180);
}

/** The "place on the fold" mark: a bracket with arrows to the fold line, and the words in it. */
function drawFold(c: Content, job: Job, variant: PatternVariant, dx: number, dy: number): void {
  if (!variant.fold) return;
  const [x0, y0, x1, y1] = [variant.fold[0] + dx, variant.fold[1] + dy, variant.fold[2] + dx, variant.fold[3] + dy];
  const length = Math.hypot(x1 - x0, y1 - y0);
  c.style(0.25, 0.2, [10, 2, 1, 2]).line(x0, y0, x1, y1);
  // A short fold (a collar) has its line only: the bracket and its words do not fit.
  if (length < 60) return;
  const [ux, uy] = [(x1 - x0) / length, (y1 - y0) / length];
  // The unit normal that points into the piece.
  let [nx, ny] = [-uy, ux];
  const [cx, cy] = centroid(variant.stitch);
  if ((cx + dx - x0) * nx + (cy + dy - y0) * ny < 0) [nx, ny] = [-nx, -ny];
  const depth = 14;
  const [a, b] = [0.2, 0.8].map((f) => [x0 + ux * length * f, y0 + uy * length * f]);
  const text = job.tr('pdf.onFold');
  const size = 3;
  const width = job.font.width(text, size);
  // The words read from the bottom up (or left to right) along the bracket.
  let angle = (Math.atan2(uy, ux) * 180) / Math.PI;
  if (angle > 90 || angle <= -90) angle += angle > 0 ? -180 : 180;
  const [mx, my] = [(a[0] + b[0]) / 2 + nx * depth, (a[1] + b[1]) / 2 + ny * depth];
  const [tx, ty] = [Math.cos((angle * Math.PI) / 180), Math.sin((angle * Math.PI) / 180)];
  const gap = width / 2 + 2;
  c.style(0.3, 0, []);
  c.line(a[0] + nx * depth, a[1] + ny * depth, mx - tx * gap, my - ty * gap);
  c.line(mx + tx * gap, my + ty * gap, b[0] + nx * depth, b[1] + ny * depth);
  arrow(c, a[0] + nx * depth, a[1] + ny * depth, a[0], a[1], false);
  arrow(c, b[0] + nx * depth, b[1] + ny * depth, b[0], b[1], false);
  // The text sits on the line, its middle on it.
  const [upx, upy] = [Math.sin((angle * Math.PI) / 180), -Math.cos((angle * Math.PI) / 180)];
  c.text(job.font, text, mx - upx * size * 0.35, my - upy * size * 0.35, size, { angle, align: 'center' });
}

/** The place of a button (and of its buttonhole on the other side): a circle of its size with a cross. */
function drawButtons(c: Content, variant: Pick<PatternVariant, 'buttons'>, dx: number, dy: number): void {
  c.style(0.2, 0, []);
  for (const [x, y, size] of variant.buttons) {
    const r = size / 2;
    const ring = Array.from({ length: 24 }, (_, i) => (i / 24) * 2 * Math.PI).flatMap((a) => [x + r * Math.cos(a), y + r * Math.sin(a)]);
    c.polyline(ring, true, dx, dy);
    const k = r + 1.5;
    c.line(x - k + dx, y + dy, x + k + dx, y + dy);
    c.line(x + dx, y - k + dy, x + dx, y + k + dy);
  }
}

/** One piece at every size, with its marks and labels, at (dx, dy). */
export function drawPiece(c: Content, job: Job, piece: PatternPiece, dx: number, dy: number): void {
  const many = piece.variants.length > 1;
  piece.variants.forEach((variant, index) => {
    const dash = many ? sizeDash(index) : [];
    const fold = variant.fold;
    c.save();
    c.raw('0 j 0 J');
    if (variant.cutting) {
      c.style(STITCH_WIDTH, LINE_GRAY, many ? dash : STITCH_DASH);
      strokeOutline(c, variant.stitch, fold, dx, dy);
      c.style(CUT_WIDTH, 0, dash);
      strokeOutline(c, variant.cutting, fold, dx, dy);
    } else {
      c.style(CUT_WIDTH, 0, dash);
      strokeOutline(c, variant.stitch, fold, dx, dy);
    }
    c.style(STITCH_WIDTH, LINE_GRAY, [1, 1.2]);
    for (const line of variant.lines) c.polyline(line, false, dx, dy);
    for (const fold of variant.folds) {
      c.style(FOLD_ANGLE_WIDTH, 0.2, fold.angle > 0 ? FOLD_RIGHT_DASH : FOLD_WRONG_DASH);
      c.polyline(fold.points, false, dx, dy);
      // The words once, on the smallest size.
      if (index === 0) labelFold(c, job, fold.points, fold.angle, dx, dy);
    }
    (variant.elastics ?? []).forEach((elastic, i) => {
      c.style(FOLD_ANGLE_WIDTH, 0.3, ELASTIC_DASH);
      c.polyline(elastic.points, false, dx, dy);
      // The words once, on the smallest size, with the length for each size.
      if (index === 0) labelElastic(c, job, piece, i, dx, dy);
    });
    c.style(0.35, 0, []);
    for (const [x, y, nx, ny, length] of variant.notches) {
      // (nx, ny) points into the piece: a positive length goes out of it to the cutting line, a
      // negative one (no seam allowance) is a tick into the piece.
      c.line(x + dx, y + dy, x - nx * length + dx, y - ny * length + dy);
    }
    // The grainline and the fold mark are drawn once, on the smallest size (the others have them
    // in the same place, or nearly).
    if (index === 0) {
      c.style(0.3, 0, []);
      const [g0, g1, g2, g3] = variant.grain;
      arrow(c, g0 + dx, g1 + dy, g2 + dx, g3 + dy);
      drawFold(c, job, variant, dx, dy);
    }
    drawButtons(c, variant, dx, dy);
    c.restore();
  });
  drawLabels(c, job, piece, dx, dy);
}

/** The piece's name and how many to cut, in the middle of its smallest size; the size tags on the right edge of each size. */
function drawLabels(c: Content, job: Job, piece: PatternPiece, dx: number, dy: number): void {
  const first = piece.variants[0];
  const [cx, cy] = centroid(first.stitch);
  const lines: [string, number, boolean][] = [
    [pieceTitle(piece), 4.2, true],
    [cutLabel(job, piece), 3.2, false],
  ];
  const width = Math.max(...lines.map(([text, size]) => job.font.width(text, size)));
  const height = lines.reduce((sum, [, size]) => sum + size * 1.5, 0);
  c.save().gray(1);
  c.rect(cx + dx - width / 2 - 1.5, cy + dy - height / 2 - 0.5, width + 3, height + 1, 'f');
  c.restore();
  let y = cy + dy - height / 2;
  for (const [text, size, bold] of lines) {
    y += size * 1.1;
    c.text(job.font, text, cx + dx, y, size, { align: 'center', bold });
    y += size * 0.4;
  }
  if (piece.variants.length < 2) return;
  // The size tags: on the line of each size, where it crosses a level a little below the middle.
  const outer = piece.variants[piece.variants.length - 1].cutting ?? piece.variants[piece.variants.length - 1].stitch;
  let [low, high] = [Infinity, -Infinity];
  for (let i = 1; i < outer.length; i += 2) [low, high] = [Math.min(low, outer[i]), Math.max(high, outer[i])];
  const level = low + (high - low) * 0.62;
  piece.variants.forEach((variant, index) => {
    const line = variant.cutting ?? variant.stitch;
    const x = rightCrossing(line, level);
    if (x === null || !variant.size) return;
    const size = 3;
    const tag = variant.size;
    const w = job.font.width(tag, size) + 1.6;
    c.save().gray(1);
    c.rect(x + dx - w / 2, level + dy - size * 0.62, w, size * 1.25, 'f');
    c.restore();
    c.text(job.font, tag, x + dx, level + dy + size * 0.35, size, { align: 'center', bold: true });
    void index;
  });
}

// --- the instructions -------------------------------------------------------------------------

/** Breaks a text into lines no wider than `width`. */
export function wrap(font: PdfFont, text: string, size: number, width: number): string[] {
  const lines: string[] = [];
  let line = '';
  for (const word of text.split(/\s+/).filter(Boolean)) {
    const next = line ? `${line} ${word}` : word;
    if (line && font.width(next, size) > width) {
      lines.push(line);
      line = word;
    } else line = next;
  }
  if (line) lines.push(line);
  return lines;
}

function paragraph(c: Content, job: Job, text: string, x: number, y: number, width: number, size: number, options: { bold?: boolean } = {}): number {
  for (const line of wrap(job.font, text, size, width)) {
    y += size * 1.3;
    c.text(job.font, line, x, y, size, options);
  }
  return y;
}

/** The test square: 50 × 50 mm, with ticks every 10 mm. */
export function drawTestSquare(c: Content, job: Job, x: number, y: number): void {
  c.save().style(0.3, 0, []);
  c.rect(x, y, TEST_SQUARE, TEST_SQUARE, 'S');
  c.style(0.15, 0.4, []);
  for (let k = 10; k < TEST_SQUARE; k += 10) {
    c.line(x + k, y, x + k, y + 2.5).line(x + k, y + TEST_SQUARE, x + k, y + TEST_SQUARE - 2.5);
    c.line(x, y + k, x + 2.5, y + k).line(x + TEST_SQUARE, y + k, x + TEST_SQUARE - 2.5, y + k);
  }
  c.restore();
  c.text(job.font, '5 cm', x + TEST_SQUARE / 2, y + TEST_SQUARE / 2 + 1.5, 4.5, { align: 'center' });
}

/** The page map: the sheet cut into pages, each page with its number, the empty ones grey, the pieces small on it. */
function drawPageMap(c: Content, job: Job, plan: TilePlan, arrangement: Arrangement, pattern: Pattern, x: number, y: number, maxWidth: number, maxHeight: number): number {
  const [sheetWidth, sheetHeight] = [plan.cols * plan.stepX, plan.rows * plan.stepY];
  const k = Math.min(maxWidth / sheetWidth, maxHeight / sheetHeight, 0.4);
  const [cellW, cellH] = [plan.stepX * k, plan.stepY * k];
  const numbers = new Map(arrangement.pages.map((page, i) => [page.row * plan.cols + page.col, i + 1]));
  c.save();
  for (let row = 0; row < plan.rows; row++) {
    for (let col = 0; col < plan.cols; col++) {
      const number = numbers.get(row * plan.cols + col);
      c.style(0.2, 0.2, []);
      c.gray(0.2, number ? 1 : 0.9);
      c.rect(x + col * cellW, y + row * cellH, cellW, cellH, 'B');
    }
  }
  c.style(0.15, 0.35, []);
  pattern.pieces.forEach((piece, i) => {
    const { dx, dy } = arrangement.items[i];
    const last = piece.variants[piece.variants.length - 1];
    const line = last.cutting ?? last.stitch;
    const scaled = new Array<number>(line.length);
    for (let j = 0; j < line.length; j += 2) {
      scaled[j] = x + (line[j] + dx) * k;
      scaled[j + 1] = y + (line[j + 1] + dy) * k;
    }
    c.polyline(scaled, true);
  });
  const size = Math.max(2.5, Math.min(cellW, cellH) / 3);
  for (const [index, number] of numbers) {
    const [row, col] = [Math.floor(index / plan.cols), index % plan.cols];
    c.text(job.font, String(number), x + (col + 0.5) * cellW, y + (row + 0.5) * cellH + size * 0.35, size, { align: 'center', bold: true, gray: 0.15 });
  }
  c.restore();
  return y + sheetHeight * k;
}

/**
 * The instructions block at (x, y), `width` wide: the title, the print instruction, the test
 * square, the page map (a tiled pattern), the legend and the list of pieces. Gives the y below it.
 */
export function drawInfo(
  c: Content,
  job: Job,
  x: number,
  y: number,
  width: number,
  map: { arrangement: Arrangement; plan: TilePlan; bottom: number } | null,
): number {
  const { font, tr } = job;
  const buttons = job.pattern.pieces.some((p) => p.variants.some((v) => v.buttons.length > 0));
  const folds = job.pattern.pieces.flatMap((p) => p.variants.flatMap((v) => v.folds));
  const toRight = folds.some((fold) => fold.angle > 0);
  const toWrong = folds.some((fold) => fold.angle < 0);
  y = paragraph(c, job, job.name, x, y, width, 7, { bold: true });
  const sizes = job.sizes.length > 0 ? job.sizes.join(' · ') : '';
  const subtitle = [tr('pdf.title'), sizes ? tr('pdf.sizes', { sizes }) : '', tr('pdf.paper', { paper: job.paperName })].filter(Boolean).join('  ·  ');
  y = paragraph(c, job, subtitle, x, y + 1, width, 3.6);
  y = paragraph(c, job, tr('pdf.print'), x, y + 3, width, 3.6, { bold: true });
  // The test square, with its words beside it.
  y += 6;
  drawTestSquare(c, job, x, y);
  paragraph(c, job, tr('pdf.testSquare'), x + TEST_SQUARE + 8, y - 1, width - TEST_SQUARE - 8, 3.4);
  y += TEST_SQUARE + 8;
  if (map) {
    const rows = (job.sizes.length > 1 ? job.sizes.length + 1 : 2) + 4 + [buttons, toRight, toWrong].filter(Boolean).length;
    const below = Math.max(rows + 1, job.pattern.pieces.length + 2) * 6 + 8;
    const maxHeight = map.bottom - y - 22 - below;
    y = paragraph(c, job, tr('pdf.pageMap'), x, y, width, 4.4, { bold: true });
    y = paragraph(c, job, tr('pdf.pageMapHelp', { count: map.arrangement.pages.length }), x, y, width, 3.4);
    y = drawPageMap(c, job, map.plan, map.arrangement, job.pattern, x, y + 3, width, maxHeight) + 6;
  }
  // The legend (left) and the pieces (right).
  const half = (width - 8) / 2;
  const top = y;
  y = paragraph(c, job, tr('pdf.legend'), x, y, half, 4.4, { bold: true }) + 2;
  const row = (draw: () => void, label: string) => {
    c.save();
    draw();
    c.restore();
    c.text(font, label, x + 24, y + 3.6, 3.3);
    y += 6;
  };
  const sample = (dash: readonly number[], width: number, gray: number) => () => c.style(width, gray, dash).line(x, y + 2.4, x + 20, y + 2.4);
  if (job.sizes.length > 1) {
    job.sizes.forEach((size, i) => row(sample(sizeDash(i), CUT_WIDTH, 0), `${tr('pdf.cuttingLine')}, ${tr('pdf.size', { size })}`));
    row(sample(sizeDash(0), STITCH_WIDTH, LINE_GRAY), tr('pdf.stitchingLineSizes'));
  } else {
    row(sample([], CUT_WIDTH, 0), tr('pdf.cuttingLine'));
    row(sample(STITCH_DASH, STITCH_WIDTH, LINE_GRAY), tr('pdf.stitchingLine'));
  }
  row(() => arrow(c, x, y + 2.4, x + 20, y + 2.4), tr('pdf.grain'));
  row(sample([10, 2, 1, 2], 0.25, 0.2), tr('pdf.foldLine'));
  row(() => c.style(0.35, 0, []).line(x + 10, y, x + 10, y + 4.5), tr('pdf.notch'));
  if (buttons) {
    row(() => drawButtons(c, { buttons: [[x + 10, y + 2.4, 3]] }, 0, 0), tr('pdf.button'));
  }
  row(sample([1, 1.2], STITCH_WIDTH, LINE_GRAY), tr('pdf.innerLine'));
  if (toRight) row(sample(FOLD_RIGHT_DASH, FOLD_ANGLE_WIDTH, 0.2), tr('pdf.foldToRight'));
  if (toWrong) row(sample(FOLD_WRONG_DASH, FOLD_ANGLE_WIDTH, 0.2), tr('pdf.foldToWrong'));
  let right = paragraph(c, job, tr('pdf.pieces'), x + half + 8, top, half, 4.4, { bold: true }) + 2;
  for (const piece of job.pattern.pieces) {
    right = paragraph(c, job, `${pieceTitle(piece)}: ${cutLabel(job, piece)}`, x + half + 8, right, half, 3.3);
  }
  return Math.max(y, right) + 2;
}

// --- the marks round a page ---------------------------------------------------------------

/**
 * What a page of a tiled pattern has besides its part of the sheet: crosses where the pages meet
 * (the corners of the strips that two pages both show), the number of the neighbour on each edge,
 * and the page's own number and place.
 */
export function drawPageMarks(
  c: Content,
  job: Job,
  plan: TilePlan,
  arrangement: Arrangement,
  index: number,
): void {
  const { font, tr } = job;
  const page = arrangement.pages[index];
  const number = (row: number, col: number) => {
    const at = arrangement.pages.findIndex((p) => p.row === row && p.col === col);
    return at < 0 ? null : at + 1;
  };
  const [left, right, up, down] = [number(page.row, page.col - 1), number(page.row, page.col + 1), number(page.row - 1, page.col), number(page.row + 1, page.col)];
  // The lines where pages meet, in page coordinates: this page's edges, and the edges of the neighbours' windows.
  const xs = [MARGIN, MARGIN + plan.windowWidth];
  const ys = [MARGIN, MARGIN + plan.windowHeight];
  if (page.col > 0) xs.push(MARGIN + OVERLAP);
  if (page.col < plan.cols - 1) xs.push(MARGIN + plan.stepX);
  if (page.row > 0) ys.push(MARGIN + OVERLAP);
  if (page.row < plan.rows - 1) ys.push(MARGIN + plan.stepY);
  c.save().style(0.25, 0, []);
  const arm = 3.5;
  for (const x of xs) for (const y of ys) c.line(x - arm, y, x + arm, y).line(x, y - arm, x, y + arm);
  c.restore();
  const size = 3.2;
  const [cx, cy] = [MARGIN + plan.windowWidth / 2, MARGIN + plan.windowHeight / 2];
  const edge = (n: number | null, x: number, y: number, angle: number) => {
    if (n === null) return;
    c.save().gray(0).arrowhead(x, y, angle, 3.2, 1.3).restore();
    const [tx, ty] = [x - Math.cos((angle * Math.PI) / 180) * 5, y - Math.sin((angle * Math.PI) / 180) * 5];
    c.text(font, String(n), tx - (Math.abs(Math.cos((angle * Math.PI) / 180)) > 0.5 ? Math.cos((angle * Math.PI) / 180) * 2 : 0), ty + size * 0.35, size, { align: 'center', bold: true });
  };
  edge(left, MARGIN + 0.5, cy, 180);
  edge(right, MARGIN + plan.windowWidth - 0.5, cy, 0);
  edge(up, cx, MARGIN + 0.5, -90);
  edge(down, cx, MARGIN + plan.windowHeight - 0.5, 90);
  const total = arrangement.pages.length;
  const top = MARGIN - 4.8;
  c.text(font, tr('pdf.page', { n: index + 1, count: total }), MARGIN, top, 3.6, { bold: true });
  c.text(font, job.name, plan.paper.width / 2, top, 3.2, { align: 'center' });
  c.text(font, tr('pdf.pageAt', { row: page.row + 1, column: page.col + 1 }), plan.paper.width - MARGIN, top, 3.2, { align: 'right' });
  const sizes = job.sizes.length > 0 ? `${tr('pdf.sizes', { sizes: job.sizes.join(' · ') })}  ·  ` : '';
  c.text(font, `${sizes}${tr('pdf.printHint')}`, MARGIN, plan.paper.height - MARGIN + 6.5, 3, { gray: 0.3 });
}
