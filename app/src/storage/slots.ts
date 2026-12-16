// A stored copy of a project (a "slot"): one header line, then the bytes of the .toile file.
//
//   {"slot":1,"seq":7,"name":"Shirt","modified":1765900000000,"length":1234,"crc32":305419896}\n
//   <length bytes: the .toile file>
//
// Each project has two slot files. A save writes the slot that does not have the newest good
// copy, so a crash during a write cannot damage the last save. The header has a sequence number
// (the newer copy wins), the name and time for the project list, and the length and a CRC-32 of
// the header fields and the bytes: a slot that is only partly written (also a new header over the
// bytes of an older save) does not pass the check and is not used.

export interface SlotHeader {
  /** Increases by one for each save of the project. */
  seq: number;
  name: string;
  modified: number;
  length: number;
  crc32: number;
}

export interface Slot {
  header: SlotHeader;
  bytes: Uint8Array;
}

/** The slot format. A different number is a slot that this version cannot read. */
const SLOT_FORMAT = 1;
/** The header line is shorter than this. */
const MAX_HEADER = 64 * 1024;
const NEWLINE = 0x0a;

const TABLE = (() => {
  const table = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    table[n] = c >>> 0;
  }
  return table;
})();

/** CRC-32 (the one of zip and PNG). `previous` continues the CRC of the bytes before these. */
export function crc32(bytes: Uint8Array, previous = 0): number {
  let crc = (previous ^ 0xffffffff) >>> 0;
  for (let i = 0; i < bytes.length; i++) crc = TABLE[(crc ^ bytes[i]) & 0xff] ^ (crc >>> 8);
  return (crc ^ 0xffffffff) >>> 0;
}

/** The CRC of a slot: of the header fields, then of the bytes. */
function slotCrc(header: Pick<SlotHeader, 'seq' | 'name' | 'modified'>, bytes: Uint8Array): number {
  const fields = new TextEncoder().encode(JSON.stringify([header.seq, header.name, header.modified, bytes.length]));
  return crc32(bytes, crc32(fields));
}

export function encodeSlot(header: Pick<SlotHeader, 'seq' | 'name' | 'modified'>, bytes: Uint8Array): Uint8Array {
  const line = JSON.stringify({
    slot: SLOT_FORMAT,
    seq: header.seq,
    name: header.name,
    modified: header.modified,
    length: bytes.length,
    crc32: slotCrc(header, bytes),
  });
  const head = new TextEncoder().encode(`${line}\n`);
  const data = new Uint8Array(head.length + bytes.length);
  data.set(head);
  data.set(bytes, head.length);
  return data;
}

/** The header and the bytes, or null if the slot is damaged or only partly written. */
export function decodeSlot(data: Uint8Array): Slot | null {
  const end = data.subarray(0, MAX_HEADER).indexOf(NEWLINE);
  if (end < 0) return null;
  let header: Record<string, unknown>;
  try {
    header = JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(data.subarray(0, end)));
  } catch {
    return null;
  }
  const { slot, seq, name, modified, length, crc32: crc } = header ?? {};
  const whole = (n: unknown): n is number => Number.isSafeInteger(n) && (n as number) >= 0;
  if (slot !== SLOT_FORMAT || !whole(seq) || typeof name !== 'string' || !whole(modified) || !whole(length) || !whole(crc)) {
    return null;
  }
  // A longer file is a crash between the write and the truncate: the bytes are complete.
  if (data.length < end + 1 + length) return null;
  const bytes = data.slice(end + 1, end + 1 + length);
  if (slotCrc({ seq, name, modified }, bytes) !== crc) return null;
  return { header: { seq, name, modified, length, crc32: crc }, bytes };
}
