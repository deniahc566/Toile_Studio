// A WebM file with one VP8 or VP9 video track (v2 ticket 10), for a browser that cannot encode
// H.264: from the chunks of a WebCodecs VideoEncoder (the Matroska elements of RFC 9559). One
// cluster per key frame, and the cues before them, so a player can seek.
import type { VideoSample } from './mp4.js';

export interface WebmTrack {
  width: number;
  height: number;
  fps: number;
  codecId: 'V_VP8' | 'V_VP9';
  samples: VideoSample[];
}

function join(parts: (Uint8Array | number[])[]): Uint8Array<ArrayBuffer> {
  const bytes = new Uint8Array(parts.reduce((n, part) => n + part.length, 0));
  let at = 0;
  for (const part of parts) {
    bytes.set(part, at);
    at += part.length;
  }
  return bytes;
}

/** A number in `n` bytes, big-endian. */
function bytes(value: number, n: number): number[] {
  const out = new Array<number>(n);
  for (let i = n - 1; i >= 0; i--) {
    out[i] = value % 256;
    value = Math.floor(value / 256);
  }
  return out;
}

/** An element: its ID, its size (always 4 bytes of variable-size integer) and its data. */
function element(id: number, ...parts: (Uint8Array | number[])[]): Uint8Array<ArrayBuffer> {
  const size = parts.reduce((n, part) => n + part.length, 0);
  const idBytes = bytes(id, id > 0xffffff ? 4 : id > 0xffff ? 3 : id > 0xff ? 2 : 1);
  return join([idBytes, bytes(size + 0x10000000, 4), ...parts]);
}

const uint = (id: number, value: number) => element(id, bytes(value, value > 0xffffffff ? 8 : 4));
const text = (id: number, value: string) => element(id, [...value].map((c) => c.charCodeAt(0)));
function float(id: number, value: number) {
  const data = new Uint8Array(8);
  new DataView(data.buffer).setFloat64(0, value);
  return element(id, data);
}

export function muxWebm({ width, height, fps, codecId, samples }: WebmTrack): Uint8Array<ArrayBuffer> {
  const ms = (frame: number) => Math.round((frame * 1000) / fps);
  const header = element(0x1a45dfa3, uint(0x4286, 1), uint(0x42f7, 1), uint(0x42f2, 4), uint(0x42f3, 8), text(0x4282, 'webm'), uint(0x4287, 4), uint(0x4285, 2));
  const info = element(0x1549a966, uint(0x2ad7b1, 1_000_000), text(0x4d80, 'Toile'), text(0x5741, 'Toile'), float(0x4489, ms(samples.length)));
  const video = element(0xe0, uint(0xb0, width), uint(0xba, height));
  const tracks = element(0x1654ae6b, element(0xae, uint(0xd7, 1), uint(0x73c5, 1), uint(0x83, 1), uint(0x9c, 0), text(0x86, codecId), video));

  // One cluster from each key frame to the next.
  const groups: VideoSample[][] = [];
  for (const sample of samples) {
    if (sample.key || groups.length === 0) groups.push([]);
    groups[groups.length - 1].push(sample);
  }
  const clusters = groups.map((group) => {
    const start = ms(group[0].frame);
    const blocks = group.map((s) => element(0xa3, [0x81, ...bytes((ms(s.frame) - start) & 0xffff, 2), s.key ? 0x80 : 0], s.data));
    return { start, data: element(0x1f43b675, uint(0xe7, start), ...blocks) };
  });
  // The positions are from the start of the segment's data; in 8 bytes, so they do not change the
  // size of the cues.
  const cues = (first: number) => {
    let at = first;
    const points = clusters.map((cluster) => {
      const point = element(0xbb, uint(0xb3, cluster.start), element(0xb7, uint(0xf7, 1), element(0xf1, bytes(at, 8))));
      at += cluster.data.length;
      return point;
    });
    return element(0x1c53bb6b, ...points);
  };
  const first = info.length + tracks.length + cues(0).length;
  return join([header, element(0x18538067, info, tracks, cues(first), ...clusters.map((c) => c.data))]);
}
