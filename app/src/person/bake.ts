// The person's textures for a glTF file (v2 ticket 22): the skin in the chosen tone, with the base
// layer as painted (JPEG), and the eyes, brows and lashes, and the hair (PNG).
import type { Pixels } from '../look/textures.js';
import { TONE_FACTORS, type SkinTone } from './choice.js';
import type { PersonSource } from './load.js';

/** The alpha of the skin texture at the edge of the base layer (scripts/make-person.py, person.wgsl). */
const LAYER_EDGE = 0.8765 * 255;

const toLinear = (c: number) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
const toSrgb = (c: number) => (c <= 0.0031308 ? c * 12.92 : 1.055 * c ** (1 / 2.4) - 0.055);

/** The skin's pixels in `tone`, opaque: the base layer keeps its color. */
export function tonedSkin(skin: Pixels, tone: SkinTone): Pixels {
  const rgba = new Uint8Array(skin.rgba);
  const tables = TONE_FACTORS[tone].map((factor) => {
    const table = new Uint8Array(256);
    for (let v = 0; v < 256; v++) table[v] = Math.round(toSrgb(Math.min(1, toLinear(v / 255) * factor)) * 255);
    return table;
  });
  for (let i = 0; i < rgba.length; i += 4) {
    if (rgba[i + 3] < LAYER_EDGE) for (let c = 0; c < 3; c++) rgba[i + c] = tables[c][rgba[i + c]];
    rgba[i + 3] = 255;
  }
  return { width: skin.width, height: skin.height, rgba };
}

/** `pixels` as an image file. */
async function encode(pixels: Pixels, type: 'image/png' | 'image/jpeg'): Promise<Uint8Array> {
  const { width, height, rgba } = pixels;
  const data = new ImageData(new Uint8ClampedArray(rgba), width, height);
  let blob: Blob;
  if (typeof OffscreenCanvas !== 'undefined') {
    const canvas = new OffscreenCanvas(width, height);
    canvas.getContext('2d')!.putImageData(data, 0, 0);
    blob = await canvas.convertToBlob({ type, quality: 0.92 });
  } else {
    const canvas = document.createElement('canvas');
    canvas.width = width;
    canvas.height = height;
    canvas.getContext('2d')!.putImageData(data, 0, 0);
    blob = await new Promise<Blob>((resolve, reject) => canvas.toBlob((made) => (made ? resolve(made) : reject(new Error('The image was not made.'))), type, 0.92));
  }
  return new Uint8Array(await blob.arrayBuffer());
}

/** The three image files of `source` for a glTF file: skin, details, hair. */
export async function personImages(source: PersonSource, tone: SkinTone): Promise<[Uint8Array, Uint8Array, Uint8Array]> {
  return Promise.all([encode(tonedSkin(source.skin, tone), 'image/jpeg'), encode(source.detail, 'image/png'), encode(source.hairTexture, 'image/png')]);
}
