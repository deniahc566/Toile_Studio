// What Export › Mockup and Export › Video make (v2 ticket 10): the views of a set of images, one
// set per colorway, their file names, and the angles of a turntable. Pure.
import { projectFileName } from '../export.js';
import type { ColorwaySnapshot } from '../generated/toile_web.js';

export const VIEWS = ['front', 'back', 'side'] as const;
export type MockupView = (typeof VIEWS)[number];
/** Degrees around the garment (MockupShot.yaw): the side view shows the avatar's left side. */
export const VIEW_YAWS: Record<MockupView, number> = { front: 0, back: 180, side: 90 };

/** 'shaded': white, darker toward the corners (final pictures). */
export type Background = 'white' | 'shaded' | 'theme' | 'transparent';

/** The light set-ups of a final picture, in the order of `toile_render::studio`. */
export const LIGHTS = ['softbox', 'window', 'dramatic'] as const;
export type LightSetup = (typeof LIGHTS)[number];
/** The samples of a final image, and of a frame of a final video. */
export const FINAL_SAMPLES = 64;
export const FINAL_VIDEO_SAMPLES = 24;

/** A turn: 6 s at 30 frames a second. */
export const TURN_SECONDS = 6;
export const TURN_FPS = 30;

/** The angles of the frames of a turn, degrees. The first frame follows the last, so it loops. */
export function turnYaws(frames = TURN_SECONDS * TURN_FPS): number[] {
  return Array.from({ length: frames }, (_, i) => (i * 360) / frames);
}

/** One image of a set: a view in a colorway (null: the project has none, or only the look now). */
export interface ImagePlan {
  view: MockupView;
  colorway: ColorwaySnapshot | null;
}

/** The images of a set: the three views in each colorway (`all`), or in the look of the view. */
export function imagePlans(colorways: readonly ColorwaySnapshot[], all: boolean): ImagePlan[] {
  const list = all && colorways.length > 1 ? colorways : [null];
  return list.flatMap((colorway) => VIEWS.map((view) => ({ view, colorway })));
}

/** "Summer tee - Navy - front.png": the parts after the project's name, safe for a file system. */
export function mockupFileName(project: string, parts: string[], extension: string): string {
  const safe = (part: string, length: number) => projectFileName(part, 'x').slice(0, -2).slice(0, length).trim();
  return `${[safe(project, 60), ...parts.filter(Boolean).map((part) => safe(part, 40))].join(' - ')}.${extension}`;
}

/** The sRGB bytes of a CSS color as the browser computes it ("rgb(245, 240, 230)" or "#f5f0e6"). */
export function colorBytes(css: string): [number, number, number] {
  const hex = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})/i.exec(css.trim());
  if (hex) return [parseInt(hex[1], 16), parseInt(hex[2], 16), parseInt(hex[3], 16)];
  const rgb = /^rgba?\(\s*([\d.]+)[\s,]+([\d.]+)[\s,]+([\d.]+)/i.exec(css.trim());
  if (!rgb) throw new Error(`Not a color: "${css}"`);
  return [Math.round(Number(rgb[1])), Math.round(Number(rgb[2])), Math.round(Number(rgb[3]))];
}
