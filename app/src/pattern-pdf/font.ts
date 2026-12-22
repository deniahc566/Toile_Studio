// The font of the pattern PDF (v2 ticket 09): a TrueType file (IBM Plex Sans Regular, cut to the
// characters of `scripts/build-pattern-font.py`: ASCII, Latin-1 and every Vietnamese letter) is
// embedded as a CID font with the identity encoding, so a character is its glyph number and the
// tone marks of Vietnamese need no special rule. The text is NFC (one code point per letter with its
// marks), which is how the catalogs have it. A ToUnicode map keeps the text selectable and
// searchable. The glyph widths come from the font's own table.

import { num, ref, type ObjectId, type PdfWriter } from './pdf.js';

interface Table {
  offset: number;
  length: number;
}

export class PdfFont {
  readonly unitsPerEm: number;
  readonly ascent: number;
  readonly descent: number;
  readonly bbox: [number, number, number, number];
  readonly #bytes: Uint8Array;
  readonly #view: DataView;
  readonly #cmap = new Map<number, number>();
  readonly #advance: number[] = [];
  /** The glyphs written so far, with their code point, for the widths and the ToUnicode map. */
  readonly #used = new Map<number, number>();

  constructor(bytes: Uint8Array) {
    this.#bytes = bytes;
    this.#view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    const tables = this.#tables();
    const need = (tag: string): Table => {
      const table = tables.get(tag);
      if (!table) throw new Error(`The font has no ${tag} table.`);
      return table;
    };
    const head = need('head');
    this.unitsPerEm = this.#view.getUint16(head.offset + 18);
    this.bbox = [
      this.#view.getInt16(head.offset + 36),
      this.#view.getInt16(head.offset + 38),
      this.#view.getInt16(head.offset + 40),
      this.#view.getInt16(head.offset + 42),
    ];
    const hhea = need('hhea');
    this.ascent = this.#view.getInt16(hhea.offset + 4);
    this.descent = this.#view.getInt16(hhea.offset + 6);
    const metrics = this.#view.getUint16(hhea.offset + 34);
    const hmtx = need('hmtx');
    for (let i = 0; i < metrics; i++) this.#advance.push(this.#view.getUint16(hmtx.offset + 4 * i));
    this.#readCmap(need('cmap'));
  }

  #tables(): Map<string, Table> {
    const count = this.#view.getUint16(4);
    const tables = new Map<string, Table>();
    for (let i = 0; i < count; i++) {
      const at = 12 + 16 * i;
      const tag = String.fromCharCode(...this.#bytes.subarray(at, at + 4));
      tables.set(tag, { offset: this.#view.getUint32(at + 8), length: this.#view.getUint32(at + 12) });
    }
    return tables;
  }

  /** Reads a Unicode cmap, format 4 (the basic plane) or 12. */
  #readCmap(cmap: Table): void {
    const view = this.#view;
    const count = view.getUint16(cmap.offset + 2);
    let best: { offset: number; rank: number } | null = null;
    for (let i = 0; i < count; i++) {
      const platform = view.getUint16(cmap.offset + 4 + 8 * i);
      const encoding = view.getUint16(cmap.offset + 6 + 8 * i);
      const offset = cmap.offset + view.getUint32(cmap.offset + 8 + 8 * i);
      const format = view.getUint16(offset);
      const unicode = (platform === 3 && (encoding === 1 || encoding === 10)) || platform === 0;
      if (!unicode || (format !== 4 && format !== 12)) continue;
      const rank = format === 12 ? 2 : 1;
      if (!best || rank > best.rank) best = { offset, rank };
    }
    if (!best) throw new Error('The font has no Unicode character map.');
    const at = best.offset;
    if (view.getUint16(at) === 12) {
      const groups = view.getUint32(at + 12);
      for (let g = 0; g < groups; g++) {
        const base = at + 16 + 12 * g;
        const [first, last, glyph] = [view.getUint32(base), view.getUint32(base + 4), view.getUint32(base + 8)];
        for (let c = first; c <= last; c++) this.#cmap.set(c, glyph + c - first);
      }
      return;
    }
    const segments = view.getUint16(at + 6) / 2;
    const ends = at + 14;
    const starts = ends + 2 * segments + 2;
    const deltas = starts + 2 * segments;
    const ranges = deltas + 2 * segments;
    for (let s = 0; s < segments; s++) {
      const [end, start] = [view.getUint16(ends + 2 * s), view.getUint16(starts + 2 * s)];
      const delta = view.getUint16(deltas + 2 * s);
      const range = view.getUint16(ranges + 2 * s);
      for (let c = start; c <= end && c !== 0xffff; c++) {
        let glyph: number;
        if (range === 0) glyph = (c + delta) & 0xffff;
        else {
          const place = ranges + 2 * s + range + 2 * (c - start);
          const raw = view.getUint16(place);
          glyph = raw === 0 ? 0 : (raw + delta) & 0xffff;
        }
        if (glyph !== 0) this.#cmap.set(c, glyph);
      }
    }
  }

  /** True if the font has a glyph for the code point. */
  has(codePoint: number): boolean {
    return this.#cmap.has(codePoint);
  }

  /** The glyph numbers of a text (NFC); a character that the font lacks gives "?" (or a blank). */
  glyphs(text: string): number[] {
    const out: number[] = [];
    for (const char of text.normalize('NFC')) {
      let code = char.codePointAt(0)!;
      if (!this.#cmap.has(code)) code = this.#cmap.has(0x3f) ? 0x3f : 0x20;
      out.push(this.#cmap.get(code) ?? 0);
      this.#used.set(this.#cmap.get(code) ?? 0, code);
    }
    return out;
  }

  /** The advance of a glyph in thousandths of an em. */
  #width(glyph: number): number {
    const units = this.#advance[Math.min(glyph, this.#advance.length - 1)] ?? 0;
    return (units * 1000) / this.unitsPerEm;
  }

  /** The width of the text at this size (the unit of the size). */
  width(text: string, size: number): number {
    let total = 0;
    for (const glyph of this.glyphs(text)) total += this.#width(glyph);
    return (total * size) / 1000;
  }

  /** The text as a PDF hex string of 2-byte glyph numbers: `<0041004F>`. */
  hex(text: string): string {
    return `<${this.glyphs(text)
      .map((glyph) => glyph.toString(16).padStart(4, '0'))
      .join('')}>`;
  }

  /** Writes the font into the file as the object `id` (call it after all the text is made, for the widths and the ToUnicode map). */
  async embed(writer: PdfWriter, name: string, id: ObjectId): Promise<void> {
    const fontFile = await writer.addStream(`/Length1 ${this.#bytes.length}`, this.#bytes);
    const [x0, y0, x1, y1] = this.bbox.map((v) => Math.round((v * 1000) / this.unitsPerEm));
    const scale = (v: number) => Math.round((v * 1000) / this.unitsPerEm);
    const descriptor = writer.add(
      `<< /Type /FontDescriptor /FontName /${name} /Flags 4 /FontBBox [${x0} ${y0} ${x1} ${y1}] /ItalicAngle 0 /Ascent ${scale(this.ascent)} /Descent ${scale(this.descent)} /CapHeight ${scale(698)} /StemV 80 /FontFile2 ${ref(fontFile)} >>`,
    );
    const glyphs = [...this.#used.keys()].sort((a, b) => a - b);
    const widths = glyphs.map((glyph) => `${glyph} [${num(this.#width(glyph))}]`).join(' ');
    const cid = writer.add(
      `<< /Type /Font /Subtype /CIDFontType2 /BaseFont /${name} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor ${ref(descriptor)} /DW 500 /W [${widths}] /CIDToGIDMap /Identity >>`,
    );
    const hex4 = (value: number) => value.toString(16).padStart(4, '0');
    const rows = glyphs.map((glyph) => `<${hex4(glyph)}> <${hex4(this.#used.get(glyph)!)}>`);
    let map = '';
    for (let i = 0; i < rows.length; i += 100) {
      const chunk = rows.slice(i, i + 100);
      map += `${chunk.length} beginbfchar\n${chunk.join('\n')}\nendbfchar\n`;
    }
    const toUnicode = await writer.addStream(
      '',
      `/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n${map}endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend`,
    );
    writer.set(
      id,
      `<< /Type /Font /Subtype /Type0 /BaseFont /${name} /Encoding /Identity-H /DescendantFonts [${ref(cid)}] /ToUnicode ${ref(toUnicode)} >>`,
    );
  }
}
