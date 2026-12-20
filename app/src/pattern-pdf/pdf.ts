// A small PDF 1.4 writer (v2 ticket 09): objects, streams, the cross-reference table. It has what the
// pattern needs (lines, text in an embedded TrueType font, pages with a clip) and nothing else, so
// the code that loads when the user exports stays small. Numbers in the file are ASCII; a stream
// is compressed with Flate when the browser has CompressionStream (all that run Toile do).

const encoder = new TextEncoder();

/** An object of the file: its number. `ref(n)` is "n 0 R". */
export type ObjectId = number;

export function ref(id: ObjectId): string {
  return `${id} 0 R`;
}

/** A number as PDF writes it: at most 3 decimals, no exponent, no "-0". */
export function num(value: number): string {
  if (!Number.isFinite(value)) throw new Error(`The PDF cannot hold ${value}.`);
  const text = value.toFixed(3);
  if (text.includes('.')) {
    const trimmed = text.replace(/0+$/, '').replace(/\.$/, '');
    return trimmed === '-0' ? '0' : trimmed;
  }
  return text;
}

/** A text string: a literal for ASCII, else UTF-16BE in hex (with its byte order mark). */
export function textString(text: string): string {
  // eslint-disable-next-line no-control-regex
  if (/^[\x20-\x7e]*$/.test(text)) return `(${text.replace(/([\\()])/g, '\\$1')})`;
  let hex = 'FEFF';
  for (let i = 0; i < text.length; i++) hex += text.charCodeAt(i).toString(16).padStart(4, '0').toUpperCase();
  return `<${hex}>`;
}

/** The date of a PDF info dictionary: D:YYYYMMDDHHmmSSZ (UTC). */
export function pdfDate(date: Date): string {
  const p = (value: number, length = 2) => String(value).padStart(length, '0');
  return `D:${p(date.getUTCFullYear(), 4)}${p(date.getUTCMonth() + 1)}${p(date.getUTCDate())}${p(date.getUTCHours())}${p(date.getUTCMinutes())}${p(date.getUTCSeconds())}Z`;
}

/** Flate (zlib) of the bytes, or the bytes as they are where the browser cannot compress. */
export async function deflate(data: Uint8Array): Promise<Uint8Array | null> {
  if (typeof CompressionStream === 'undefined') return null;
  const stream = new CompressionStream('deflate');
  const writer = stream.writable.getWriter();
  void writer.write(data as Uint8Array<ArrayBuffer>).catch(() => {});
  void writer.close().catch(() => {});
  const chunks: Uint8Array[] = [];
  const reader = stream.readable.getReader();
  let length = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    chunks.push(value);
    length += value.length;
  }
  const out = new Uint8Array(length);
  let at = 0;
  for (const chunk of chunks) {
    out.set(chunk, at);
    at += chunk.length;
  }
  return out;
}

export class PdfWriter {
  /** The body of each object (index = number - 1), set when it is made. */
  readonly #bodies: (Uint8Array | null)[] = [];

  /** A number for an object that is written later (a page needs the number of its parent). */
  reserve(): ObjectId {
    this.#bodies.push(null);
    return this.#bodies.length;
  }

  /** Writes the object `id`: a dictionary, an array, a number, whatever the text says. */
  set(id: ObjectId, body: string): void {
    this.#bodies[id - 1] = encoder.encode(body);
  }

  /** Adds an object and gives its number. */
  add(body: string): ObjectId {
    const id = this.reserve();
    this.set(id, body);
    return id;
  }

  /** Writes the stream object `id`: `entries` are the dictionary entries without /Length and /Filter. */
  async setStream(id: ObjectId, entries: string, data: Uint8Array, compress = true): Promise<void> {
    const packed = compress ? await deflate(data) : null;
    const bytes = packed ?? data;
    const head = encoder.encode(`<< ${entries}${packed ? ' /Filter /FlateDecode' : ''} /Length ${bytes.length} >>\nstream\n`);
    const tail = encoder.encode('\nendstream');
    const body = new Uint8Array(head.length + bytes.length + tail.length);
    body.set(head, 0);
    body.set(bytes, head.length);
    body.set(tail, head.length + bytes.length);
    this.#bodies[id - 1] = body;
  }

  async addStream(entries: string, data: Uint8Array | string, compress = true): Promise<ObjectId> {
    const id = this.reserve();
    await this.setStream(id, entries, typeof data === 'string' ? encoder.encode(data) : data, compress);
    return id;
  }

  /** The file: header, objects, cross-reference table, trailer. `root` is the catalog, `info` the document information. */
  finish(root: ObjectId, info: ObjectId | null, fileId: string): Uint8Array {
    const parts: Uint8Array[] = [];
    let length = 0;
    const push = (bytes: Uint8Array) => {
      parts.push(bytes);
      length += bytes.length;
    };
    // The second line has bytes above 127, so a tool knows the file is binary.
    push(new Uint8Array([...encoder.encode('%PDF-1.4\n%'), 0xe2, 0xe3, 0xcf, 0xd3, 0x0a]));
    const offsets: number[] = [];
    this.#bodies.forEach((body, index) => {
      if (body === null) throw new Error(`The PDF object ${index + 1} was reserved and never written.`);
      offsets.push(length);
      push(encoder.encode(`${index + 1} 0 obj\n`));
      push(body);
      push(encoder.encode('\nendobj\n'));
    });
    const count = this.#bodies.length + 1;
    const xref = length;
    let table = `xref\n0 ${count}\n0000000000 65535 f \n`;
    for (const offset of offsets) table += `${String(offset).padStart(10, '0')} 00000 n \n`;
    table += `trailer\n<< /Size ${count} /Root ${ref(root)}${info === null ? '' : ` /Info ${ref(info)}`} /ID [<${fileId}> <${fileId}>] >>\nstartxref\n${xref}\n%%EOF\n`;
    push(encoder.encode(table));
    const file = new Uint8Array(length);
    let at = 0;
    for (const part of parts) {
      file.set(part, at);
      at += part.length;
    }
    return file;
  }
}
