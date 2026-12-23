// A flat of the engine (`FlatView`: paths with absolute M, L, C and Z, in cm) as PDF operators, and
// how large the front and the back are drawn (v2 ticket 13). Pure.
import { num } from '../pattern-pdf/pdf.js';
import type { FlatShape, FlatView } from '../generated/toile_web.js';

/** The line widths of a flat, mm on the page: the outline of the garment and what is inside it. */
export const LINE = { outline: 0.45, detail: 0.18 } as const;
/** The dashes of a stitching, mm. */
export const STITCH_DASH = [1, 0.7] as const;
/** The fills: the cloth and the cloth seen from inside (gray, 0 to 1). */
export const FILL = { paper: 1, inside: 0.87 } as const;

/** Where a view is on the page: a point of the flat (cm) is at (x + cm * scale, y + cm * scale) mm. */
export interface Place {
  x: number;
  y: number;
  scale: number;
}

export function at(place: Place, x: number, y: number): [number, number] {
  return [place.x + x * place.scale, place.y + y * place.scale];
}

/** The path `d` as PDF path operators (without a paint operator). */
export function pathOperators(d: string, place: Place): string {
  const out: string[] = [];
  for (const [, command, rest] of d.matchAll(/([MLCZ])([^MLCZ]*)/g)) {
    if (command === 'Z') {
      out.push('h');
      continue;
    }
    const values = rest.trim().split(/\s+/).map(Number);
    const points: string[] = [];
    for (let i = 0; i + 1 < values.length; i += 2) {
      const [x, y] = at(place, values[i], values[i + 1]);
      points.push(`${num(x)} ${num(y)}`);
    }
    const expected = command === 'C' ? 3 : 1;
    if (points.length !== expected) throw new Error(`Not a path of a flat: ${d}`);
    out.push(`${points.join(' ')} ${command === 'M' ? 'm' : command === 'L' ? 'l' : 'c'}`);
  }
  return out.join('\n');
}

/** One shape as PDF operators, in the page's mm. */
export function shapeOperators(shape: FlatShape, place: Place): string {
  const path = pathOperators(shape.d, place);
  const stroke = shape.stroke as keyof typeof LINE | null;
  const fill = shape.fill as keyof typeof FILL | null;
  const state: string[] = [];
  if (fill) state.push(`${num(FILL[fill])} g`);
  if (stroke) {
    const dash = shape.dash ? `[${STITCH_DASH.map(num).join(' ')}] 0 d` : '[] 0 d';
    state.push(`${num(LINE[stroke])} w 0 G ${dash} 1 J 1 j`);
  }
  const paint = fill && stroke ? 'B' : fill ? 'f' : 'S';
  return `q ${state.join(' ')}\n${path}\n${paint}\nQ`;
}

/**
 * The place of each view in a box of `width` × `height` mm at (x, y): side by side at one scale, on
 * one level (the views have the same axes, so the shoulders or the waists are level).
 */
export function placeViews(views: readonly Pick<FlatView, 'bounds'>[], x: number, y: number, width: number, height: number, gap = 6): Place[] {
  const cell = (width - gap * (views.length - 1)) / views.length;
  const top = Math.min(...views.map((v) => v.bounds[1]));
  const scale = Math.min(height / levelHeight(views), ...views.map(({ bounds: [x0, , x1] }) => cell / Math.max(x1 - x0, 1e-6)));
  return views.map(({ bounds: [x0, , x1] }, i) => {
    const left = x + i * (cell + gap) + (cell - (x1 - x0) * scale) / 2;
    return { x: left - x0 * scale, y: y - top * scale, scale };
  });
}

/** From the highest to the lowest point of all the views, in their axes. */
function levelHeight(views: readonly Pick<FlatView, 'bounds'>[]): number {
  return Math.max(Math.max(...views.map((v) => v.bounds[3])) - Math.min(...views.map((v) => v.bounds[1])), 1e-6);
}

/** The front and the back in a box: side by side or one over the other, whichever draws them larger. */
export interface Arrangement {
  places: Place[];
  /** The height that the drawings and their captions take, mm. */
  height: number;
  beside: boolean;
}

export function arrangeViews(
  views: readonly Pick<FlatView, 'bounds'>[],
  x: number,
  y: number,
  width: number,
  height: number,
  /** Room under each drawing for its caption, mm. */
  caption: number,
  gap = 6,
): Arrangement {
  const size = views.map(({ bounds: [x0, y0, x1, y1] }) => ({ w: Math.max(x1 - x0, 1e-6), h: Math.max(y1 - y0, 1e-6) }));
  const n = views.length;
  const side = placeViews(views, x, y, width, height - caption, gap);
  const over = Math.min(...size.map((s) => width / s.w), (height - caption * n - gap * (n - 1)) / size.reduce((sum, s) => sum + s.h, 0));
  if (side[0].scale >= over) return { places: side, height: levelHeight(views) * side[0].scale + caption, beside: true };
  let top = y;
  const places = views.map(({ bounds: [x0, y0] }, i) => {
    const place = { x: x + (width - size[i].w * over) / 2 - x0 * over, y: top - y0 * over, scale: over };
    top += size[i].h * over + caption + gap;
    return place;
  });
  return { places, height: top - gap - y, beside: false };
}
