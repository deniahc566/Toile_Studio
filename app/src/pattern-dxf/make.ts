// The pattern as a DXF file for other pattern software (v2 ticket 31): DXF-AAMA (ANSI/AAMA-292)
// or ASTM D6673, R12 ASCII, in mm, y up. The page loads this code only when the user exports.
// The README has the layer table and what could not be checked against the standards' texts.
//
// One block for each piece and size, inserted at (0, 0) with its place in its own coordinates
// (the sizes of one piece at the same place). The texts "Key: value" are what the reading software
// takes its names, sizes and counts from, so they are English in every language of the app.

import type { Pattern, PatternPiece, PatternVariant } from '../generated/toile_web.js';
import { addOnLine, halfWay, mirrorFirst, points, turnAndCurvePoints, type Point } from './geometry.js';
import { asciiText, blockName } from './text.js';

export type DxfFlavor = 'aama' | 'astm';

export interface DxfOptions {
  pattern: Pattern;
  flavor: DxfFlavor;
  /** The name of the project: the style name. */
  name: string;
  /** The size the pattern was drafted in, or null (a body's measurements, or no design). */
  sampleSize: string | null;
  /** The name of the fabric of a piece, or null. */
  material: (piece: PatternPiece) => string | null;
  date?: Date;
}

/** ASTM D6673 layer numbers, the ones written here. */
export const LAYER = {
  boundary: '1',
  turn: '2',
  curve: '3',
  notch: '4',
  mirror: '6',
  grain: '7',
  internal: '8',
  drill: '13',
  sew: '14',
  note: '15',
  /** ASTM's quality validation curves: copies of the lines of layers 1, 8 and 14. */
  checkBoundary: '84',
  checkInternal: '85',
  checkSew: '87',
} as const;

/** The depth of a slit notch, mm: at most half of its seam allowance. */
const NOTCH_DEPTH = 5;
const TEXT_HEIGHT = 5;
const LINE_STEP = 1.6 * TEXT_HEIGHT;
/** The room between two pieces in the file, and the widest row of pieces, mm. */
const GAP = 50;
const ROW = 2000;

/** The DXF's pairs of lines: a group code, then its value. */
class Dxf {
  readonly lines: string[] = [];
  pair(code: number, value: string | number): void {
    this.lines.push(String(code), typeof value === 'number' ? value.toFixed(4) : value);
  }
  flag(code: number, value: number): void {
    this.lines.push(String(code), String(value));
  }
  entity(type: string, layer: string): void {
    this.pair(0, type);
    this.pair(8, layer);
  }
  at(p: Point, code = 10, z = 0): void {
    this.pair(code, p[0]);
    this.pair(code + 10, p[1]);
    this.pair(code + 20, z);
  }
  text(at: Point, value: string, layer: string = LAYER.boundary): void {
    this.entity('TEXT', layer);
    this.at(at);
    this.pair(40, TEXT_HEIGHT);
    this.pair(1, asciiText(value));
  }
  polyline(layer: string, line: readonly Point[], closed: boolean): void {
    this.entity('POLYLINE', layer);
    this.flag(66, 1);
    this.at([0, 0]);
    this.flag(70, closed ? 1 : 0);
    for (const p of line) {
      this.entity('VERTEX', layer);
      this.at(p);
    }
    this.entity('SEQEND', layer);
  }
  line(layer: string, a: Point, b: Point): void {
    this.entity('LINE', layer);
    this.at(a);
    this.at(b, 11);
  }
  point(layer: string, p: Point): void {
    this.entity('POINT', layer);
    this.at(p);
  }
  marks(line: readonly Point[], closed: boolean): void {
    const { turn, curve } = turnAndCurvePoints(line, closed);
    for (const p of turn) this.point(LAYER.turn, p);
    for (const p of curve) this.point(LAYER.curve, p);
  }
}

/** A variant's lines, y up, before the piece has its place in the file. */
interface Shape {
  boundary: Point[];
  /** Null: no seam allowance (the boundary is the sew line). Open for a piece on a fold. */
  sew: Point[] | null;
  mirror: [Point, Point] | null;
  grain: [Point, Point];
  notches: { at: Point; angle: number; depth: number }[];
  internal: Point[][];
  folds: { line: Point[]; angle: number }[];
  buttons: { at: Point; diameter: number }[];
  elastics: { at: Point; text: string }[];
}

function shapeOf(v: PatternVariant): Shape {
  const stitch = points(v.stitch, true);
  let boundary = v.cutting ? points(v.cutting, true) : [...stitch];
  let sew = v.cutting ? stitch : null;
  let mirror: Shape['mirror'] = null;
  if (v.fold) {
    const [a, b] = [[v.fold[0], -v.fold[1]] as Point, [v.fold[2], -v.fold[3]] as Point];
    boundary = mirrorFirst(boundary, a, b);
    mirror = [boundary[0], boundary[1]];
    // The sew line stops at the fold: the fold is not sewn.
    if (sew) {
      const ring = mirrorFirst(sew, a, b);
      sew = [...ring.slice(1), ring[0]];
    }
  }
  const notches = v.notches.map(([x, y, nx, ny, length]) => {
    // On the cutting line: out of the piece from the stitching line by the seam allowance.
    const out = Math.max(length, 0);
    const at = addOnLine(boundary, [x - nx * out, -(y - ny * out)], mirror !== null);
    const depth = out > 0 ? Math.min(NOTCH_DEPTH, out / 2) : NOTCH_DEPTH;
    // Into the piece, degrees counter-clockwise from +x.
    const angle = ((Math.atan2(-ny, nx) * 180) / Math.PI + 360) % 360;
    return { at, angle, depth };
  });
  return {
    boundary,
    sew,
    mirror,
    grain: [
      [v.grain[0], -v.grain[1]],
      [v.grain[2], -v.grain[3]],
    ],
    notches,
    internal: v.lines.map((line) => points(line, false)).filter((line) => line.length > 1),
    folds: v.folds.map((fold) => ({ line: points(fold.points, false), angle: fold.angle })).filter((fold) => fold.line.length > 1),
    buttons: v.buttons.map(([x, y, diameter]) => ({ at: [x, -y], diameter })),
    // At the middle of the edge; the program's own length in cm.
    elastics: (v.elastics ?? []).map((elastic) => {
      const middle = halfWay(elastic.points);
      return { at: [middle.x, -middle.y] as Point, text: `ELASTIC ${Math.round(elastic.ratio * 100)}%, CUT ${(elastic.length / 10).toFixed(1)} CM` };
    }),
  };
}

/** How far to move each piece (all its sizes together) so that the pieces do not overlap. */
function places(pieces: readonly Shape[][]): Point[] {
  let [x, top, rowHeight] = [0, 0, 0];
  return pieces.map((shapes) => {
    const all = shapes.flatMap((s) => s.boundary);
    const xs = all.map((p) => p[0]);
    const ys = all.map((p) => p[1]);
    const [minX, maxX] = [Math.min(...xs), Math.max(...xs)];
    const [minY, maxY] = [Math.min(...ys), Math.max(...ys)];
    if (x > 0 && x + maxX - minX > ROW) {
      [x, top, rowHeight] = [0, top + rowHeight + GAP, 0];
    }
    const move: Point = [x - minX, -top - maxY];
    x += maxX - minX + GAP;
    rowHeight = Math.max(rowHeight, maxY - minY);
    return move;
  });
}

function move(shape: Shape, [dx, dy]: Point): void {
  // A point can be in two lists (a notch is a point of the boundary): move each object once.
  const all = new Set<Point>([
    ...shape.boundary,
    ...(shape.sew ?? []),
    ...(shape.mirror ?? []),
    ...shape.grain,
    ...shape.notches.map((n) => n.at),
    ...shape.internal.flat(),
    ...shape.folds.flatMap((f) => f.line),
    ...shape.buttons.map((b) => b.at),
    ...shape.elastics.map((e) => e.at),
  ]);
  for (const p of all) {
    p[0] += dx;
    p[1] += dy;
  }
}

/** The "Quantity:" of a piece: how many to cut; ASTM gives the drawn way and the turned way. */
function quantity(piece: PatternPiece, flavor: DxfFlavor): string {
  if (flavor === 'aama') return String(piece.cut);
  const turned = piece.mirrored ? Math.floor(piece.cut / 2) : 0;
  return `${piece.cut - turned},${turned}`;
}

function cutNote(piece: PatternPiece): string {
  if (piece.onFold) return `CUT ${piece.cut} ON THE FOLD`;
  if (!piece.mirrored || piece.cut < 2) return `CUT ${piece.cut}`;
  return piece.cut > 2 ? `CUT ${piece.cut}, HALF OF THEM TURNED OVER` : `CUT ${piece.cut}, ONE TURNED OVER`;
}

/** The interfacing of a piece (v2 ticket 27); the inner side of a strip is on the internal layer. */
function interfacingNotes(piece: PatternPiece): string[] {
  return [
    ...(piece.interfacing ? [`Annotation: INTERFACING ${piece.interfacing.toUpperCase()}`] : []),
    ...piece.strips.map((s) => `Annotation: INTERFACING ${Math.round(s.width)} MM ${s.weight.toUpperCase()}`),
  ];
}

function writeBlock(dxf: Dxf, name: string, shape: Shape, texts: string[], flavor: DxfFlavor): void {
  dxf.entity('BLOCK', '0');
  dxf.pair(2, name);
  dxf.flag(70, 0);
  dxf.at([0, 0]);
  dxf.pair(3, name);

  // The texts beside the grain line's middle, one under the other.
  const middle: Point = [(shape.grain[0][0] + shape.grain[1][0]) / 2, (shape.grain[0][1] + shape.grain[1][1]) / 2];
  texts.forEach((text, i) => dxf.text([middle[0] + TEXT_HEIGHT, middle[1] - i * LINE_STEP], text));

  dxf.polyline(LAYER.boundary, shape.boundary, true);
  if (flavor === 'astm') dxf.polyline(LAYER.checkBoundary, shape.boundary, true);
  dxf.marks(shape.boundary, true);
  if (shape.sew) {
    const closed = shape.mirror === null;
    dxf.polyline(LAYER.sew, shape.sew, closed);
    if (flavor === 'astm') dxf.polyline(LAYER.checkSew, shape.sew, closed);
    dxf.marks(shape.sew, closed);
  }
  for (const n of shape.notches) {
    // A slit notch: its depth is the point's z, its width (0) the thickness, then its direction.
    dxf.entity('POINT', LAYER.notch);
    dxf.at(n.at, 10, n.depth);
    dxf.pair(39, 0);
    dxf.pair(50, n.angle);
  }
  if (shape.mirror) dxf.line(LAYER.mirror, ...shape.mirror);
  dxf.line(LAYER.grain, ...shape.grain);
  for (const line of [...shape.internal, ...shape.folds.map((f) => f.line)]) {
    dxf.polyline(LAYER.internal, line, false);
    if (flavor === 'astm') dxf.polyline(LAYER.checkInternal, line, false);
    dxf.marks(line, false);
  }
  for (const elastic of shape.elastics) dxf.text(elastic.at, elastic.text, LAYER.note);
  for (const fold of shape.folds) {
    const [a, b] = [fold.line[0], fold.line[1]];
    const side = fold.angle > 0 ? 'RIGHT' : 'WRONG';
    const note = `FOLD ${Math.round(Math.abs(fold.angle))} DEG TO THE ${side} SIDE`;
    dxf.text([(a[0] + b[0]) / 2, (a[1] + b[1]) / 2], note, LAYER.note);
  }
  // Buttons and buttonholes: a drill hole marks the middle of each.
  for (const button of shape.buttons) dxf.point(LAYER.drill, button.at);

  dxf.entity('ENDBLK', '0');
}

/** The style's texts, at the origin's side, outside every block. */
function styleTexts(options: DxfOptions, date: Date): string[] {
  const two = (n: number) => String(n).padStart(2, '0');
  return [
    `Style Name: ${options.name}`,
    `Creation Date: ${two(date.getDate())}-${two(date.getMonth() + 1)}-${date.getFullYear()}`,
    `Creation Time: ${two(date.getHours())}:${two(date.getMinutes())}`,
    'Author: Toile',
    ...(options.sampleSize ? [`Sample Size: ${options.sampleSize}`] : []),
    'Units: METRIC',
    ...(options.flavor === 'astm' ? ['ASTM/D13Proposal 1 Version: D 6673-04'] : []),
  ];
}

/** The DXF file of a pattern: ASCII text. */
export function makePatternDxf(options: DxfOptions): string {
  const { pattern, flavor } = options;
  const shapes = pattern.pieces.map((piece) => piece.variants.map(shapeOf));
  places(shapes).forEach((by, i) => shapes[i].forEach((shape) => move(shape, by)));

  const taken = new Set<string>();
  const blocks = new Dxf();
  const names: string[] = [];
  pattern.pieces.forEach((piece, i) => {
    const title = piece.names.length > 1 ? piece.names.join(' / ') : piece.name;
    const material = options.material(piece);
    piece.variants.forEach((variant, k) => {
      const name = blockName(title, variant.size, taken);
      names.push(name);
      const texts = [
        `Piece Name: ${title}`,
        ...(variant.size ? [`Size: ${variant.size}`] : []),
        `Quantity: ${quantity(piece, flavor)}`,
        ...(material ? [`Material: ${material}`] : []),
        `Annotation: ${cutNote(piece)}`,
        ...interfacingNotes(piece),
        ...(variant.buttons.length > 0 ? [`Annotation: ${variant.buttons.length} BUTTON PLACES, ${variant.buttons[0][2]} MM`] : []),
      ];
      writeBlock(blocks, name, shapes[i][k], texts, flavor);
    });
  });

  const all = shapes.flat().flatMap((s) => s.boundary);
  const style = styleTexts(options, options.date ?? new Date());
  const textTop = Math.min(0, ...all.map((p) => p[1])) - GAP;
  const low: Point = [0, textTop - (style.length - 1) * LINE_STEP];
  const high: Point = [all.reduce((m, p) => Math.max(m, p[0]), 0), all.reduce((m, p) => Math.max(m, p[1]), 0)];

  const dxf = new Dxf();
  const section = (name: string) => {
    dxf.pair(0, 'SECTION');
    dxf.pair(2, name);
  };
  section('HEADER');
  dxf.pair(9, '$ACADVER');
  dxf.pair(1, 'AC1009');
  dxf.pair(9, '$INSBASE');
  dxf.at([0, 0]);
  dxf.pair(9, '$EXTMIN');
  dxf.at(low);
  dxf.pair(9, '$EXTMAX');
  dxf.at(high);
  // Millimetres, metric (later than R12; a reader that does not know them passes over them).
  dxf.pair(9, '$INSUNITS');
  dxf.flag(70, 4);
  dxf.pair(9, '$MEASUREMENT');
  dxf.flag(70, 1);
  dxf.pair(0, 'ENDSEC');
  section('BLOCKS');
  for (const line of blocks.lines) dxf.lines.push(line);
  dxf.pair(0, 'ENDSEC');
  section('ENTITIES');
  style.forEach((text, i) => dxf.text([0, textTop - i * LINE_STEP], text));
  for (const name of names) {
    dxf.entity('INSERT', LAYER.boundary);
    dxf.pair(2, name);
    dxf.at([0, 0]);
  }
  dxf.pair(0, 'ENDSEC');
  dxf.pair(0, 'EOF');
  return dxf.lines.join('\r\n') + '\r\n';
}

