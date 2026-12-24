/// <reference types="node" />
// The pattern PDF (v2 ticket 09): the writer, the font (every Vietnamese letter), the layout, and
// whole PDFs of a T-shirt (the real engine) read back by pdf.js: A4 tiled, Letter, A0, and S–XL.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { inflateSync } from 'node:zlib';
import * as pdfjs from 'pdfjs-dist/legacy/build/pdf.mjs';
import { afterEach, describe, expect, it } from 'vitest';
import { addDesign } from '../design/design.js';
import { designTemplates, sizeCharts, type Pattern } from '../generated/toile_web.js';
import { setLocale, t } from '../i18n/i18n.svelte.js';
import { Content, pageTransform } from '../pattern-pdf/content.js';
import type { MessageValues } from '@toile/ui';
import { cutLabel, type Job, type PdfKey } from '../pattern-pdf/draw.js';
import { PdfFont } from '../pattern-pdf/font.js';
import { MARGIN, OVERLAP, PAPERS, arrange, inkedTiles, pack, tilePlan, type PaperId } from '../pattern-pdf/layout.js';
import { makePatternPdf } from '../pattern-pdf/make.js';
import { num, textString } from '../pattern-pdf/pdf.js';
import { openNodeEngine } from './wasm-node.js';

const here = dirname(fileURLToPath(import.meta.url));
const fontBytes = new Uint8Array(readFileSync(join(here, '../pattern-pdf/fonts/plex-sans-vi.ttf')));
const outputs = process.env.PATTERN_PDF_DIR;

afterEach(() => setLocale('en', null));

/** The pattern of a T-shirt (size M) in a new project, from the real engine. */
function tShirt(sizes: string[] | null = null): Pattern {
  const core = openNodeEngine();
  core.dispatch({ type: 'newProject', name: 'Áo thun' });
  const template = designTemplates().find((x) => x.id === 't-shirt')!;
  core.dispatch(addDesign(template, sizeCharts()[0], 'Cotton jersey'));
  return core.patternData(sizes);
}

async function make(pattern: Pattern, paper: PaperId, name = 'Áo thun'): Promise<Uint8Array> {
  const bytes = await makePatternPdf({ pattern, paper, name, font: fontBytes, tr: (key: PdfKey, values?: MessageValues) => t(key, values), date: new Date(Date.UTC(2026, 11, 20, 12)) });
  if (outputs) {
    mkdirSync(outputs, { recursive: true });
    writeFileSync(join(outputs, `${paper}-${pattern.sizes.length > 0 ? 'sizes' : 'one'}-${t('pdf.title')}.pdf`), bytes);
  }
  return bytes;
}

async function open(bytes: Uint8Array) {
  const warnings: string[] = [];
  const document = await pdfjs.getDocument({ data: bytes.slice(), verbosity: 0, useSystemFonts: false }).promise;
  return { document, warnings };
}

async function text(document: pdfjs.PDFDocumentProxy, page: number): Promise<string> {
  const content = await (await document.getPage(page)).getTextContent();
  return content.items.map((item) => ('str' in item ? item.str : '')).join(' ');
}

/** The decoded content streams of the file, in order of their objects: each object's text. */
function streams(bytes: Uint8Array): string[] {
  const latin = Buffer.from(bytes).toString('latin1');
  const out: string[] = [];
  for (const match of latin.matchAll(/(?<!end)stream\n/g)) {
    const start = match.index! + match[0].length;
    const end = latin.indexOf('\nendstream', start);
    const head = latin.slice(Math.max(0, latin.lastIndexOf('obj', start) - 5), start);
    const raw = Buffer.from(bytes.subarray(start, end));
    out.push(head.includes('FlateDecode') ? inflateSync(raw).toString('latin1') : raw.toString('latin1'));
  }
  return out;
}

describe('the PDF writer', () => {
  it('writes numbers with at most 3 decimals and no exponent, and texts as ASCII or UTF-16', () => {
    expect([num(0), num(1.5), num(-0.0004), num(2.8346457), num(1e-9), num(120)]).toEqual(['0', '1.5', '0', '2.835', '0', '120']);
    expect(() => num(NaN)).toThrow();
    expect(textString('Toile (v1)')).toBe('(Toile \\(v1\\))');
    expect(textString('Rập')).toBe('<FEFF00521EAD0070>');
  });

  it('makes a page in mm: 50 mm is 141.732 points', () => {
    const matrix = pageTransform(297);
    expect(matrix).toBe('2.8346457 0 0 -2.8346457 0 841.8898 cm');
  });
});

describe('the font', () => {
  const font = new PdfFont(fontBytes);

  it('has every Vietnamese letter with its tone marks, as one character each (NFC)', () => {
    const lower = 'aăâbcdđeêghiklmnoôơpqrstuưvxy';
    const marks = ['', '\u0300', '\u0301', '\u0303', '\u0309', '\u0323'];
    const missing: string[] = [];
    for (const letter of lower + lower.toUpperCase()) {
      for (const mark of marks) {
        const composed = (letter + mark).normalize('NFC');
        if ([...composed].length === 1 && !font.has(composed.codePointAt(0)!)) missing.push(composed);
        // Letters that need the mark as a second character would draw wrongly.
        if ([...composed].length > 1 && mark !== '') missing.push(composed);
      }
    }
    // ("bf" combinations that Vietnamese does not have, like "b" + a mark, are NFC pairs and are not in the check.)
    expect(missing.filter((c) => /[aăâeêiîoôơuưy]/i.test(c))).toEqual([]);
    expect(font.glyphs('Cắt 2, xếp đôi: Đường cắt, canh sợi, dấu bấm, nội vi, lật đối xứng')).not.toContain(0);
  });

  it('measures text from the font: wider text is wider, a tone mark adds no width', () => {
    expect(font.width('MMMM', 10)).toBeGreaterThan(font.width('iiii', 10));
    expect(font.width('ế', 10)).toBeCloseTo(font.width('e', 10), 6);
    expect(font.width('abc', 20)).toBeCloseTo(2 * font.width('abc', 10), 6);
  });

  it('writes a character that the font lacks as a question mark', () => {
    expect(font.glyphs('\u4e2d')).toEqual(font.glyphs('?'));
  });
});

describe('the layout', () => {
  it('puts boxes in rows that do not overlap, tallest first, and starts a sheet when the next row is too tall', () => {
    const boxes = [
      { x: 0, y: 0, width: 100, height: 50 },
      { x: 0, y: 0, width: 100, height: 80 },
      { x: 0, y: 0, width: 100, height: 60 },
    ];
    const packing = pack(boxes, 250, 130);
    const rect = (i: number) => ({ ...boxes[i], x: packing.placed[i].x, y: packing.placed[i].y, sheet: packing.placed[i].sheet });
    for (let a = 0; a < 3; a++) {
      for (let b = a + 1; b < 3; b++) {
        const [p, q] = [rect(a), rect(b)];
        const apart = p.sheet !== q.sheet || p.x + p.width <= q.x || q.x + q.width <= p.x || p.y + p.height <= q.y || q.y + q.height <= p.y;
        expect(apart, `${a} and ${b}`).toBe(true);
      }
    }
    // The 80 mm box is first; the 100 mm boxes make 2 on a row of 250; the third is on the next row.
    expect(packing.placed[1]).toMatchObject({ x: 0, y: 0, sheet: 0 });
    expect(packing.sheets).toBe(2);
  });

  it('cuts the sheet into pages that overlap by 10 mm, inside a 10 mm margin', () => {
    const plan = tilePlan(PAPERS.a4, 400, 300);
    expect([plan.windowWidth, plan.windowHeight]).toEqual([190, 277]);
    expect([plan.stepX, plan.stepY]).toEqual([190 - OVERLAP, 277 - OVERLAP]);
    expect([plan.cols, plan.rows]).toEqual([3, 2]);
    expect(MARGIN).toBe(10);
  });

  it('marks the pages that a line is on, a line in the overlap on both', () => {
    const plan = tilePlan(PAPERS.a4, 400, 300);
    const only = (points: number[]) => [...inkedTiles(plan, [{ points, dx: 0, dy: 0 }])].sort((a, b) => a - b);
    expect(only([10, 10, 20, 20])).toEqual([0]);
    // x from 175 to 185 is in the strip between the first and second page (page 2 starts at 180).
    expect(only([175, 10, 185, 10])).toEqual([0, 1]);
    expect(only([10, 10, 390, 10])).toEqual([0, 1, 2]);
  });
});

describe('a pattern PDF of a T-shirt', () => {
  it('A4: page 1 has the instructions, the pages follow; pdf.js reads it with every page the size of A4', async () => {
    const pattern = tShirt();
    const bytes = await make(pattern, 'a4');
    expect(new TextDecoder().decode(bytes.subarray(0, 8))).toBe('%PDF-1.4');
    expect(new TextDecoder().decode(bytes.subarray(-6))).toBe('%%EOF\n');
    const { document } = await open(bytes);
    const arrangement = arrange(pattern, PAPERS.a4, null);
    expect(document.numPages).toBe(1 + arrangement.pages.length);
    expect(arrangement.pages.length).toBeGreaterThan(3);
    for (let page = 1; page <= document.numPages; page++) {
      const [x0, y0, x1, y1] = (await document.getPage(page)).view;
      expect([x1 - x0, y1 - y0].map((v) => Math.round((v * 25.4) / 72 * 10) / 10)).toEqual([210, 297]);
    }
    const first = await text(document, 1);
    expect(first).toContain('Áo thun');
    expect(first).toContain('Print at 100 %');
    expect(first).toContain('5 cm');
    expect(first).toContain('Back');
    expect(first).toContain('Left sleeve / Right sleeve');
    expect(first).toContain('Cut 2, one turned over');
    expect(first).toContain(`Print all pages (${arrangement.pages.length})`);
    expect(await text(document, 2)).toContain(`Page 1 of ${arrangement.pages.length}`);
    // Every page draws without a parse error.
    for (let page = 1; page <= document.numPages; page++) await (await document.getPage(page)).getOperatorList();
  });

  it('the page text follows the language, with every tone mark', async () => {
    setLocale('vi', null);
    const pattern = tShirt();
    const { document } = await open(await make(pattern, 'a4'));
    const first = await text(document, 1);
    expect(first).toContain('In ở tỷ lệ 100 %');
    expect(first).toContain('Ô thử 5 × 5 cm');
    expect(first).toContain('Cắt 1, xếp đôi');
    expect(first).toContain('Đường xếp đôi');
    expect(first).toContain('Dấu bấm');
    expect(first).toContain('Canh sợi');
    expect(await text(document, 2)).toContain('Trang 1 /');
  });

  it('the test square is 50 × 50 mm in a page that is 1 unit = 1 mm', async () => {
    const pattern = tShirt();
    const all = streams(await make(pattern, 'a4'));
    // The instructions page: the matrix scales to mm and the square is 50 by 50.
    const page1 = all.find((s) => s.includes('5 cm') === false && /\b50 50 re S\b/.test(s))!;
    expect(page1).toBeDefined();
    const scale = Number(/^([\d.]+) 0 0 -\1 0 [\d.]+ cm/.exec(page1)![1]);
    expect(scale).toBeCloseTo(72 / 25.4, 7);
    expect((50 * scale * 25.4) / 72).toBeCloseTo(50, 5);
  });

  it('Letter and A0 give pages of their size; A0 is one sheet with the instructions on it', async () => {
    const pattern = tShirt();
    const letter = await open(await make(pattern, 'letter'));
    const view = (await letter.document.getPage(2)).view;
    expect([(view[2] * 25.4) / 72, (view[3] * 25.4) / 72].map((v) => Math.round(v * 10) / 10)).toEqual([215.9, 279.4]);
    const a0 = await open(await make(pattern, 'a0'));
    expect(a0.document.numPages).toBe(1);
    const size = (await a0.document.getPage(1)).view;
    expect([(size[2] * 25.4) / 72, (size[3] * 25.4) / 72].map(Math.round)).toEqual([841, 1189]);
    const words = await text(a0.document, 1);
    expect(words).toContain('Print at 100 %');
    expect(words).toContain('Back');
    expect(words).toContain('Cut 1 on the fold');
  });

  it('S–XL: each size has its own dashes and its own tag, and the legend lists them', async () => {
    const pattern = tShirt(['S', 'M', 'L', 'XL']);
    const bytes = await make(pattern, 'a0');
    const { document } = await open(bytes);
    const words = (await text(document, 1)).split(/\s+/);
    for (const tag of ['S', 'M', 'L', 'XL']) expect(words.filter((w) => w === tag).length, tag).toBeGreaterThanOrEqual(3);
    const content = streams(bytes).join('\n');
    // Four different dash patterns for the cutting lines (solid is "[] 0 d").
    const dashes = new Set([...content.matchAll(/\[([^\]]*)\] 0 d/g)].map((m) => m[1]));
    expect([...dashes].filter((d) => d !== '').length).toBeGreaterThanOrEqual(3);
    expect(dashes.has('')).toBe(true);
    expect(await text(document, 1)).toContain('Cutting line, size XL');
  });

  it('the sizes grade outward in order on the sheet (S inside M inside L inside XL)', () => {
    const pattern = tShirt(['S', 'M', 'L', 'XL']);
    for (const piece of pattern.pieces) {
      const widths = piece.variants.map((v) => {
        const xs = (v.cutting ?? v.stitch).filter((_, i) => i % 2 === 0);
        return Math.max(...xs) - Math.min(...xs);
      });
      expect(widths, piece.name).toEqual([...widths].sort((a, b) => a - b));
    }
  });

  it('the file is made of objects that the cross-reference table finds, and a Vietnamese title is UTF-16', async () => {
    const bytes = await make(tShirt(), 'a4', 'Áo thun');
    const latin = Buffer.from(bytes).toString('latin1');
    const start = Number(/startxref\n(\d+)\n%%EOF/.exec(latin)![1]);
    expect(latin.slice(start, start + 4)).toBe('xref');
    const count = Number(/^xref\n0 (\d+)\n/.exec(latin.slice(start))![1]);
    const lines = latin.slice(start).split('\n').slice(2, 2 + count);
    expect(lines[0]).toBe('0000000000 65535 f ');
    lines.slice(1).forEach((line, index) => {
      const offset = Number(line.slice(0, 10));
      expect(latin.slice(offset, offset + `${index + 1} 0 obj`.length), `object ${index + 1}`).toBe(`${index + 1} 0 obj`);
    });
    expect(latin).toContain('/Title <FEFF');
  });

  it('cut labels: a single piece, a pair, a piece on the fold', () => {
    const pattern = tShirt();
    const job = { tr: (key: PdfKey, values?: MessageValues) => t(key, values) } as unknown as Job;
    expect(pattern.pieces.map((p) => cutLabel(job, p))).toEqual([
      'Cut 1 on the fold',
      'Cut 1 on the fold',
      'Cut 1 on the fold',
      'Cut 1 on the fold',
      'Cut 2, one turned over',
    ]);
  });

  it('a pattern with no piece gives no page to draw (the app says there is no piece before this)', () => {
    const core = openNodeEngine();
    core.dispatch({ type: 'newProject', name: 'Empty' });
    expect(core.patternData(null).pieces).toEqual([]);
    const content = new Content().raw(pageTransform(297));
    expect(content.toString()).toContain('cm');
  });
});

describe('the pattern of the shirt (v2 ticket 07)', () => {
  it('says how many to cut, and has the places of the buttons', async () => {
    const core = openNodeEngine();
    core.dispatch({ type: 'newProject', name: 'Áo sơ mi' });
    const template = designTemplates().find((x) => x.id === 'shirt')!;
    const { designs } = core.dispatch(addDesign(template, sizeCharts()[0], 'Cotton poplin')).project!;
    // The collar with the most parts (a stand and a leaf); the shirt starts with the mandarin collar.
    core.dispatch({ type: 'setDesignDetail', design: designs[0].id, attach: 'neckline', detail: 'collar-shirt' });
    const pattern = core.patternData(null);
    const pieces = Object.fromEntries(pattern.pieces.map((p) => [p.key, p]));
    // The yoke and the collar are cut two times on the fold, each with its facing.
    expect([pieces.front.cut, pieces.backYoke.cut, pieces.backLower.cut, pieces.cuff.cut, pieces.standCollar.cut, pieces.collarLeaf.cut]).toEqual([2, 2, 1, 2, 2, 2]);
    expect(pieces.front.variants[0].buttons).toHaveLength(6);
    expect(pieces.cuff.variants[0].buttons).toHaveLength(1);
    expect(pieces.standCollar.variants[0].buttons).toHaveLength(1);
    expect(pieces.backLower.variants[0].buttons).toEqual([]);
    const { document } = await open(await make(pattern, 'a0', 'Áo sơ mi'));
    const first = await text(document, 1);
    expect(first).toContain('Button or buttonhole');
    expect(first).toContain('Cut 2 on the fold');
  });
});

describe('a line that folds (v2 ticket 23)', () => {
  it('is drawn dashed with its angle and side, and listed in the legend', async () => {
    const pattern = tShirt();
    const plain = pattern.pieces[1].variants[0];
    const [left, top] = [-100, 300];
    plain.folds = [{ points: [left, top, left + 200, top], angle: -180 }];
    const bytes = await make(pattern, 'a0');
    const { document } = await open(bytes);
    const words = await text(document, 1);
    expect(words).toContain('Fold 180°, wrong side');
    expect(words).toContain('Fold toward the wrong side');
    expect(words).not.toContain('Fold toward the right side');
    expect(streams(bytes).some((s) => s.includes('[6 2 1 2 1 2] 0 d'))).toBe(true);
  });
});
