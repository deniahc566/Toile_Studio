// Uploads (v2 ticket 11): an image file that the user picks becomes the bytes of an `addImage`
// command. The engine keeps PNG and JPEG files of at most 4 MiB and 4096 px on each side, and
// 16 MiB for all the images of a project (imageLimits(); its messages say what is wrong).
//
// Before the engine sees it, the app makes a large image smaller: an image whose longer side is
// over UPLOAD_SIDE px, or that is too large a file, or that is not a PNG or a JPEG (a WebP, a GIF
// or a HEIC that the browser can open) is drawn again at most UPLOAD_SIDE px on its longer side:
// a PNG stays a PNG (it can have transparency: a logo), the others become a JPEG (quality 0.9).
// A phone photo (4032 × 3024 px, 3–8 MB) becomes about 0.5–1 MB. A file over MAX_UPLOAD_BYTES is
// refused at once, without reading it.
import { messageError } from '../message-error.js';

/** The longest side of an image that the app makes smaller, px. */
export const UPLOAD_SIDE = 2048;
/** The largest file that the app reads to make smaller, bytes (32 MiB). */
export const MAX_UPLOAD_BYTES = 32 * 1024 * 1024;
/** The JPEG quality of an image drawn again. */
const JPEG_QUALITY = 0.9;

/** What the app gives the engine: the name (the file's, without its extension) and the bytes. */
export interface Upload {
  name: string;
  bytes: Uint8Array;
}

/** Megabytes (MiB) with one decimal, as the engine's messages give them. */
export function megabytes(bytes: number): number {
  return Math.round((bytes / (1024 * 1024)) * 10) / 10;
}

/** The name of an upload: the file name without its extension, or "Image" if that is empty. */
export function uploadName(fileName: string, fallback: string): string {
  const name = fileName.replace(/\.[^.]*$/, '').trim();
  return name || fallback;
}

/** The size of an image of `width` × `height` px with its longer side at most `side`. */
export function fitSide(width: number, height: number, side: number): { width: number; height: number } {
  const scale = Math.min(1, side / Math.max(width, height, 1));
  return { width: Math.max(1, Math.round(width * scale)), height: Math.max(1, Math.round(height * scale)) };
}

/** The format of a file from its first bytes: "png", "jpeg", or null. */
export function sniffFormat(bytes: Uint8Array): 'png' | 'jpeg' | null {
  if (bytes.length >= 8 && bytes[0] === 0x89 && bytes[1] === 0x50 && bytes[2] === 0x4e && bytes[3] === 0x47) return 'png';
  if (bytes.length >= 3 && bytes[0] === 0xff && bytes[1] === 0xd8 && bytes[2] === 0xff) return 'jpeg';
  return null;
}

/**
 * True if the app draws the image again before the engine sees it: it is not a PNG or a JPEG, its
 * longer side is over UPLOAD_SIDE, or the file is over `maxBytes`.
 */
export function needsRedraw(format: 'png' | 'jpeg' | null, width: number, height: number, size: number, maxBytes: number): boolean {
  return format === null || Math.max(width, height) > UPLOAD_SIDE || size > maxBytes;
}

/** Draws a bitmap at `width` × `height` and encodes it. */
async function redraw(bitmap: ImageBitmap, width: number, height: number, type: 'image/png' | 'image/jpeg'): Promise<Uint8Array> {
  let blob: Blob | null;
  if (typeof OffscreenCanvas !== 'undefined') {
    const canvas = new OffscreenCanvas(width, height);
    const context = canvas.getContext('2d');
    if (!context) throw new Error('No 2D context to draw the image.');
    context.imageSmoothingQuality = 'high';
    context.drawImage(bitmap, 0, 0, width, height);
    blob = await canvas.convertToBlob({ type, quality: JPEG_QUALITY });
  } else {
    const canvas = document.createElement('canvas');
    canvas.width = width;
    canvas.height = height;
    const context = canvas.getContext('2d');
    if (!context) throw new Error('No 2D context to draw the image.');
    context.imageSmoothingQuality = 'high';
    context.drawImage(bitmap, 0, 0, width, height);
    blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, type, JPEG_QUALITY));
  }
  if (!blob) throw new Error('The image could not be encoded.');
  return new Uint8Array(await blob.arrayBuffer());
}

/**
 * The upload of a file: its bytes as they are, or the image drawn again smaller (see above).
 * Throws a message error ("uploads.fileTooLarge") for a file over MAX_UPLOAD_BYTES. A file that
 * the browser cannot open as an image goes to the engine as it is: the engine says that it is not
 * a PNG or a JPEG.
 */
export async function prepareUpload(file: Blob & { name: string }, maxBytes: number, fallbackName: string): Promise<Upload> {
  const name = uploadName(file.name, fallbackName);
  if (file.size > MAX_UPLOAD_BYTES) {
    throw messageError('uploads.fileTooLarge', { size: megabytes(file.size), max: megabytes(MAX_UPLOAD_BYTES) });
  }
  const bytes = new Uint8Array(await file.arrayBuffer());
  const format = sniffFormat(bytes);
  let bitmap: ImageBitmap;
  try {
    bitmap = await createImageBitmap(file);
  } catch {
    return { name, bytes };
  }
  try {
    if (!needsRedraw(format, bitmap.width, bitmap.height, bytes.length, maxBytes)) return { name, bytes };
    const size = fitSide(bitmap.width, bitmap.height, UPLOAD_SIDE);
    // A PNG, and a WebP, GIF or AVIF (they can have transparency), become a PNG; the others a JPEG.
    const transparent = format === 'png' || (format === null && /webp|gif|avif/.test(file.type));
    return { name, bytes: await redraw(bitmap, size.width, size.height, transparent ? 'image/png' : 'image/jpeg') };
  } finally {
    bitmap.close();
  }
}
