// An MP4 file with one H.264 video track (v2 ticket 10), from the chunks of a WebCodecs
// VideoEncoder with `avc: { format: 'avc' }` (ISO/IEC 14496-12, the boxes; 14496-15, avc1 and
// avcC). `moov` comes before `mdat`, so a player can start before it has the whole file. Its own,
// small code in place of a library (mp4-muxer, mediabunny): one track, constant frame rate, no
// audio, no streaming.

/** One encoded frame, in decoding order (the order the encoder gave them). */
export interface VideoSample {
  data: Uint8Array;
  key: boolean;
  /** When it shows, in frames from the start. */
  frame: number;
}

export interface VideoTrack {
  width: number;
  height: number;
  fps: number;
  samples: VideoSample[];
  /** avcC: the encoder's `decoderConfig.description`. */
  description: Uint8Array;
  colorSpace?: VideoColorSpaceInit;
}

/** Time units in one frame. */
const TICKS = 1000;

type Part = Uint8Array | number[];

function join(parts: Part[]): Uint8Array<ArrayBuffer> {
  const bytes = new Uint8Array(parts.reduce((n, part) => n + part.length, 0));
  let at = 0;
  for (const part of parts) {
    bytes.set(part, at);
    at += part.length;
  }
  return bytes;
}

const u16 = (v: number) => [(v >>> 8) & 255, v & 255];
const u32 = (v: number) => [(v >>> 24) & 255, (v >>> 16) & 255, (v >>> 8) & 255, v & 255];
const ascii = (s: string) => [...s].map((c) => c.charCodeAt(0));
const zeros = (n: number) => new Array<number>(n).fill(0);
/** The identity transform of mvhd and tkhd. */
const MATRIX = [0x10000, 0, 0, 0, 0x10000, 0, 0, 0, 0x40000000].flatMap(u32);

function box(type: string, ...parts: Part[]): Uint8Array<ArrayBuffer> {
  const size = 8 + parts.reduce((n, part) => n + part.length, 0);
  return join([u32(size), ascii(type), ...parts]);
}

/** A box with a version and flags. */
const full = (type: string, version: number, flags: number, ...parts: Part[]) => box(type, u32(((version << 24) | flags) >>> 0), ...parts);

// ISO/IEC 23091-2 code points.
const PRIMARIES: Record<string, number> = { bt709: 1, bt470bg: 5, smpte170m: 6 };
const TRANSFER: Record<string, number> = { bt709: 1, smpte170m: 6, 'iec61966-2-1': 13 };
const MATRICES: Record<string, number> = { rgb: 0, bt709: 1, bt470bg: 5, smpte170m: 6 };

/** The colors of the video, if the encoder says them, so a player shows the garment's color. */
function colr(space: VideoColorSpaceInit | undefined): Part {
  const primaries = PRIMARIES[space?.primaries ?? ''];
  const transfer = TRANSFER[space?.transfer ?? ''];
  const matrix = MATRICES[space?.matrix ?? ''];
  if (primaries === undefined || transfer === undefined || matrix === undefined) return [];
  return box('colr', ascii('nclx'), u16(primaries), u16(transfer), u16(matrix), [space?.fullRange ? 128 : 0]);
}

export function muxMp4({ width, height, fps, samples, description, colorSpace }: VideoTrack): Uint8Array<ArrayBuffer> {
  const count = samples.length;
  const timescale = fps * TICKS;
  const duration = count * TICKS;
  const ftyp = box('ftyp', ascii('isom'), u32(512), ascii('isomiso2avc1mp41'));
  // How much later each frame shows than it is decoded (0 without reordered frames).
  const offsets = samples.map((sample, i) => (sample.frame - i) * TICKS);
  const avc1 = box(
    'avc1',
    zeros(6),
    u16(1),
    zeros(16),
    u16(width),
    u16(height),
    u32(0x480000),
    u32(0x480000),
    zeros(4),
    u16(1),
    zeros(32),
    u16(24),
    u16(0xffff),
    box('avcC', description),
    colr(colorSpace),
  );
  const moov = (dataAt: number) => {
    const stbl = box(
      'stbl',
      full('stsd', 0, 0, u32(1), avc1),
      full('stts', 0, 0, u32(1), u32(count), u32(TICKS)),
      offsets.some((o) => o !== 0) ? full('ctts', 1, 0, u32(count), offsets.flatMap((o) => [...u32(1), ...u32(o >>> 0)])) : [],
      full('stss', 0, 0, u32(samples.filter((s) => s.key).length), samples.flatMap((s, i) => (s.key ? u32(i + 1) : []))),
      // One chunk with every sample.
      full('stsc', 0, 0, u32(1), u32(1), u32(count), u32(1)),
      full('stsz', 0, 0, u32(0), u32(count), samples.flatMap((s) => u32(s.data.length))),
      full('stco', 0, 0, u32(1), u32(dataAt)),
    );
    const minf = box('minf', full('vmhd', 0, 1, zeros(8)), box('dinf', full('dref', 0, 0, u32(1), full('url ', 0, 1))), stbl);
    const mdia = box(
      'mdia',
      // Language "und".
      full('mdhd', 0, 0, u32(0), u32(0), u32(timescale), u32(duration), u16(0x55c4), u16(0)),
      full('hdlr', 0, 0, u32(0), ascii('vide'), zeros(12), ascii('Toile\0')),
      minf,
    );
    const tkhd = full('tkhd', 0, 3, u32(0), u32(0), u32(1), u32(0), u32(duration), zeros(16), MATRIX, u32(width * 0x10000), u32(height * 0x10000));
    const mvhd = full('mvhd', 0, 0, u32(0), u32(0), u32(timescale), u32(duration), u32(0x10000), u16(0x100), zeros(10), MATRIX, zeros(24), u32(2));
    return box('moov', mvhd, box('trak', tkhd, mdia));
  };
  // The offset of the data does not change the size of moov.
  const dataAt = ftyp.length + moov(0).length + 8;
  const size = samples.reduce((n, s) => n + s.data.length, 0);
  return join([ftyp, moov(dataAt), u32(size + 8), ascii('mdat'), ...samples.map((s) => s.data)]);
}
