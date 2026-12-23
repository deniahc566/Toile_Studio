// The pixels of the project's images for the 3D view (v2 ticket 11). The engine keeps each image
// as its file (PNG or JPEG); the canvas needs RGBA pixels (ViewportCanvas.setImage, which makes
// the mip levels). The browser decodes the file here, at most TEXTURE_SIDE px on its longer side
// (WebGL2 has textures of 2048 px or more on every device).
//
// `ImageTextures` keeps the decoded pixels of each image ID (an image never changes: a new upload
// has a new ID), so a new canvas (WebGL2 context lost, the pane shown again) gets them at once.
import { fitSide } from './uploads.js';

/** The longest side of a texture, px. */
export const TEXTURE_SIDE = 2048;

/** The pixels of an image: width × height × 4 bytes, sRGB, not premultiplied. */
export interface Pixels {
  width: number;
  height: number;
  rgba: Uint8Array;
}

/** Decodes an image file to its pixels, at most TEXTURE_SIDE px on its longer side. */
export async function decodeImage(bytes: Uint8Array, format: 'png' | 'jpeg'): Promise<Pixels> {
  const blob = new Blob([bytes as BlobPart], { type: format === 'png' ? 'image/png' : 'image/jpeg' });
  const full = await createImageBitmap(blob, { premultiplyAlpha: 'none', colorSpaceConversion: 'none' });
  const { width, height } = fitSide(full.width, full.height, TEXTURE_SIDE);
  try {
    let context: OffscreenCanvasRenderingContext2D | CanvasRenderingContext2D | null;
    if (typeof OffscreenCanvas !== 'undefined') {
      context = new OffscreenCanvas(width, height).getContext('2d', { willReadFrequently: true });
    } else {
      const canvas = document.createElement('canvas');
      canvas.width = width;
      canvas.height = height;
      context = canvas.getContext('2d', { willReadFrequently: true });
    }
    if (!context) throw new Error('No 2D context to decode the image.');
    context.imageSmoothingQuality = 'high';
    context.drawImage(full, 0, 0, width, height);
    const data = context.getImageData(0, 0, width, height).data;
    return { width, height, rgba: new Uint8Array(data.buffer, data.byteOffset, data.byteLength) };
  } finally {
    full.close();
  }
}

/** The image of the project that the 3D view needs: its ID and how to get its file. */
export interface WantedImage {
  id: number;
  format: 'png' | 'jpeg';
  bytes: () => Uint8Array | undefined;
}

/** The decoded pixels of the project's images, by image ID. */
export class ImageTextures {
  #pixels = new Map<number, Promise<Pixels | null>>();
  #decode: typeof decodeImage;

  constructor(decode: typeof decodeImage = decodeImage) {
    this.#decode = decode;
  }

  /** The pixels of an image (decoded once); null if it cannot be decoded (its print does not show). */
  pixels(image: WantedImage): Promise<Pixels | null> {
    let pixels = this.#pixels.get(image.id);
    if (!pixels) {
      const bytes = image.bytes();
      pixels = bytes
        ? this.#decode(bytes, image.format).catch((error: unknown) => {
            console.warn(`Image ${image.id} could not be decoded:`, error);
            return null;
          })
        : Promise.resolve(null);
      this.#pixels.set(image.id, pixels);
    }
    return pixels;
  }

  /** Forgets the images that are not in `ids` (the project does not have them any more). */
  keep(ids: Iterable<number>): void {
    const kept = new Set(ids);
    for (const id of this.#pixels.keys()) if (!kept.has(id)) this.#pixels.delete(id);
  }
}
