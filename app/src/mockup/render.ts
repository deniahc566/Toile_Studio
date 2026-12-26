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
  /** A final picture (v2 ticket 32) in this light, or null: a quick one, as the view draws. */
  final: FinalLook | null;
}

/** How a final picture is made (crates/web/src/studio.rs). */
export interface FinalLook {
  /** The light set-up (LIGHTS in plan.ts). */
  light: number;
  /** The samples whose mean is the picture. */
  samples: number;
  /** Mesh the cloth again, finer, and let it settle first (fine.ts). */
  fine: boolean;
  /** Shade the background toward its corners. */
  gradient: boolean;
}

/** The pixels of an image on their way from the GPU (MockupRead, crates/web/src/mockup.rs). */
export interface PixelRead {
  poll(): Uint8Array | undefined;
  /** The same as a promise, where the browser can (WebGPU): it needs no timer. */
  arrive?(): Promise<Uint8Array> | undefined;
  /** A final picture: the samples that are drawn once this read is there. */
  readonly done?: number;
  free(): void;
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
  ): PixelRead;
  endMockups(): void;
  readonly studioSupported: boolean;
  studioDrape(): Promise<boolean>;
  readonly fineNeedsWorker: boolean;
  startFine(engine: Engine, worker?: Worker | null): number;
  stepFine(stop: boolean): Float64Array;
  keepFine(): Promise<boolean>;
  dropFine(): void;
  renderFinal(
    engine: Engine,
    size: number,
    view: Float64Array,
    avatar: boolean,
    background: Uint8Array | null,
    gradient: boolean,
    colorway: Float64Array | null,
    light: number,
    samples: number,
  ): PixelRead;
}

/** What the export needs from the app. */
export interface MockupHost {
  canvas(): StillCanvas | null;
  engine(): Engine | null;
  /** The canvas has the pixels of the project's images (prints, logos). */
  imagesReady(): boolean;
  simulation: {
    readonly state: SimulationState;
    readonly errorKey: MessageKey | null;
    /** The inner garment of an outfit that drapes first, or cannot (v2 ticket 34). */
    readonly under?: string | null;
    readonly underFailed?: string | null;
    play(): void;
  };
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

/** `work`, or the signal's reason as soon as it aborts (`work` is then let go). */
export function orAbort<T>(work: Promise<T>, signal: AbortSignal): Promise<T> {
  return new Promise((resolve, reject) => {
    const abort = () => reject(signal.reason);
    if (signal.aborted) return abort();
    signal.addEventListener('abort', abort, { once: true });
    work.then(resolve, reject).finally(() => signal.removeEventListener('abort', abort));
  });
}

let ticker: Worker | null = null;

/**
 * Gives the browser a turn of `ms`. In a hidden tab the page's timers come only once a second or
 * less, so a worker's timer times the turn (a worker's are not slowed, and the wait costs no CPU).
 */
export function turn(ms: number): Promise<void> {
  return new Promise((resolve) => {
    if (typeof document === 'undefined' || !document.hidden || typeof Worker === 'undefined') return void setTimeout(resolve, ms);
    ticker ??= new Worker(new URL('./ticker.js', import.meta.url), { type: 'module', name: 'ticker' });
    const channel = new MessageChannel();
    channel.port1.onmessage = () => {
      channel.port1.close();
      resolve();
    };
    ticker.postMessage(ms, [channel.port2]);
  });
}

/**
 * Keeps the screen on (an iPad stops the work when it locks), where the browser can; returns what
 * lets it go. The browser takes the lock away from a hidden page, so it asks again when the page
 * shows.
 */
export function keepScreenOn(): () => void {
  let lock: WakeLockSentinel | undefined;
  let over = false;
  const ask = async () => {
    if (over || document.visibilityState !== 'visible') return;
    try {
      lock = await navigator.wakeLock?.request('screen');
      if (over) await lock?.release();
    } catch {
      // Refused (low battery): the export goes on.
    }
  };
  const shown = () => void ask();
  document.addEventListener('visibilitychange', shown);
  void ask();
  return () => {
    over = true;
    document.removeEventListener('visibilitychange', shown);
    void lock?.release();
  };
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
    if (simulation.underFailed) throw new MockupError('mockup.underFailed');
    if (simulation.state === 'off' || simulation.state === 'paused') simulation.play();
    const rest = simulation.state === 'rest' && canvas.hasCloth && !!engine && canvas.clothSync(engine) === 'current' && host.imagesReady()
      // Not the inner garment of an outfit alone (v2 ticket 34).
      && !simulation.under && engine.outfitWaits?.() === undefined;
    still = rest ? still + 1 : 0;
    await pause(every, signal);
  }
}

/** The look of a colorway as the canvas takes it: `[piece, fabric, print]` for each piece. */
export function wornList(colorway: ColorwaySnapshot | null): Float64Array | null {
  return colorway && Float64Array.from(colorway.pieces.flatMap(({ piece, fabric, print }) => [piece, fabric ?? -1, print ?? -1]));
}

/**
 * Draws one image: width × height × 4 bytes, RGBA with straight alpha. A final picture takes its
 * samples one after the other (`onsample` after each); `keepDrape` must have run.
 */
export async function renderShot(host: MockupHost, shot: MockupShot, signal: AbortSignal, onsample: (done: number) => void = () => {}): Promise<Uint8Array> {
  const { size, framing, yaw, avatar, background, colorway, final } = shot;
  const view = Float64Array.of(...framing, yaw);
  const color = background && Uint8Array.from(background);
  const worn = wornList(colorway);
  if (!final) return readPixels(stillCanvas(host).renderMockup(size, view, avatar, color, worn), signal);
  for (;;) {
    const engine = host.engine();
    if (!engine) throw new MockupError('mockup.noView');
    // A few samples for each call: one wait for all of them.
    const read = stillCanvas(host).renderFinal(engine, size, view, avatar, color, final.gradient, worn, final.light, final.samples);
    const done = read.done ?? final.samples;
    const pixels = await readPixels(read, signal);
    onsample(done);
    if (pixels.length > 0) return pixels;
  }
}

/**
 * Keeps the drape as it is now for the final pictures; with a finer cloth (`fine`), that cloth's
 * drape in its place. Returns false if the finer cloth could not be made: the pictures then show
 * the cloth as it is.
 */
export async function keepDrape(host: MockupHost, fine: boolean, signal: AbortSignal, onfine: (share: number) => void): Promise<boolean> {
  const kept = await stillCanvas(host).studioDrape();
  signal.throwIfAborted();
  if (!kept) throw new MockupError('mockup.failed');
  if (!fine) return true;
  const engine = host.engine();
  if (!engine) throw new MockupError('mockup.noView');
  try {
    const { settleFine } = await import('./fine.js');
    signal.throwIfAborted();
    await settleFine(stillCanvas(host), engine, signal, onfine);
  } catch (error) {
    signal.throwIfAborted();
    console.warn('Toile: no finer cloth', error);
    return false;
  }
  return true;
}

/** The pixels of an image that the canvas draws, once the GPU gave them. */
export async function readPixels(read: PixelRead, signal: AbortSignal): Promise<Uint8Array> {
  try {
    const arrives = read.arrive?.();
    if (arrives) {
      const pixels = await arrives;
      signal.throwIfAborted();
      return pixels;
    }
    for (;;) {
      await turn(4);
      signal.throwIfAborted();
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
