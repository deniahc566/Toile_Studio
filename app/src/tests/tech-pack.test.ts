/// <reference types="node" />
// The tech pack (v2 ticket 13): the data of the real engine, laid out and written as a PDF, read
// back by pdf.js, in both languages and on both papers. With TECH_PACK_PDF_DIR the files are kept.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import * as pdfjs from 'pdfjs-dist/legacy/build/pdf.mjs';
import { afterEach, describe, expect, it } from 'vitest';
import { addDesign } from '../design/design.js';
import { designDetails, designTemplates, fabricPresets, sizeCharts, type TechPack } from '../generated/toile_web.js';
import { engineText, locale, num, setLocale, t } from '../i18n/i18n.svelte.js';
import { allowances, techPackDoc, type Texts } from '../tech-pack/doc.js';
import { arrangeViews, pathOperators, shapeOperators } from '../tech-pack/flat.js';
import { PAGES, rgb, techPackPdf, wrapText, type PaperSize } from '../tech-pack/pdf.js';
import { openNodeEngine } from './wasm-node.js';

const here = dirname(fileURLToPath(import.meta.url));
const fontBytes = new Uint8Array(readFileSync(join(here, '../pattern-pdf/fonts/plex-sans-vi.ttf')));
const outputs = process.env.TECH_PACK_PDF_DIR;
/** A PNG header of `width` × `height` px (the engine reads only the header). */
function png(width: number, height: number): Uint8Array {
  const bytes = new Uint8Array(33);
  bytes.set([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13, 0x49, 0x48, 0x44, 0x52]);
  new DataView(bytes.buffer).setUint32(16, width);
  new DataView(bytes.buffer).setUint32(20, height);
  bytes.set([8, 6, 0, 0, 0], 24);
  return bytes;
}

const texts: Texts = { t: (key, values) => t(key, values), key: (name) => engineText({ key: name }), number: num };

afterEach(() => setLocale('en', null));

/** A new project with a design of the template, and the engine that has it. */
function open(template: string) {
  const core = openNodeEngine();
  core.dispatch({ type: 'newProject', name: 'Test' });
  const found = designTemplates().find((x) => x.id === template)!;
  const snapshot = core.dispatch(addDesign(found, sizeCharts()[0], 'Cotton'));
  return { core, snapshot, design: snapshot.project!.designs[0].id };
}

const pack = (template: string): TechPack => {
  const { core, design } = open(template);
  return core.techPack!(design);
};

async function pdfOf(data: TechPack, paper: PaperSize, name: string) {
  const doc = techPackDoc({ pack: data, texts, date: '22 December 2026', defaultFabric: { name: 'Cotton jersey', color: fabricPresets()[0].color } });
  const bytes = await techPackPdf(doc, paper, fontBytes, new Date(Date.UTC(2026, 11, 22, 12)));
  if (outputs) {
    mkdirSync(outputs, { recursive: true });
    writeFileSync(join(outputs, `${name}-${paper}-${locale()}.pdf`), bytes);
  }
  const document = await pdfjs.getDocument({ data: bytes.slice(), verbosity: 0, useSystemFonts: false }).promise;
  const pages: string[] = [];
  for (let n = 1; n <= document.numPages; n++) {
    const content = await (await document.getPage(n)).getTextContent();
    pages.push(content.items.map((item) => ('str' in item ? item.str : '')).join(' '));
  }
  return { document, pages, all: pages.join(' ') };
}

describe('a flat in the PDF', () => {
  const place = { x: 10, y: 20, scale: 2 };

  it('turns the path data of the engine into path operators at its place', () => {
    expect(pathOperators('M0.00 0.00 L1.00 2.00 C1.00 2.00 3.00 4.00 5.00 6.00 Z', place)).toBe('10 20 m\n12 24 l\n12 24 16 28 20 32 c\nh');
    expect(() => pathOperators('M0.00', place)).toThrow();
  });

  it('paints the fill and the line, and dashes a stitching', () => {
    const shape = { d: 'M0 0 L1 0', fill: null, stroke: 'detail', dash: true } as const;
    expect(shapeOperators(shape, place)).toContain('[1 0.7] 0 d');
    expect(shapeOperators(shape, place)).toContain('\nS\n');
    expect(shapeOperators({ ...shape, fill: 'paper', stroke: 'outline', dash: false }, place)).toContain('0.45 w');
    expect(shapeOperators({ ...shape, fill: 'inside', stroke: null }, place)).toContain('\nf\n');
  });

  it('puts wide drawings one over the other and narrow ones side by side', () => {
    const wide = arrangeViews([{ bounds: [-80, 0, 80, 60] }, { bounds: [-80, 0, 80, 60] }], 0, 0, 180, 250, 5);
    expect(wide.places[1].y).toBeGreaterThan(wide.places[0].y);
    const narrow = arrangeViews([{ bounds: [-25, 0, 25, 110] }, { bounds: [-25, 0, 25, 110] }], 0, 0, 180, 250, 5);
    expect(narrow.places[1].y).toBe(narrow.places[0].y);
    expect(wide.height).toBeLessThanOrEqual(250);
    expect(narrow.height).toBeLessThanOrEqual(250);
  });
});

describe('the lists', () => {
  it('wraps a text, and cuts a word that is wider than a line', () => {
    const font = { width: (text: string) => text.length };
    expect(wrapText(font, 'one two three', 1, 7)).toEqual(['one two', 'three']);
    expect(wrapText(font, 'abcdefgh', 1, 3)).toEqual(['abc', 'def', 'gh']);
    expect(wrapText(font, '', 1, 3)).toEqual(['']);
    expect(rgb('#ff0000')).toBe('1 0 0');
  });

  it('gives the usual seam allowance once and the other edges by name', () => {
    setLocale('en', null);
    const edges = [
      { edge: 'side', allowance: 10 },
      { edge: 'shoulder', allowance: 10 },
      { edge: 'hem', allowance: 20 },
    ];
    expect(allowances({ edges }, texts)).toBe('1.0 cm · Hem: 2.0 cm');
    expect(allowances({ edges: [] }, texts)).toBe('–');
  });

  it('has a text for every point of measure, template, detail and option of every design', () => {
    openNodeEngine();
    for (const template of designTemplates()) {
      const data = pack(template.id);
      for (const language of ['en', 'vi'] as const) {
        setLocale(language, null);
        const doc = techPackDoc({ pack: data, texts, date: '', defaultFabric: { name: 'x', color: '#000000' } });
        const all = JSON.stringify(doc.blocks.filter((b) => b.kind !== 'flats'));
        expect(all, `${template.id} ${language}`).not.toMatch(/(pom|designPiece|designEdge|designOption|designChoice|designTrim|detail|template|trim\.kind)\.[a-zA-Z]/);
        expect(all).not.toMatch(/\{\w+/);
      }
    }
    expect(designDetails().length).toBeGreaterThan(10);
  });
});

describe('the tech pack PDF', () => {
  it('has the chart of every size, the fabrics, the trims, the pieces and the seams of a shirt, as text', async () => {
    const data = pack('shirt');
    const { document, pages, all } = await pdfOf(data, 'a4', 'shirt');
    const page = await document.getPage(1);
    expect(page.view[2]).toBeCloseTo((PAGES.a4.width * 72) / 25.4, 1);
    expect(page.view[3]).toBeCloseTo((PAGES.a4.height * 72) / 25.4, 1);
    for (const measure of data.measures) {
      expect(all).toContain(t(`pom.${measure.name}` as never));
      expect(all).toContain(num(measure.values[0]!, 1));
    }
    for (const part of ['Points of measure', 'Fabrics', 'Cotton', 'Trims', 'Front buttons', 'Cuff button', 'Pieces', 'Left front', 'Construction', 'S1', 'Seam allowance', 'Closed with buttons, not sewn']) {
      expect(all).toContain(part);
    }
    // Page n of N on each page.
    pages.forEach((text, i) => expect(text).toContain(`Page ${i + 1} of ${pages.length}`));
  });

  it('is in Vietnamese on Letter pages', async () => {
    setLocale('vi', null);
    const { document, all } = await pdfOf(pack('a-line-skirt'), 'letter', 'skirt');
    expect((await document.getPage(1)).view[2]).toBeCloseTo((PAGES.letter.width * 72) / 25.4, 1);
    for (const part of ['Tài liệu kỹ thuật', 'Vị trí đo và thông số', 'Ngang eo', 'Dài váy, đo giữa', 'Phụ liệu', 'Khoá kéo', 'Quy cách may', 'Đường chừa may']) {
      expect(all).toContain(part);
    }
    expect(all).not.toContain('Points of measure');
  });

  it('is made for every template on both papers', async () => {
    openNodeEngine();
    for (const template of designTemplates()) {
      for (const paper of ['a4', 'letter'] as const) {
        const { pages } = await pdfOf(pack(template.id), paper, template.id);
        expect(pages.length).toBeGreaterThanOrEqual(3);
        expect(pages.length).toBeLessThanOrEqual(5);
      }
    }
  });

  it('has the prints, the logos and the colorways of the design, and keeps them in the flat', async () => {
    const { core, snapshot, design } = open('t-shirt');
    const front = snapshot.project!.pieces.find((p) => p.name === 'Front')!.id;
    const withImage = core.dispatch({ type: 'addImage', name: 'Dots', bytes: png(64, 32), usage: 'print', pieces: [front] });
    const image = withImage.project!.images[0].id;
    core.dispatch({ type: 'addLogo', image, pieces: [front] });
    const before = core.techPack!(design);
    core.dispatch({ type: 'addColorway', name: 'Sand' });
    const data = core.techPack!(design);
    expect(data.prints).toMatchObject([{ name: 'Dots', pieces: ['Front'] }]);
    expect(data.prints[0].height).toBeCloseTo(data.prints[0].width / 2, 6);
    expect(data.logos).toMatchObject([{ piece: 'Front', image: 'Dots' }]);
    expect(data.colorways).toHaveLength(2);
    // The logo is drawn on the front: more shapes than a front without it.
    const plain = pack('t-shirt');
    expect(before.views[0].shapes.length).toBeGreaterThan(plain.views[0].shapes.length);
    openNodeEngine();
    const { all } = await pdfOf(data, 'a4', 'decorated');
    for (const part of ['Prints', 'Dots', 'Logos', 'Colorways', 'Sand']) expect(all).toContain(part);
  });

  it('is not made for a design that left its template: the engine says why', () => {
    const { core, snapshot, design } = open('t-shirt');
    const point = snapshot.project!.pieces[0].points[0].id;
    core.dispatchOffTemplate!({ type: 'movePoints', points: [point], delta: { x: 5, y: 0 } });
    let thrown: unknown;
    try {
      core.techPack!(design);
    } catch (error) {
      thrown = error;
    }
    expect((thrown as { key?: string }).key).toBe('techPack.detached');
  });
});
