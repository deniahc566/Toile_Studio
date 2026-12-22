// Makes a PNG app icon smaller (v2 ticket 20): 8-bit RGB or RGBA from Chromium in, a PNG with a
// palette out, or with the same pixels in true colour if a palette would change a pixel by more
// than MAX_ERROR of 255 (in premultiplied colour: what shows). No dependency. make-icons.mjs uses it.
import { crc32, deflateSync, inflateSync } from 'node:zlib';

const MAX_ERROR = 4;
const SIGNATURE = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);

/** The size, the colour type and the pixels of an 8-bit, not interlaced RGB or RGBA PNG. */
export function decodePng(file) {
  let header;
  const data = [];
  for (let at = 8; at < file.length; ) {
    const length = file.readUInt32BE(at);
    const type = file.toString('ascii', at + 4, at + 8);
    const chunk = file.subarray(at + 8, at + 8 + length);
    if (type === 'IHDR') header = chunk;
    if (type === 'IDAT') data.push(chunk);
    at += 12 + length;
  }
  const [width, height] = [header.readUInt32BE(0), header.readUInt32BE(4)];
  const [depth, colour, interlace] = [header[8], header[9], header[12]];
  if (depth !== 8 || (colour !== 2 && colour !== 6) || interlace !== 0) throw new Error('optimize-png: an 8-bit RGB or RGBA PNG, not interlaced, is expected');
  const bytes = colour === 2 ? 3 : 4;
  const stride = width * bytes;
  const raw = inflateSync(Buffer.concat(data));
  const pixels = Buffer.alloc(height * stride);
  for (let y = 0; y < height; y++) {
    const filter = raw[y * (stride + 1)];
    for (let x = 0; x < stride; x++) {
      const left = x >= bytes ? pixels[y * stride + x - bytes] : 0;
      const up = y > 0 ? pixels[(y - 1) * stride + x] : 0;
      const upLeft = y > 0 && x >= bytes ? pixels[(y - 1) * stride + x - bytes] : 0;
      const paeth = () => {
        const p = left + up - upLeft;
        const [a, b, c] = [Math.abs(p - left), Math.abs(p - up), Math.abs(p - upLeft)];
        return a <= b && a <= c ? left : b <= c ? up : upLeft;
      };
      const predicted = [0, left, up, (left + up) >> 1, filter === 4 ? paeth() : 0][filter];
      pixels[y * stride + x] = (raw[y * (stride + 1) + 1 + x] + predicted) & 255;
    }
  }
  return { width, height, colour, bytes, pixels };
}

function chunk(type, data) {
  const out = Buffer.alloc(12 + data.length);
  out.writeUInt32BE(data.length, 0);
  out.write(type, 4, 'ascii');
  data.copy(out, 8);
  out.writeUInt32BE(crc32(out.subarray(4, 8 + data.length)), 8 + data.length);
  return out;
}

/** A PNG of rows of `stride` bytes, each with the filter "none" (the smallest for flat drawings). */
function encode(width, height, colour, rows, stride, extra = []) {
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header[8] = 8;
  header[9] = colour;
  const filtered = Buffer.alloc(height * (stride + 1));
  for (let y = 0; y < height; y++) rows.copy(filtered, y * (stride + 1) + 1, y * stride, (y + 1) * stride);
  return Buffer.concat([SIGNATURE, chunk('IHDR', header), ...extra, chunk('IDAT', deflateSync(filtered, { level: 9 })), chunk('IEND', Buffer.alloc(0))]);
}

/** How far two colours look apart: the largest difference of a premultiplied channel or of alpha. */
function distance(a, b) {
  const shown = (c, i) => (c[i] * c[3]) / 255;
  return Math.max(Math.abs(shown(a, 0) - shown(b, 0)), Math.abs(shown(a, 1) - shown(b, 1)), Math.abs(shown(a, 2) - shown(b, 2)), Math.abs(a[3] - b[3]));
}

export function optimizePng(file) {
  const { width, height, colour, bytes, pixels } = decodePng(file);
  const trueColour = encode(width, height, colour, pixels, width * bytes);

  const colours = new Map(); // "r,g,b,a" → { rgba, count }
  const keys = [];
  for (let at = 0; at < pixels.length; at += bytes) {
    const rgba = [pixels[at], pixels[at + 1], pixels[at + 2], bytes === 4 ? pixels[at + 3] : 255];
    const key = rgba.join();
    keys.push(key);
    const seen = colours.get(key);
    if (seen) seen.count++;
    else colours.set(key, { rgba, count: 1 });
  }
  // The palette: the most used colours, then each time the colour that is farthest from it.
  const all = [...colours.values()].sort((a, b) => b.count - a.count);
  const palette = all.slice(0, 64).map((c) => c.rgba);
  const nearest = all.map((c) => Math.min(...palette.map((p) => distance(p, c.rgba))));
  while (palette.length < 256) {
    const farthest = nearest.indexOf(Math.max(...nearest));
    if (farthest < 0 || nearest[farthest] === 0) break;
    palette.push(all[farthest].rgba);
    all.forEach((c, i) => (nearest[i] = Math.min(nearest[i], distance(all[farthest].rgba, c.rgba))));
  }
  if (Math.max(...nearest) > MAX_ERROR) return trueColour.length < file.length ? trueColour : file;

  const index = new Map();
  for (const [key, { rgba }] of colours) {
    let best = 0;
    for (let i = 1; i < palette.length; i++) if (distance(palette[i], rgba) < distance(palette[best], rgba)) best = i;
    index.set(key, best);
  }
  const rows = Buffer.from(keys.map((key) => index.get(key)));
  const extra = [chunk('PLTE', Buffer.from(palette.flatMap((c) => c.slice(0, 3))))];
  if (palette.some((c) => c[3] < 255)) extra.push(chunk('tRNS', Buffer.from(palette.map((c) => c[3]))));
  const indexed = encode(width, height, 3, rows, width, extra);
  return indexed.length < file.length ? indexed : file;
}
