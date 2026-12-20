// The drawing operators of a page or a form, in millimetres with y down from the top left (the
// pattern canvas's own axes). The page sets the transformation once (`pageTransform`), so every
// number here is mm. Text turns itself back upright in the flipped space.

import type { PdfFont } from './font.js';
import { num } from './pdf.js';

/** PDF points per mm: the page's units are 1/72 inch. */
export const POINT_PER_MM = 72 / 25.4;

/** The matrix that makes a page's user space mm, y down from the top left, for a page `height` mm tall. */
export function pageTransform(height: number): string {
  // Seven decimals: at three, 50 mm would print 0.006 mm too long.
  const scale = POINT_PER_MM.toFixed(7);
  return `${scale} 0 0 -${scale} 0 ${(height * POINT_PER_MM).toFixed(4)} cm`;
}

export interface TextOptions {
  /** The direction of the text, degrees, clockwise on the screen (0: to the right). */
  angle?: number;
  align?: 'left' | 'center' | 'right';
  /** Heavier text: the glyphs are drawn with a thin outline too. */
  bold?: boolean;
  /** The text's gray, 0 (black) to 1 (white). */
  gray?: number;
}

export class Content {
  readonly #lines: string[] = [];

  /** The operators so far as one text. */
  toString(): string {
    return this.#lines.join('\n') + '\n';
  }

  raw(operators: string): this {
    this.#lines.push(operators);
    return this;
  }

  save(): this {
    return this.raw('q');
  }

  restore(): this {
    return this.raw('Q');
  }

  lineWidth(width: number): this {
    return this.raw(`${num(width)} w`);
  }

  gray(stroke: number, fill = stroke): this {
    return this.raw(`${num(stroke)} G ${num(fill)} g`);
  }

  /** A dash pattern in mm ([] for a solid line) and the round caps that make a dot out of a short dash. */
  dash(pattern: readonly number[], phase = 0): this {
    return this.raw(`[${pattern.map(num).join(' ')}] ${num(phase)} d ${pattern.some((d) => d < 0.8) ? 1 : 0} J`);
  }

  /** A line style: width, gray and dashes, as one call. */
  style(width: number, gray: number, pattern: readonly number[] = []): this {
    return this.lineWidth(width).gray(gray).dash(pattern);
  }

  /** A polyline `[x0, y0, x1, y1, …]`, stroked (closed if `close`). */
  polyline(points: ArrayLike<number>, close = false, dx = 0, dy = 0): this {
    if (points.length < 4) return this;
    const out: string[] = [`${num(points[0] + dx)} ${num(points[1] + dy)} m`];
    for (let i = 2; i + 1 < points.length; i += 2) out.push(`${num(points[i] + dx)} ${num(points[i + 1] + dy)} l`);
    if (close) out.push('h');
    out.push('S');
    return this.raw(out.join('\n'));
  }

  line(x0: number, y0: number, x1: number, y1: number): this {
    return this.raw(`${num(x0)} ${num(y0)} m ${num(x1)} ${num(y1)} l S`);
  }

  /** A rectangle, stroked, filled or both. */
  rect(x: number, y: number, width: number, height: number, paint: 'S' | 'f' | 'B' = 'S'): this {
    return this.raw(`${num(x)} ${num(y)} ${num(width)} ${num(height)} re ${paint}`);
  }

  /** Clips what follows to a rectangle (inside `save` and `restore`). */
  clip(x: number, y: number, width: number, height: number): this {
    return this.raw(`${num(x)} ${num(y)} ${num(width)} ${num(height)} re W n`);
  }

  /** A solid triangle (an arrowhead): its tip at (x, y) and the direction it points, degrees. */
  arrowhead(x: number, y: number, angle: number, length = 3, half = 0.9): this {
    const [c, s] = [Math.cos((angle * Math.PI) / 180), Math.sin((angle * Math.PI) / 180)];
    const [bx, by] = [x - c * length, y - s * length];
    return this.raw(
      `${num(x)} ${num(y)} m ${num(bx - s * half)} ${num(by + c * half)} l ${num(bx + s * half)} ${num(by - c * half)} l h f`,
    );
  }

  /** Text with its baseline starting at (x, y), `size` mm tall (the em). */
  text(font: PdfFont, text: string, x: number, y: number, size: number, options: TextOptions = {}): this {
    if (text === '') return this;
    const { angle = 0, align = 'left', bold = false, gray = 0 } = options;
    const [c, s] = [Math.cos((angle * Math.PI) / 180), Math.sin((angle * Math.PI) / 180)];
    const shift = align === 'left' ? 0 : font.width(text, size) * (align === 'center' ? 0.5 : 1);
    const [px, py] = [x - c * shift, y - s * shift];
    // The text matrix: the glyphs' x along the direction, their up to the left of it on the screen.
    const matrix = `${num(c)} ${num(s)} ${num(s)} ${num(-c)} ${num(px)} ${num(py)} Tm`;
    const paint = bold ? `2 Tr ${num(size * 0.045)} w ${num(gray)} G ${num(gray)} g` : `${num(gray)} g`;
    return this.raw(`q ${paint}\nBT /F1 ${num(size)} Tf ${matrix} ${font.hex(text)} Tj ET\nQ`);
  }
}
