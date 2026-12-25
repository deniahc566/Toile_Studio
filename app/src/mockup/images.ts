// The images of Export › Mockup (v2 ticket 10): the front, the back and the side of the draped
// garment as PNG files, in each colorway.
import type { ColorwaySnapshot } from '../generated/toile_web.js';
import { VIEWS, VIEW_YAWS, imagePlans, mockupFileName } from './plan.js';
import type { MockupView } from './plan.js';
import { MockupError, framingOf, keepDrape, paint, renderShot, waitForRest, type FinalLook, type MockupHost, type MockupShot } from './render.js';
import { Clock } from './clock.js';

export interface ImageChoice {
  /** With the avatar, or a ghost mannequin. */
  avatar: boolean;
  /** sRGB bytes, or null: transparent. */
  background: [number, number, number] | null;
  /** Width and height, px. */
  size: number;
  /** Every colorway, or only the look of the view. */
  allColorways: boolean;
  /** Final pictures (v2 ticket 32), or null: quick ones. */
  final: FinalLook | null;
}

/** One PNG file of the set. */
export interface MockupImage {
  file: File;
  view: MockupView;
  /** The colorway's name, or null. */
  colorway: string | null;
}

export interface ImageRequest {
  project: string;
  colorways: readonly ColorwaySnapshot[];
  choice: ImageChoice;
  /** The name of each view in the file names (the language in use). */
  viewNames: Record<MockupView, string>;
}

/** What the export does now. */
export type Progress =
  | { phase: 'waiting' }
  /** The finer cloth of a final picture settles: `part` of its longest time is done. */
  | { phase: 'fine'; part: number }
  /** The finer cloth could not be made: the pictures show the cloth as it is. */
  | { phase: 'coarse' }
  /** `done` of `total` images or frames; `part` of the next one (0 to 1) and, once it is known, the seconds that the rest takes. */
  | { phase: 'working'; done: number; total: number; part?: number; secondsLeft?: number };

/**
 * Before the first picture: with final pictures, keeps the drape for them. Returns the clock of
 * the time left, which starts here.
 */
export async function prepareDrape(host: MockupHost, final: FinalLook | null, signal: AbortSignal, onprogress: (progress: Progress) => void): Promise<Clock> {
  // No time for this part: how long the cloth takes to come to rest is not known.
  if (final && !(await keepDrape(host, final.fine, signal, (part) => onprogress({ phase: 'fine', part })))) onprogress({ phase: 'coarse' });
  return new Clock();
}

/** `canvas` as a PNG file's bytes. */
export function pngBlob(canvas: HTMLCanvasElement): Promise<Blob> {
  return new Promise((resolve, reject) => canvas.toBlob((blob) => (blob ? resolve(blob) : reject(new MockupError('mockup.failed'))), 'image/png'));
}

/** Waits for the cloth, then draws and encodes each image. */
export async function makeImages(
  host: MockupHost,
  { project, colorways, choice, viewNames }: ImageRequest,
  signal: AbortSignal,
  onprogress: (progress: Progress) => void,
  encode: (pixels: Uint8Array, size: number) => Promise<Blob> = encodePng,
): Promise<MockupImage[]> {
  onprogress({ phase: 'waiting' });
  await waitForRest(host, signal);
  const plans = imagePlans(colorways, choice.allColorways);
  // With one colorway or none, its name is not in the file names.
  const named = colorways.length > 1;
  const active = colorways.find((colorway) => colorway.active) ?? null;
  const images: MockupImage[] = [];
  onprogress({ phase: 'working', done: 0, total: plans.length });
  const framing = await framingOf(host, choice.avatar, VIEWS.map((view) => VIEW_YAWS[view]), signal);
  try {
    const clock = await prepareDrape(host, choice.final, signal, onprogress);
    for (const { view, colorway } of plans) {
      const shot: MockupShot = {
        size: choice.size,
        yaw: VIEW_YAWS[view],
        framing,
        avatar: choice.avatar,
        background: choice.background,
        colorway: colorway && !colorway.active ? colorway : null,
        final: choice.final,
      };
      const pixels = await renderShot(host, shot, signal, (sample) => {
        const part = sample / choice.final!.samples;
        onprogress({ phase: 'working', done: images.length, total: plans.length, part, secondsLeft: clock.left((images.length + part) / plans.length) });
      });
      const name = named ? ((colorway ?? active)?.name ?? null) : null;
      const file = mockupFileName(project, [name ?? '', viewNames[view]], 'png');
      images.push({ file: new File([await encode(pixels, choice.size)], file, { type: 'image/png' }), view, colorway: name });
      onprogress({ phase: 'working', done: images.length, total: plans.length });
      signal.throwIfAborted();
    }
  } finally {
    host.canvas()?.endMockups();
  }
  return images;
}

async function encodePng(pixels: Uint8Array, size: number): Promise<Blob> {
  const canvas = document.createElement('canvas');
  paint(canvas, pixels, size);
  return pngBlob(canvas);
}
