// A zip of files that are stored, not compressed (PNG is compressed already): for several mockup
// images on a device without a share sheet, so no dependency for it (PKWARE's APPNOTE: local
// headers, central directory, end record; names in UTF-8, flag bit 11).

const TABLE = (() => {
  const table = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    table[n] = c >>> 0;
  }
  return table;
})();

export function crc32(bytes: Uint8Array): number {
  let c = 0xffffffff;
  for (let i = 0; i < bytes.length; i++) c = TABLE[(c ^ bytes[i]) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

/** Fields of 2 or 4 bytes, little-endian. */
function record(fields: [size: 2 | 4, value: number][]): Uint8Array<ArrayBuffer> {
  const bytes = new Uint8Array(fields.reduce((n, [size]) => n + size, 0));
  const view = new DataView(bytes.buffer);
  let at = 0;
  for (const [size, value] of fields) {
    if (size === 2) view.setUint16(at, value, true);
    else view.setUint32(at, value, true);
    at += size;
  }
  return bytes;
}

export interface ZipEntry {
  name: string;
  data: Uint8Array;
}

/** The zip file's parts (give them to a Blob). `date`: the files' modification time. */
export function zip(entries: ZipEntry[], date = new Date()): Uint8Array<ArrayBuffer>[] {
  const time = (date.getHours() << 11) | (date.getMinutes() << 5) | (date.getSeconds() >> 1);
  const day = (Math.max(0, date.getFullYear() - 1980) << 9) | ((date.getMonth() + 1) << 5) | date.getDate();
  const parts: Uint8Array<ArrayBuffer>[] = [];
  const central: Uint8Array<ArrayBuffer>[] = [];
  let offset = 0;
  const used = new Map<string, number>();
  for (const entry of entries) {
    // Two files of one name (two colorways of one name): "a.png", "a 2.png".
    const count = (used.get(entry.name) ?? 0) + 1;
    used.set(entry.name, count);
    const name = new TextEncoder().encode(count === 1 ? entry.name : entry.name.replace(/(\.[^.]*)?$/, ` ${count}$1`));
    const data = entry.data as Uint8Array<ArrayBuffer>;
    const crc = crc32(data);
    // Version 2.0, UTF-8 names, stored.
    const same: [2 | 4, number][] = [[2, 20], [2, 0x0800], [2, 0], [2, time], [2, day], [4, crc], [4, data.length], [4, data.length], [2, name.length], [2, 0]];
    const local = record([[4, 0x04034b50], ...same]);
    central.push(record([[4, 0x02014b50], [2, 20], ...same, [2, 0], [2, 0], [2, 0], [4, 0], [4, offset]]), name);
    parts.push(local, name, data);
    offset += local.length + name.length + data.length;
  }
  const size = central.reduce((n, part) => n + part.length, 0);
  const end = record([[4, 0x06054b50], [2, 0], [2, 0], [2, entries.length], [2, entries.length], [4, size], [4, offset], [2, 0]]);
  return [...parts, ...central, end];
}
