// The pages of the line sheet (v2 ticket 12): A4 portrait, a header with the collection's name,
// and a grid of 3 × 3 cells, each a picture with the design, the colorway and the fabric under it.
// The same pages are drawn into the PDF (pdf.ts) and into the PNG images (png.ts). Positions are in
// points from the top left corner; text stands on its baseline. Pure.

/** A4, points. */
export const PAGE = { width: 595.28, height: 841.89 };
const MARGIN = 36;
export const COLUMNS = 3;
export const ROWS = 3;
const GAP = 14;
/** The side of a picture. */
export const PICTURE = (PAGE.width - 2 * MARGIN - (COLUMNS - 1) * GAP) / COLUMNS;
/** A picture and the four lines of text under it. */
const CELL_HEIGHT = PICTURE + 48;
const TOP = MARGIN + 52;

export type Tone = 'ink' | 'muted';

export type Item =
  | { kind: 'text'; x: number; y: number; size: number; tone: Tone; text: string }
  /** The picture of entry `entry`. */
  | { kind: 'picture'; entry: number; x: number; y: number; side: number }
  | { kind: 'rule'; x: number; y: number; width: number };

export interface SheetCell {
  name: string;
  colorway: string;
  detail: string;
  fabric: string;
}

export interface Sheet {
  /** The collection's name. */
  title: string;
  /** "Line sheet · 22 December 2026". */
  subtitle: string;
  cells: SheetCell[];
  /** "Page 1 of 2". */
  page: (page: number, pages: number) => string;
  /** What a cell without a picture says. */
  noPicture: string;
}

export type Measure = (text: string, size: number) => number;

/** `text` cut to `width`, with an ellipsis. */
export function cut(text: string, size: number, width: number, measure: Measure): string {
  if (measure(text, size) <= width) return text;
  const chars = [...text];
  while (chars.length > 0 && measure(`${chars.join('').trimEnd()}…`, size) > width) chars.pop();
  return `${chars.join('').trimEnd()}…`;
}

export function layout(sheet: Sheet, measure: Measure): Item[][] {
  const perPage = COLUMNS * ROWS;
  const pages = Math.max(1, Math.ceil(sheet.cells.length / perPage));
  const width = PAGE.width - 2 * MARGIN;
  return Array.from({ length: pages }, (_, page) => {
    const items: Item[] = [
      { kind: 'text', x: MARGIN, y: MARGIN + 16, size: 18, tone: 'ink', text: cut(sheet.title, 18, width, measure) },
      { kind: 'text', x: MARGIN, y: MARGIN + 31, size: 9, tone: 'muted', text: cut(sheet.subtitle, 9, width, measure) },
      { kind: 'rule', x: MARGIN, y: MARGIN + 40, width },
    ];
    sheet.cells.slice(page * perPage, (page + 1) * perPage).forEach((cell, i) => {
      const x = MARGIN + (i % COLUMNS) * (PICTURE + GAP);
      const y = TOP + Math.floor(i / COLUMNS) * (CELL_HEIGHT + GAP);
      items.push({ kind: 'picture', entry: page * perPage + i, x, y, side: PICTURE });
      // Text, size, tone and the height of the line; a line without text takes no room.
      const lines: [string, number, Tone, number][] = [
        [cell.name, 11, 'ink', 14],
        [cell.colorway, 9, 'ink', 12],
        [cell.detail, 8, 'muted', 11],
        [cell.fabric, 8, 'muted', 10],
      ];
      let below = PICTURE;
      for (const [text, size, tone, height] of lines) {
        if (!text) continue;
        below += height;
        items.push({ kind: 'text', x, y: y + below, size, tone, text: cut(text, size, PICTURE, measure) });
      }
    });
    const number = sheet.page(page + 1, pages);
    items.push({ kind: 'text', x: PAGE.width - MARGIN - measure(number, 8), y: PAGE.height - 24, size: 8, tone: 'muted', text: number });
    return items;
  });
}
