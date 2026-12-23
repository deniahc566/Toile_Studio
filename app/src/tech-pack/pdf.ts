// The tech pack as a PDF (v2 ticket 13): the blocks of `doc.ts` on A4 or Letter pages, with real text
// in the embedded font of the pattern PDF, and the flats as vector paths. Units: mm, y down.
import { Content, pageTransform, POINT_PER_MM } from '../pattern-pdf/content.js';
import { PdfFont } from '../pattern-pdf/font.js';
import { num, PdfWriter, pdfDate, ref, textString, type ObjectId } from '../pattern-pdf/pdf.js';
import type { Block, Cell, Column, TechPackDoc } from './doc.js';
import { arrangeViews, at, shapeOperators, type Place } from './flat.js';

export type PaperSize = 'a4' | 'letter';

export const PAGES: Record<PaperSize, { width: number; height: number }> = {
  a4: { width: 210, height: 297 },
  letter: { width: 215.9, height: 279.4 },
};

export const MARGIN = 12;
/** The text sizes (the em), mm. */
const SIZE = { title: 6, heading: 4.4, subheading: 3.6, body: 3, table: 2.7, small: 2.5 } as const;
const LEADING = 1.3;
const CELL_PAD = 1.2;
/** The room of the page's header and footer, mm. */
const HEADER = 14;
const FOOTER = 7;
/** A point of measure's line and letter. */
const MEASURE = '0.75 0.18 0.12';
/** The distance of two letters that the engine keeps, cm (`flat::draw::LABEL_GAP`). */
const LABEL_GAP = 3.5;
/** A flat is not drawn in less room than this, mm. */
const LEAST_FLATS = 80;
/** Drawings give at most this share of their room to the table that follows them. */
const KEEP_FLATS = 0.6;

/** Lines of `text` that fit `width`; a word that is wider than a line is cut. */
export function wrapText(font: Pick<PdfFont, 'width'>, text: string, size: number, width: number): string[] {
  const lines: string[] = [];
  let line = '';
  for (let word of text.split(/\s+/).filter(Boolean)) {
    const next = line ? `${line} ${word}` : word;
    if (font.width(next, size) <= width) {
      line = next;
      continue;
    }
    if (line) lines.push(line);
    while (font.width(word, size) > width && word.length > 1) {
      let cut = word.length - 1;
      while (cut > 1 && font.width(word.slice(0, cut), size) > width) cut--;
      lines.push(word.slice(0, cut));
      word = word.slice(cut);
    }
    line = word;
  }
  if (line) lines.push(line);
  return lines.length > 0 ? lines : [''];
}

/** `#rrggbb` as the three numbers of a PDF color. */
export function rgb(hex: string): string {
  const value = /^#([0-9a-f]{6})$/i.exec(hex)?.[1] ?? '808080';
  return [0, 2, 4].map((i) => num(parseInt(value.slice(i, i + 2), 16) / 255)).join(' ');
}

function circle(x: number, y: number, r: number): string {
  const k = 0.55228475 * r;
  const p = (a: number, b: number) => `${num(a)} ${num(b)}`;
  return [
    `${p(x + r, y)} m`,
    `${p(x + r, y + k)} ${p(x + k, y + r)} ${p(x, y + r)} c`,
    `${p(x - k, y + r)} ${p(x - r, y + k)} ${p(x - r, y)} c`,
    `${p(x - r, y - k)} ${p(x - k, y - r)} ${p(x, y - r)} c`,
    `${p(x + k, y - r)} ${p(x + r, y - k)} ${p(x + r, y)} c h`,
  ].join(' ');
}

/** Puts the blocks on pages. */
class Flow {
  readonly pages: Content[] = [];
  #y = 0;
  readonly #width: number;
  readonly #bottom: number;

  constructor(
    readonly font: PdfFont,
    readonly page: { width: number; height: number },
    readonly doc: TechPackDoc,
  ) {
    this.#width = page.width - 2 * MARGIN;
    this.#bottom = page.height - MARGIN - FOOTER;
    this.#newPage();
  }

  get #content(): Content {
    return this.pages[this.pages.length - 1];
  }

  #newPage() {
    const content = new Content();
    this.pages.push(content);
    const { font, doc } = this;
    content.text(font, doc.title, MARGIN, MARGIN + SIZE.title * 0.8, SIZE.title, { bold: true });
    content.text(font, doc.subtitle, this.page.width - MARGIN, MARGIN + SIZE.title * 0.8, SIZE.body, { align: 'right', gray: 0.3 });
    content.style(0.3, 0.6).line(MARGIN, MARGIN + SIZE.title + 2.5, this.page.width - MARGIN, MARGIN + SIZE.title + 2.5);
    this.#y = MARGIN + HEADER;
  }

  /** True if the page has nothing but its header. */
  get #empty(): boolean {
    return this.#y <= MARGIN + HEADER;
  }

  #room(height: number) {
    if (this.#y + height > this.#bottom && !this.#empty) this.#newPage();
  }

  /** The height of a block that is a table, as `#table` draws it, mm (0 for another block). */
  heightOf(block: Block | undefined): number {
    if (block?.kind !== 'table') return 0;
    const { header, rows } = this.#measureTable(block.columns, block.rows, block.head ?? true);
    return rows.reduce((sum, row) => sum + row.height, header?.height ?? 0);
  }

  /** `keep`: the room that drawings leave under them for what follows, mm. */
  add(block: Block, keep = 0) {
    if (block.kind === 'pageBreak') {
      if (!this.#empty) this.#newPage();
    } else if (block.kind === 'heading') this.#heading(block.text, block.level === 2);
    else if (block.kind === 'text') this.#paragraph(block.text, block.muted ?? false);
    else if (block.kind === 'table') this.#table(block.columns, block.rows, block.head ?? true, block.shade);
    else this.#flats(block, keep);
  }

  #heading(text: string, sub: boolean) {
    const size = sub ? SIZE.subheading : SIZE.heading;
    // Room for the heading and the start of what follows it.
    this.#room(size * LEADING + 24);
    if (!this.#empty) this.#y += 3;
    this.#y += size;
    this.#content.text(this.font, text, MARGIN, this.#y, size, { bold: true });
    this.#y += 2.5;
  }

  #paragraph(text: string, muted: boolean) {
    const size = muted ? SIZE.small : SIZE.body;
    for (const line of wrapText(this.font, text, size, this.#width)) {
      this.#room(size * LEADING);
      this.#content.text(this.font, line, MARGIN, this.#y + size, size, { gray: muted ? 0.35 : 0 });
      this.#y += size * LEADING;
    }
    this.#y += 1.5;
  }

  #measureTable(columns: Column[], rows: (Cell | string)[][], head: boolean) {
    const total = columns.reduce((sum, c) => sum + c.width, 0);
    const widths = columns.map((c) => (c.width / total) * this.#width);
    const lineHeight = SIZE.table * LEADING;
    const measure = (cells: (Cell | string)[], bold: boolean) => {
      const parts = cells.map((cell, i) => {
        const value: Cell = typeof cell === 'string' ? { text: cell } : cell;
        const swatch = value.swatch ? SIZE.table + 1 : 0;
        const lines = wrapText(this.font, value.text, SIZE.table, widths[i] - 2 * CELL_PAD - swatch);
        return { ...value, bold: bold || value.bold, lines, swatchWidth: swatch };
      });
      return { parts, height: Math.max(...parts.map((p) => p.lines.length)) * lineHeight + 1.4 };
    };
    const header = head
      ? measure(
          columns.map((c) => c.title),
          true,
        )
      : null;
    return { widths, lineHeight, header, rows: rows.map((row) => measure(row, false)) };
  }

  #table(columns: Column[], rows: (Cell | string)[][], head: boolean, shade: number | undefined) {
    const { widths, lineHeight, header, rows: measured } = this.#measureTable(columns, rows, head);
    const lefts = widths.map((_, i) => MARGIN + widths.slice(0, i).reduce((sum, w) => sum + w, 0));
    const draw = (row: (typeof measured)[number], rule: number) => {
      const content = this.#content;
      if (shade !== undefined && shade < columns.length) content.raw(`0.92 g ${num(lefts[shade])} ${num(this.#y)} ${num(widths[shade])} ${num(row.height)} re f`);
      for (const [i, part] of row.parts.entries()) {
        const right = columns[i].align === 'right';
        for (const [n, line] of part.lines.entries()) {
          const x = right ? lefts[i] + widths[i] - CELL_PAD : lefts[i] + CELL_PAD + part.swatchWidth;
          content.text(this.font, line, x, this.#y + SIZE.table + 0.5 + n * lineHeight, SIZE.table, { bold: part.bold, align: right ? 'right' : 'left' });
        }
        if (part.swatch) content.raw(`q ${rgb(part.swatch)} rg 0.5 G 0.15 w ${num(lefts[i] + CELL_PAD)} ${num(this.#y + 0.9)} ${num(SIZE.table)} ${num(SIZE.table)} re B Q`);
      }
      this.#y += row.height;
      content.style(rule > 0.5 ? 0.15 : 0.3, rule).line(MARGIN, this.#y, MARGIN + this.#width, this.#y);
    };
    this.#room((header?.height ?? 0) + (measured[0]?.height ?? 0));
    if (header) draw(header, 0.3);
    for (const row of measured) {
      if (this.#y + row.height > this.#bottom && !this.#empty) {
        this.#newPage();
        if (header) draw(header, 0.3);
      }
      draw(row, 0.8);
    }
    this.#y += 2.5;
  }

  #flats(block: Extract<Block, { kind: 'flats' }>, keep: number) {
    const caption = SIZE.body * LEADING + 1;
    if (this.#bottom - this.#y < LEAST_FLATS && !this.#empty) this.#newPage();
    const views = block.views.map((v) => v.view);
    // What follows stays on the page if the drawings can be large enough without its room.
    const room = this.#bottom - this.#y;
    const height = room - keep - 4 >= room * KEEP_FLATS ? room - keep - 4 : room;
    const arranged = arrangeViews(views, MARGIN, this.#y, this.#width, height, caption);
    const content = this.#content;
    for (const [i, { view, caption: title }] of block.views.entries()) {
      const place = arranged.places[i];
      for (const shape of view.shapes) content.raw(shapeOperators(shape, place));
      const [x0, , x1, y1] = view.bounds;
      // Two captions side by side are on one line, under the longer drawing.
      const low = arranged.beside ? Math.max(...views.map((v) => v.bounds[3])) : y1;
      content.text(this.font, title, (at(place, x0, 0)[0] + at(place, x1, 0)[0]) / 2, at(place, 0, low)[1] + SIZE.body + 0.8, SIZE.body, { align: 'center', gray: 0.3 });
      this.#measures(block.measures.filter((m) => m.view === view.view), place);
    }
    this.#y += arranged.height + 3;
  }

  #measures(measures: Extract<Block, { kind: 'flats' }>['measures'], place: Place) {
    const content = this.#content;
    // The letters do not touch: the engine keeps their places LABEL_GAP apart.
    const radius = Math.min(2.2, (place.scale * LABEL_GAP) / 2 - 0.1);
    for (const { line } of measures) {
      const [ax, ay] = at(place, line[0], line[1]);
      const [bx, by] = at(place, line[2], line[3]);
      const length = Math.hypot(bx - ax, by - ay) || 1;
      // A short bar at each end.
      const [px, py] = [(-(by - ay) / length) * 1.1, ((bx - ax) / length) * 1.1];
      content.raw(
        `q ${MEASURE} RG 0.18 w [] 0 d ${num(ax)} ${num(ay)} m ${num(bx)} ${num(by)} l ${num(ax - px)} ${num(ay - py)} m ${num(ax + px)} ${num(ay + py)} l ${num(bx - px)} ${num(by - py)} m ${num(bx + px)} ${num(by + py)} l S Q`,
      );
    }
    for (const { label, letter } of measures) {
      const [x, y] = at(place, label[0], label[1]);
      content.raw(`q 1 g ${MEASURE} RG 0.18 w [] 0 d ${circle(x, y, radius)} B Q`);
      content.text(this.font, letter, x, y + radius * 0.48, radius * 1.35, { align: 'center', bold: true });
    }
  }

  /** The page numbers, when the number of pages is known. */
  footers() {
    for (const [i, content] of this.pages.entries()) {
      content.text(this.font, this.doc.page(i + 1, this.pages.length), this.page.width - MARGIN, this.page.height - MARGIN, SIZE.small, { align: 'right', gray: 0.35 });
      content.text(this.font, 'Toile', MARGIN, this.page.height - MARGIN, SIZE.small, { gray: 0.35 });
    }
  }
}

/** The PDF of a tech pack. */
export async function techPackPdf(doc: TechPackDoc, paper: PaperSize, fontBytes: Uint8Array, date: Date): Promise<Uint8Array> {
  const font = new PdfFont(fontBytes);
  const page = PAGES[paper];
  const flow = new Flow(font, page, doc);
  for (const [i, block] of doc.blocks.entries()) flow.add(block, block.kind === 'flats' ? flow.heightOf(doc.blocks[i + 1]) : 0);
  flow.footers();

  const writer = new PdfWriter();
  const catalog = writer.reserve();
  const tree = writer.reserve();
  const fontId = writer.reserve();
  const kids: ObjectId[] = [];
  for (const content of flow.pages) {
    const stream = await writer.addStream('', `${pageTransform(page.height)}\n${content.toString()}`);
    kids.push(
      writer.add(
        `<< /Type /Page /Parent ${ref(tree)} /MediaBox [0 0 ${num(page.width * POINT_PER_MM)} ${num(page.height * POINT_PER_MM)}] /Resources << /Font << /F1 ${ref(fontId)} >> >> /Contents ${ref(stream)} >>`,
      ),
    );
  }
  await font.embed(writer, 'IBMPlexSans', fontId);
  writer.set(tree, `<< /Type /Pages /Kids [${kids.map(ref).join(' ')}] /Count ${kids.length} >>`);
  writer.set(catalog, `<< /Type /Catalog /Pages ${ref(tree)} >>`);
  const title = `${doc.title} — ${doc.subtitle}`;
  const info = writer.add(`<< /Title ${textString(title)} /Producer (Toile) /CreationDate (${pdfDate(date)}) >>`);
  const id = [...new TextEncoder().encode(`${title}${date.getTime()}`)].reduce((hash, byte) => (hash * 33 + byte) >>> 0, 5381);
  return writer.finish(catalog, info, id.toString(16).padStart(8, '0').repeat(4));
}
