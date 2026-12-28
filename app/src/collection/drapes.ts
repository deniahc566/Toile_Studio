// The pictures of the designs of a collection (v2 ticket 12: the grid and the line sheet). A
// picture is a still of a design's kept drape (ViewportCanvas.renderDrape): no solver runs for it.
// A design that was not on screen since the project opened has no drape: `drapeDesigns` shows
// each one in turn, so only one cloth runs at a time, and keeps its drape.
import type { ColorwaySnapshot, DesignSnapshot, Engine } from '../generated/toile_web.js';
import { MockupError, pause, readPixels, waitForRest, wornList, type MockupHost, type StillCanvas } from '../mockup/render.js';

/** The part of the wasm ViewportCanvas that the pictures use (crates/web/src/drape_stills.rs). */
export interface DrapeCanvas extends StillCanvas {
  drapeFraming(engine: Engine, designs: Float64Array, yaws: Float64Array): Float64Array;
  renderDrape(
    engine: Engine,
    design: number,
    size: number,
    view: Float64Array,
    background: Uint8Array | null,
    colorway: Float64Array | null,
  ): { poll(): Uint8Array | undefined; free(): void };
}

export interface CollectionHost extends MockupHost {
  canvas(): DrapeCanvas | null;
  simulation: MockupHost['simulation'] & {
    keepShown(): Promise<void>;
    /** The cloth is in the first stage of a staged drape (v2 ticket 47): nothing is kept of it. */
    readonly staging: boolean;
  };
  /** The designs, in order. */
  designs(): readonly DesignSnapshot[];
  /** The designs worn together, from inside to outside (v2 ticket 34). */
  outfit?(): readonly number[];
  /** The design on screen has a piece on the avatar, and the device can drape it. */
  drapes(): boolean;
  show(design: number): void;
}

/** A camera for the picture of one design: `[x, y, z, distance]`. */
export type DrapeFraming = Float64Array;

/** `ids` in the order of the designs. */
function inOrder(host: CollectionHost, ids: Float64Array | number[] | undefined): number[] {
  const set = new Set<number>(ids ?? []);
  return host.designs().flatMap((design) => (set.has(design.id) ? [design.id] : []));
}

/** The designs that have a drape, in order. */
export function drapedDesigns(host: CollectionHost): number[] {
  return inOrder(host, host.engine()?.drapedDesigns());
}

/** The designs whose drape was at rest, in order: a design left before that is draped again. */
export function settledDesigns(host: CollectionHost): number[] {
  return inOrder(host, host.engine()?.settledDesigns());
}

/** The cameras of the pictures of `designs` (with drapes), all at one distance, so the designs keep their sizes. */
export function drapeFramings(host: CollectionHost, designs: number[]): Map<number, DrapeFraming> {
  const canvas = host.canvas();
  const engine = host.engine();
  if (!canvas || !engine) throw new MockupError('mockup.noView');
  if (designs.length === 0) return new Map();
  const views = canvas.drapeFraming(engine, Float64Array.from(designs), Float64Array.of(0));
  return new Map(designs.map((design, i) => [design, views.slice(4 * i, 4 * i + 4)]));
}

/** One picture from the front, `size` × `size` px, RGBA with straight alpha. */
export async function drapePicture(
  host: CollectionHost,
  design: number,
  size: number,
  framing: DrapeFraming,
  background: [number, number, number] | null,
  colorway: ColorwaySnapshot | null,
  signal: AbortSignal,
): Promise<Uint8Array> {
  // The prints and logos of the project are on the canvas.
  while (!host.imagesReady()) await pause(20, signal);
  // A turn of the browser between two pictures.
  await pause(0, signal);
  const canvas = host.canvas();
  const engine = host.engine();
  if (!canvas || !engine) throw new MockupError('mockup.noView');
  const view = Float64Array.of(...framing, 0);
  return readPixels(canvas.renderDrape(engine, design, size, view, background && Uint8Array.from(background), wornList(colorway)), signal);
}

/** Keeps the drape of the design on screen; if its cloth moves, once it is at rest. */
export async function keepShownDrape(host: CollectionHost, signal: AbortSignal): Promise<void> {
  const { simulation } = host;
  // A cloth paused in its first stage is run on too: a line sheet would lack the design.
  const moving = simulation.state === 'running' || simulation.state === 'waiting' || simulation.staging;
  if (host.drapes() && moving) await waitForRest(host, signal);
  await simulation.keepShown();
  signal.throwIfAborted();
}

/**
 * Shows the designs of `missing` one after the other, waits until each cloth is at rest and keeps
 * its drape; then shows the design that `back` names (the one that was on screen). A design with
 * nothing on the avatar is left out.
 */
export async function drapeDesigns(
  host: CollectionHost,
  missing: number[],
  signal: AbortSignal,
  onprogress: (done: number, design: number) => void,
  back: () => number,
): Promise<void> {
  // The inner garment of the outfit first: the outer one drapes over it (v2 ticket 34).
  const inner = host.outfit?.()[0];
  const order = [...missing].sort((a, b) => Number(b === inner) - Number(a === inner));
  try {
    for (const [done, design] of order.entries()) {
      signal.throwIfAborted();
      onprogress(done, design);
      host.show(design);
      // The app sends the new pattern to the views and the simulation.
      await pause(50, signal);
      if (!host.drapes()) continue;
      await waitForRest(host, signal);
      await host.simulation.keepShown();
    }
  } finally {
    host.show(back());
  }
}
