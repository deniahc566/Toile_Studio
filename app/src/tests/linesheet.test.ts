// The line sheet (v2 ticket 12): a cell for each design in each of its colorways, its pages and
// the text of the PDF.
import { readFile } from 'node:fs/promises';
import { inflateSync } from 'node:zlib';
import { describe, expect, it } from 'vitest';
import type { DesignSnapshot } from '../generated/toile_web.js';
import { COLUMNS, PAGE, ROWS, cut, layout, type Sheet } from '../linesheet/layout.js';
import { sheetPdf } from '../linesheet/pdf.js';
import { sheetEntries } from '../linesheet/plan.js';

const design = (id: number, name: string, colorways: string[]): DesignSnapshot =>
  ({
    id,
    name,
    template: 't-shirt',
    pieces: [10 * id, 10 * id + 1],
    look: [
      { piece: 10 * id, fabric: 1 },
      { piece: 10 * id + 1 },
    ],
    colorways: colorways.map((colorway, i) => ({
      id: 100 * id + i,
      name: colorway,
      active: i === 0,
      // A piece in no design is in the colorway too; it is not in the design's fabrics.
      pieces: [
        { piece: 10 * id, fabric: 2 + i },
        { piece: 10 * id + 1, fabric: 2 + i },
        { piece: 999, fabric: 9 },
      ],
    })),
  }) as unknown as DesignSnapshot;

const texts = { fabric: (id: number | null) => (id === null ? 'Cotton jersey' : `Fabric ${id}`), detail: () => 'T-shirt · Size M' };

const sheet = (cells: number): Sheet => ({
  title: 'Summer',
  subtitle: 'Line sheet · 22 December 2026',
  noPicture: 'No picture',
  page: (page, pages) => `Page ${page} of ${pages}`,
  cells: Array.from({ length: cells }, (_, i) => ({ name: `Design ${i + 1}`, colorway: 'Navy', detail: 'Size M', fabric: 'Denim' })),
});

describe('the cells', () => {
  it('has each design in each colorway, with the fabrics of its own pieces', () => {
    const entries = sheetEntries([design(1, 'Tee', ['Navy', 'Sand']), design(2, 'Skirt', [])], texts);
    expect(entries.map((e) => [e.name, e.colorway?.name ?? null, e.fabric])).toEqual([
      ['Tee', 'Navy', 'Fabric 2'],
      ['Tee', 'Sand', 'Fabric 3'],
      ['Skirt', null, 'Fabric 1, Cotton jersey'],
    ]);
    expect(entries[0].detail).toBe('T-shirt · Size M');
  });
});

describe('the pages', () => {
  const measure = (text: string, size: number) => text.length * size * 0.5;

  it('has 3 × 3 cells on a page, all inside it', () => {
    const pages = layout(sheet(COLUMNS * ROWS + 1), measure);
    expect(pages).toHaveLength(2);
    expect(pages[0].filter((item) => item.kind === 'picture')).toHaveLength(9);
    for (const item of pages.flat()) {
      expect(item.x).toBeGreaterThanOrEqual(0);
      expect(item.y).toBeLessThan(PAGE.height);
      if (item.kind === 'picture') expect(item.x + item.side).toBeLessThanOrEqual(PAGE.width);
      if (item.kind === 'text') expect(item.x + measure(item.text, item.size)).toBeLessThanOrEqual(PAGE.width + 0.01);
    }
  });

  it('cuts a long name with an ellipsis', () => {
    const long = 'A very long design name '.repeat(6);
    const short = cut(long, 11, 100, measure);
    expect(short.endsWith('…')).toBe(true);
    expect(measure(short, 11)).toBeLessThanOrEqual(100);
    expect(cut('Tee', 11, 100, measure)).toBe('Tee');
  });
});

/** The texts of a PDF of the line sheet, by its ToUnicode map. */
function pdfTexts(bytes: Uint8Array): string[] {
  const file = Buffer.from(bytes).toString('latin1');
  const streams = [...file.matchAll(/<<([^\n]*?)\/Length (\d+) >>\nstream\n/g)].map((match) => {
    const at = match.index + match[0].length;
    const data = Buffer.from(bytes.subarray(at, at + Number(match[2])));
    return (match[1].includes('/FlateDecode') ? inflateSync(data) : data).toString('latin1');
  });
  const map = new Map<string, string>();
  for (const stream of streams.filter((s) => s.includes('beginbfchar'))) {
    for (const [, glyph, code] of stream.matchAll(/^<([0-9a-f]{4})> <([0-9a-f]{4})>$/gm)) map.set(glyph, String.fromCharCode(parseInt(code, 16)));
  }
  return streams
    .filter((s) => s.includes(' Tf '))
    .flatMap((s) => [...s.matchAll(/<([0-9a-f]+)> Tj/g)])
    .map(([, hex]) => (hex.match(/.{4}/g) ?? []).map((glyph) => map.get(glyph) ?? '?').join(''));
}

describe('the PDF', () => {
  it('has every name as text, a picture as a JPEG, and says where a picture is missing', async () => {
    const font = new Uint8Array(await readFile('src/pattern-pdf/fonts/plex-sans-vi.ttf'));
    const two = sheet(2);
    two.cells[1].name = 'Váy chữ A';
    const bytes = await sheetPdf(two, [{ data: new Uint8Array([0xff, 0xd8, 0xff, 0xd9]), width: 2, height: 2 }, null], font, new Date(0));
    const words = pdfTexts(bytes);
    for (const word of ['Summer', 'Design 1', 'Váy chữ A', 'Navy', 'Size M', 'Denim', 'Page 1 of 1', 'No picture']) expect(words).toContain(word);
    const file = Buffer.from(bytes).toString('latin1');
    expect(file.match(/\/DCTDecode/g)).toHaveLength(1);
    expect(file.startsWith('%PDF-1.4')).toBe(true);
  });
});
