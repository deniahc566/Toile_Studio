// The pictures from the 3D view (v2 ticket 10): wait until the cloth is at rest, then draw and
// read back one image after the other (ViewportCanvas.renderMockup, crates/web/src/mockup.rs).
import type { ClothSync, ColorwaySnapshot, Engine } from '../generated/toile_web.js';
import type { MessageKey } from '../i18n/i18n.svelte.js';
import type { SimulationState } from '../viewport/simulation.svelte.js';

/** The camera of a set of images or of a turn: level, at `distance` metres from (x, y, z). */
export type MockupFraming = Float64Array;

/** One image. */
export interface MockupShot {
  /** Width and height, px. */
  size: number;
  /** Degrees around the garment: 0 from the front, 90 from its left side, 180 from the back. */
  yaw: number;
  framing: MockupFraming;
  /** With the avatar, or without it (a ghost mannequin). */
  avatar: boolean;
  /** sRGB bytes, or null: transparent. */
  background: [number, number, number] | null;
  /** The look of a colorway, or null: the look of the view. */
  colorway: ColorwaySnapshot | null;
}

/** The part of the wasm ViewportCanvas that the export uses (crates/web/src/mockup.rs). */
export interface StillCanvas {
  readonly hasCloth: boolean;
  clothSync(engine: Engine): ClothSync;
  readClothPositions(): Promise<Float32Array>;
  mockupFraming(positions: Float32Array, avatar: boolean, yaws: Float64Array): Float64Array;
  renderMockup(
    size: number,
    view: Float64Array,
    avatar: boolean,
    background: Uint8Array | null,
    colorway: Float64Array | null,
  ): { poll(): Uint8Array | undefined; free(): void };
  endMockups(): void;
}

/** What the export needs from the app. */
export interface MockupHost {
  canvas(): StillCanvas | null;
  engine(): Engine | null;
  /** The canvas has the pixels of the project's images (prints, logos). */
  imagesReady(): boolean;
  simulation: { readonly state: SimulationState; readonly errorKey: MessageKey | null; play(): void };
}

/** An export that cannot go on, with the text for the user. */
export class MockupError extends Error {
  constructor(readonly key: MessageKey) {
    super(key);
  }
}

/** Waits `ms`; throws the signal's reason if it aborts meanwhile. */
export async function pause(ms: number, signal: AbortSignal): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, ms));
  signal.throwIfAborted();
}

/** The canvas that draws now. */
export function stillCanvas(host: MockupHost): StillCanvas {
  const canvas = host.canvas();
  if (!canvas) throw new MockupError('mockup.noView');
  return canvas;
}

/**
 * Resolves when the drape is at rest: the cloth of the current pattern, still, with the images of
 * its prints and logos. It starts a cloth that does not run.
 */
export async function waitForRest(host: MockupHost, signal: AbortSignal, every = 100): Promise<void> {
  signal.throwIfAborted();
  // Twice in a row: a change from just before reaches the simulation in the next turn.
  for (let still = 0; still < 2; ) {
    const canvas = stillCanvas(host);
    const engine = host.engine();
    const { simulation } = host;
    if (simulation.errorKey) throw new MockupError(simulation.errorKey);
    if (simulation.state === 'off' || simulation.state === 'paused') simulation.play();
    const rest = simulation.state === 'rest' && canvas.hasCloth && !!engine && canvas.clothSync(engine) === 'current' && host.imagesReady();
    still = rest ? still + 1 : 0;
    await pause(every, signal);
  }
}

/** The look of a colorway as the canvas takes it: `[piece, fabric, print]` for each piece. */
export function wornList(colorway: ColorwaySnapshot | null): Float64Array | null {
  return colorway && Float64Array.from(colorway.pieces.flatMap(({ piece, fabric, print }) => [piece, fabric ?? -1, print ?? -1]));
}

/** Draws one image: width × height × 4 bytes, RGBA with straight alpha. */
export async function renderShot(host: MockupHost, shot: MockupShot, signal: AbortSignal): Promise<Uint8Array> {
  const { size, framing, yaw, avatar, background, colorway } = shot;
  const read = stillCanvas(host).renderMockup(
    size,
    Float64Array.of(...framing, yaw),
    avatar,
    background && Uint8Array.from(background),
    wornList(colorway),
  );
  return readPixels(read, signal);
}

/** The pixels of an image that the canvas draws, once the GPU gave them. */
export async function readPixels(read: { poll(): Uint8Array | undefined; free(): void }, signal: AbortSignal): Promise<Uint8Array> {
  try {
    for (;;) {
      await pause(4, signal);
      const pixels = read.poll();
      if (pixels) return pixels;
    }
  } finally {
    read.free();
  }
}

/** The camera of a set of images or of a turn (`yaws`, degrees), square. */
export async function framingOf(host: MockupHost, avatar: boolean, yaws: number[], signal: AbortSignal): Promise<MockupFraming> {
  const positions = await stillCanvas(host).readClothPositions();
  signal.throwIfAborted();
  return stillCanvas(host).mockupFraming(positions, avatar, new Float64Array(yaws));
}

/** Puts `pixels` (RGBA) on `canvas`, which gets their size. */
export function paint(canvas: HTMLCanvasElement, pixels: Uint8Array, size: number): void {
  if (canvas.width !== size) canvas.width = size;
  if (canvas.height !== size) canvas.height = size;
  const context = canvas.getContext('2d');
  if (!context) throw new MockupError('mockup.failed');
  context.putImageData(new ImageData(new Uint8ClampedArray(pixels.buffer as ArrayBuffer, pixels.byteOffset, pixels.byteLength), size, size), 0, 0);
}
