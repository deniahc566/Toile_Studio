// The cloth simulation as the UI sees it (ticket 13). Rust (crates/web/src/simulation.rs) owns the
// cloth on the GPU and the 3D view draws it; this class runs it:
// - Simulate builds the cloth from the meshes of the pieces placed on the avatar (ticket 14: each
//   starts where the 3D view shows it; meshing runs while the simulation is on), then steps it
//   once per animation frame (only when the GPU finished the last frame, so a slow
//   GPU gives slow motion, never a growing queue) until it comes to rest: the GPU measures the
//   motion every few frames and the reading comes back without waiting. Then the frames stop.
// - The seams between the placed pieces sew them together (ticket 16; a sewn piece has no pins).
// - It pauses while the page is hidden, and builds the cloth again (at its first position) when
//   a piece's placement, fabric or grainline changes, a piece is placed or removed from the
//   avatar, or a seam between placed pieces is added, removed or changed (a fabric color change
//   only recolors it, ticket 18).
// - An edit of the pattern while the cloth simulates (ticket 19): the mesh worker meshes the edited
//   piece again while the cloth goes on; when the new mesh is there (clothSync says "remesh"), the
//   cloth's state is read back from the GPU once (the cloth holds still for the frame or two that
//   takes), and the cloth is built from the new meshes and goes on from that state (Rust moves it
//   to the new mesh: toile_sim::carry_state). A cloth at rest simulates again.
// - While it runs (or is at rest), the user can take the cloth and pull it (ticket 17,
//   viewport-input.ts): a drag wakes a cloth at rest, and the release lets it fall back.
// - Without WebGPU (ticket 41) the same steps run on the CPU in the cloth worker (cloth-worker.ts):
//   stepCloth() sends a step and takes the frame that came back, so the frame time is the CPU's.
//   While both steps are out the loop asks for no animation frame: each frame that comes back wakes it.
//   The worker measures its own time for a frame once per cloth (cpuFrameMs; cpu-speed.ts).
// - The design editor (v2 ticket 04) has no Simulate button: `live()` starts the cloth after each
//   change, and each change goes on from the drape (clothSync "remesh" or "refabric": a design made
//   again keeps its pieces, its seams are drafted again). At rest the frames stop (no GPU or CPU
//   work) until the next change or drag.
// The cloth is not part of the project: nothing here is saved or undone.
import type { ClothCarried, ClothDrag, ClothInfo, ClothMotion, ClothSync, Engine, LabCantilever } from '../generated/toile_web.js';
import { isApple } from '../shortcuts.js';
import { keyOf, t, type MessageKey } from '../i18n/i18n.svelte.js';

/** "off": no cloth. "waiting": Simulate was pressed, the meshes (or the avatar's collision field) are being made. */
export type SimulationState = 'off' | 'waiting' | 'running' | 'paused' | 'rest';

/** The part of the wasm ViewportCanvas that the simulation uses. */
export interface ClothCanvas {
  readonly hasCloth: boolean;
  /** The cloth is in the first stage of a staged drape (v2 ticket 47). */
  readonly clothStaging: boolean;
  buildCloth(engine: Engine): ClothInfo;
  clothSync(engine: Engine): ClothSync;
  /** Keeps the cloth as the drape of its design (v2 ticket 12). The cloth can be removed at once. */
  keepDrape(engine: Engine): Promise<boolean>;
  /** Reads the cloth's state for a re-mesh (ticket 19); the next buildCloth goes on from it. */
  readClothState(): Promise<boolean>;
  clearCloth(): void;
  stepCloth(): boolean;
  clothMotion(): ClothMotion;
  wakeCloth(): void;
  resetCloth(): void;
  // Test hooks.
  stepClothFrames(frames: number): void;
  readClothPositions(): Promise<Float32Array>;
  clothReference(frames: number): Float32Array;
  clothReferenceContacts(): { found: number; touching: number };
  labCantilever(key: string, warp: boolean, frames: number): Promise<LabCantilever>;
  clothBodyDistances(positions: Float32Array): Float32Array;
  clothSeamGaps(positions: Float32Array): Float32Array;
  clothCollarOff(positions: Float32Array): number;
  clothSlots?(): Float32Array;
  clothDrag?(): ClothDrag | null;
}

/** What the simulation needs from the 3D view (ViewportView). */
export interface SimulationHost {
  readonly wasm: ClothCanvas | null;
  beforeFrame: (() => { draw: boolean; more: boolean }) | null;
  requestFrame(): void;
  /** The cloth drag (ticket 17): the simulation says when a press can take the cloth. */
  cloth?: { draggable(): boolean; moved(): void } | null;
  /** Starts what the cloth waits for: the avatar's collision field (ticket 29: the first Simulate) and, without WebGPU, the cloth worker (ticket 41). */
  prepareSimulation?(): void;
  /** The simulation is off: no field is made for the avatars to come (ticket 44) until it asks again. */
  releaseSimulation?(): void;
  /** The field or the cloth worker was asked for and is not ready yet. */
  readonly pending?: boolean;
}

/** The designs of the project, for a garment that is worn over another one (v2 ticket 34). */
export interface OutfitHost {
  /** The design on screen. */
  shown(): { id: number; name: string } | null;
  name(design: number): string;
  show(design: number): void;
  /** A number that each change of the project by a command changes. */
  revision(): number;
}

/** Turns meshing on while the simulation needs meshes (MeshStore). */
export interface MeshNeed {
  setNeeded(needed: boolean): void;
}

/** The frame time in the status bar changes at most this often, ms. */
const FRAME_TIME_INTERVAL = 250;

/** The status text while the avatar's collision field is made (the first Simulate, ticket 29): a key of the catalogs. */
export const preparingLabel: MessageKey = 'cloth.preparing';

/** The labels of the states in the status bar (keys of the catalogs). */
export const simulationLabels: Record<SimulationState, MessageKey> = {
  off: 'cloth.off',
  waiting: 'cloth.meshing',
  running: 'cloth.simulating',
  paused: 'cloth.paused',
  rest: 'cloth.rest',
};

/** The Simulate shortcut: Shift+Space (Space alone pans the 2D view), on the page or a canvas. */
export function isSimulateShortcut(event: KeyboardEvent): boolean {
  return (
    event.code === 'Space' &&
    event.shiftKey &&
    !event.ctrlKey &&
    !event.metaKey &&
    !event.altKey &&
    (event.target === document.body || event.target instanceof HTMLCanvasElement)
  );
}

/** The hint of the Simulate shortcut. */
export function simulateShortcutLabel(apple = isApple): string {
  return apple ? '⇧Space' : 'Shift+Space';
}

/** The results of the browser test's GPU vs CPU check (window.__toileSimulation.compare). */
export interface Comparison {
  frames: number;
  vertices: number;
  /** The largest distance between a GPU and a CPU vertex, m. */
  maxDifference: number;
  /** The largest distance a vertex moved from its first position (CPU), m. */
  maxMove: number;
  /** With a drag (tickets 17 and 34): the distance of the held vertex with the largest share from its target at the first position and after the frames (CPU), m, and how many vertices the drag holds. */
  drag: { before: number; after: number; held: number } | null;
  /** The cloth's contacts with itself in the frames (ticket 46, CPU): the most found in a frame, and the most that pushed at the end of one. */
  contacts: { found: number; touching: number };
}

/** How far the seams of the cloth are open (window.__toileSimulation.seams), metres. */
export interface SeamGaps {
  /** The sewn pairs of points (springs). */
  springs: number;
  /** The largest distance between two sewn points. */
  maxGap: number;
  /** The mean distance between two sewn points. */
  meanGap: number;
}

/** The cloth's vertices (window.__toileSimulation.slots): per slot its position (m) and where it is in the pattern. */
export interface ClothSlots {
  /** x, y, z per slot, metres. */
  positions: number[];
  /** Pattern x, y (mm) and the piece's index in the cloth, per slot. */
  pattern: number[];
}

/** Where the cloth is against the body (window.__toileSimulation.contact), metres. */
export interface BodyContact {
  vertices: number;
  /** The nearest a vertex is to the body or the floor in the solver's field. */
  field: number;
  /** The nearest a vertex is to the true body surface (negative: inside). */
  body: number;
  /** Vertices within their contact distance (+ 0.5 mm) of the body or the floor. */
  touching: number;
}

export class Simulation {
  state: SimulationState = $state('off');
  /** The cloth's vertex count (0 without a cloth). */
  vertices = $state(0);
  /** The time between two simulated frames, ms (a running average), or null. */
  frameMs: number | null = $state(null);
  /** Why the cloth cannot be simulated: a key of the catalogs, or null. */
  errorKey: MessageKey | null = $state(null);
  /** Without WebGPU (ticket 41): the CPU solver's time for one frame of this cloth, ms, once measured; else null. */
  cpuFrameMs: number | null = $state(null);
  /** The name of the inner garment that drapes first, while it does (v2 ticket 34). */
  under: string | null = $state(null);
  /** The name of the inner garment whose drape cannot be used: the outer one waits. */
  underFailed: string | null = $state(null);
  /** The inner garment that was draped last, and the project's revision then. */
  #tried: { inner: number; revision: number } | null = null;
  #outfit: OutfitHost | null;

  /** Why the cloth cannot be simulated, for the user in the language in use, or null. */
  get error(): string | null {
    return this.errorKey && t(this.errorKey);
  }

  #host: SimulationHost;
  #engine: () => Engine | null;
  #meshes: MeshNeed;
  /** The canvas the cloth was built on (a new canvas has none). */
  #canvas: ClothCanvas | null = null;
  #hidden = false;
  #lastStep = 0;
  #average = 0;
  #shown = 0;
  #frames = 0;
  /** The cloth's state is being read for a re-mesh (ticket 19). */
  #remeshing = false;
  /** Cloths built, and how the last one went on from the cloth before (ticket 19; the test hook). */
  #builds = 0;
  #carried: ClothCarried | null = null;
  #pieces = 0;
  /** The drape of the design left behind is being read (v2 ticket 12): the next cloth waits for it, as it may be that design again. */
  #keeping: Promise<unknown> | null = null;
  /** The design editor's cloth: see `live`. */
  #live = false;
  /** The fastest vertex in the motion readings since the last build, m/s (the test hook). */
  #fastest = 0;

  constructor(host: SimulationHost, engine: () => Engine | null, meshes: MeshNeed, outfit: OutfitHost | null = null) {
    this.#outfit = outfit;
    this.#host = host;
    this.#engine = engine;
    this.#meshes = meshes;
    host.beforeFrame = () => this.#frame();
    host.cloth = {
      draggable: () => (this.state === 'running' || this.state === 'rest') && this.#current() !== null,
      // A drag (or its release) moves a cloth at rest again.
      moved: () => {
        if (this.state === 'rest') this.play();
      },
    };
  }

  /** The status bar text: "Preparing the avatar" while the first Simulate waits for the collision field. */
  get label(): string {
    if (this.under !== null) return t('cloth.under', { name: this.under });
    if (this.underFailed !== null) return t('cloth.underFailed', { name: this.underFailed });
    return t(this.state === 'waiting' && this.#host.pending ? preparingLabel : simulationLabels[this.state]);
  }

  /** The cloth is in the first stage of a staged drape (v2 ticket 47): nothing is kept of it. */
  get staging(): boolean {
    return this.#current()?.clothStaging ?? false;
  }

  /** Running or about to run (the Simulate button shows Pause). */
  get running(): boolean {
    return this.state === 'running' || this.state === 'waiting';
  }

  get hasCloth(): boolean {
    return this.state !== 'off' && this.state !== 'waiting';
  }

  /** Simulate, or pause. */
  toggle(): void {
    if (this.running) this.pause();
    else this.play();
  }

  play(): void {
    if (this.running) return;
    this.errorKey = null;
    const canvas = this.#current();
    if (canvas) {
      canvas.wakeCloth();
      this.#run();
      return;
    }
    this.state = 'waiting';
    // The field is made while the meshes are (the first Simulate only; the view keeps it).
    this.#host.prepareSimulation?.();
    this.#meshes.setNeeded(true);
    this.sync();
  }

  /**
   * The design editor (v2 ticket 04): the cloth is always on. Called after each change of the
   * project while the device can simulate a piece on the avatar: starts the cloth if it is off or
   * paused (a change then goes on from its drape: `sync`). Not after an error of the device. Until
   * `live(false)` (another screen), a cloth built again runs, also one that was at rest and starts
   * from its placement (another detail).
   */
  live(on = true): void {
    this.#live = on;
    if (!on) return;
    if (this.errorKey === 'simulation.cannotRun' || this.errorKey === 'simulation.stopped') return;
    if (this.state === 'off' || this.state === 'paused') this.play();
  }

  pause(): void {
    if (this.state === 'waiting') this.#off();
    else if (this.state === 'running') this.state = 'paused';
  }

  /** Puts the cloth back at its first position, paused. */
  reset(): void {
    const canvas = this.#current();
    if (!canvas || !this.hasCloth) return;
    canvas.resetCloth();
    this.state = 'paused';
    this.#frames = 0;
    this.#host.requestFrame();
  }

  /** The meshes or the project changed: builds the cloth again if its meshes changed. */
  sync(): void {
    if (this.state === 'off' || this.#keeping) return;
    const canvas = this.#host.wasm;
    const engine = this.#engine();
    if (!canvas || !engine) return;
    const sync = canvas.clothSync(engine);
    if (sync === 'under') {
      this.#waitUnder(engine);
      return;
    }
    this.underFailed = null;
    if (sync === 'switch') {
      this.#switch(canvas, engine);
      return;
    }
    const fresh = canvas !== this.#canvas || !canvas.hasCloth;
    // Wait for the meshes, or for the avatar's collision field (ticket 15; a frame of the 3D view
    // calls sync again when it comes).
    if (sync === 'body') this.#host.prepareSimulation?.();
    if ((sync === 'meshing' || sync === 'body') && (fresh || this.state === 'waiting')) {
      this.state = 'waiting';
      return;
    }
    // Only meshes changed (ticket 19): go on from the cloth's state.
    // Only the fabric or grainline changed (ticket 30): the same.
    const goesOn = sync === 'remesh' || sync === 'refabric';
    if (goesOn && !fresh && this.state !== 'waiting') void this.#remesh(canvas);
    else if (sync === 'rebuild' || goesOn || (fresh && sync === 'current')) this.#build(canvas, engine);
  }

  /**
   * Another design is on screen (v2 ticket 12): keeps the cloth as the drape of its design and
   * removes it. The new design's cloth then goes on from that design's last drape.
   */
  #switch(canvas: ClothCanvas, engine: Engine) {
    this.#keeping = this.#keep(canvas, engine).then(() => {
      this.#keeping = null;
      this.sync();
    });
    canvas.clearCloth();
    this.vertices = 0;
    this.cpuFrameMs = null;
    if (this.state !== 'paused') this.state = 'waiting';
    this.#host.requestFrame();
  }

  #keep(canvas: ClothCanvas, engine: Engine): Promise<void> {
    return canvas.keepDrape(engine).then(
      () => {},
      // Then the design starts from its placement again.
      (error: unknown) => console.warn(error),
    );
  }

  /**
   * Keeps the cloth of the design on screen as its drape now (v2 ticket 12: the pictures of the
   * collection are made from the drapes).
   */
  async keepShown(): Promise<void> {
    const canvas = this.#current();
    const engine = this.#engine();
    if (canvas && engine) await this.#keep(canvas, engine);
  }

  /** Reads the cloth's state, then builds the cloth from the meshes then, going on from it. */
  async #remesh(canvas: ClothCanvas) {
    if (this.#remeshing) return;
    this.#remeshing = true;
    try {
      await canvas.readClothState();
    } catch (error) {
      // Then the cloth starts again at its first position.
      console.warn(error);
    } finally {
      this.#remeshing = false;
    }
    const engine = this.#engine();
    if (this.state === 'off' || this.state === 'waiting' || !engine || this.#host.wasm !== canvas || this.#current() !== canvas) return;
    // The meshes may have changed again meanwhile; a piece being meshed waits for its mesh (the
    // cloth goes on, and the state that came back is dropped at its next step).
    const sync = canvas.clothSync(engine);
    if (sync === 'remesh' || sync === 'refabric' || sync === 'rebuild') this.#build(canvas, engine, true);
    // The garment underneath changed: it drapes again first.
    else if (sync === 'under') this.sync();
    // Else the next animation frame steps it again (without WebGPU no frame of the worker is on
    // its way to wake the loop: the read held the cloth).
    else this.#host.requestFrame();
  }

  /** The outer garment of an outfit waits for the drape of the inner one (v2 ticket 34). */
  #waitUnder(engine: Engine) {
    // Paused stays paused: Simulate starts the inner garment.
    if (this.under !== null || this.state === 'paused' || !this.#outfit) return;
    this.state = 'waiting';
    const inner = engine.outfitWaits?.();
    if (inner === undefined) return;
    // Just draped, and still of no use: once is enough, until the project changes.
    if (this.#tried?.inner === inner && this.#tried.revision === this.#outfit.revision()) {
      this.underFailed = this.#outfit.name(inner);
      return;
    }
    void this.#drapeUnder(this.#outfit, inner);
  }

  /**
   * Shows the inner garment until its cloth is at rest (or cannot be simulated), keeps its drape
   * and comes back. Any act of the person ends it where it is: a change, another design, Pause,
   * a touch or a key on a view or in a field.
   */
  async #drapeUnder(outfit: OutfitHost, inner: number) {
    const outer = outfit.shown();
    if (!outer) return;
    this.under = outfit.name(inner);
    this.underFailed = null;
    let touched = false;
    const act = (event: Event) => {
      if (event.target instanceof Element && event.target.closest('.view, input, textarea')) touched = true;
    };
    window.addEventListener('pointerdown', act, true);
    window.addEventListener('keydown', act, true);
    try {
      // After the sync that found it.
      await Promise.resolve();
      outfit.show(inner);
      const revision = outfit.revision();
      const left = () => touched || this.state === 'paused' || outfit.shown()?.id !== inner || outfit.revision() !== revision;
      while (!left()) {
        const canvas = this.#current();
        const engine = this.#engine();
        const failed = this.errorKey !== null;
        if (!failed) {
          if (this.state === 'off') this.play();
          if (this.state !== 'rest' || !canvas || !engine || canvas.clothSync(engine) !== 'current') {
            await new Promise((resolve) => setTimeout(resolve, 100));
            continue;
          }
          await this.keepShown();
          if (left()) return;
        }
        // Still "under" while the outer design comes back, so that it starts nothing new.
        outfit.show(outer.id);
        this.#tried = { inner, revision: outfit.revision() };
        this.under = null;
        // The inner garment's error is not the outer one's.
        this.errorKey = null;
        if (this.state === 'off') this.play();
        else this.sync();
        return;
      }
    } finally {
      this.under = null;
      window.removeEventListener('pointerdown', act, true);
      window.removeEventListener('keydown', act, true);
    }
  }

  /** Pauses while the page is hidden. Returns a function that stops listening. */
  attach(): () => void {
    const onVisibility = () => {
      this.#hidden = document.visibilityState === 'hidden';
      this.#lastStep = 0;
      if (!this.#hidden && this.state === 'running') this.#host.requestFrame();
    };
    onVisibility();
    document.addEventListener('visibilitychange', onVisibility);
    const hook = globalThis as { __toileSimulation?: unknown };
    hook.__toileSimulation = this.#testHook();
    return () => {
      document.removeEventListener('visibilitychange', onVisibility);
      if (hook.__toileSimulation) delete hook.__toileSimulation;
    };
  }

  /** Builds the cloth. `remesh`: after a re-mesh (ticket 19), a cloth at rest simulates again. */
  #build(canvas: ClothCanvas, engine: Engine, remesh = false) {
    let info: ClothInfo;
    try {
      info = canvas.buildCloth(engine);
    } catch (error) {
      if (error instanceof WebAssembly.RuntimeError) throw error;
      console.error(error);
      // A message of the canvas ("simulation.notReady"), else the GPU cannot run the solver.
      this.errorKey = keyOf(error) ?? 'simulation.cannotRun';
      this.#off();
      return;
    }
    this.#canvas = canvas;
    this.vertices = info.vertices;
    this.#frames = 0;
    this.#builds += 1;
    this.#carried = info.carried ?? null;
    this.#pieces = info.pieces;
    this.#fastest = 0;
    this.cpuFrameMs = null;
    if (info.vertices === 0) {
      // Every piece failed to mesh (or there is none): nothing to simulate.
      if (info.meshing > 0) this.state = 'waiting';
      else {
        this.#off();
        if (info.failed > 0) this.errorKey = 'simulation.noMesh';
      }
      return;
    }
    if (this.#live || this.state === 'waiting' || this.state === 'running' || (remesh && this.state === 'rest' && info.carried)) this.#run();
    else {
      this.state = 'paused';
      this.#host.requestFrame();
    }
  }

  #run() {
    this.state = 'running';
    this.#lastStep = 0;
    this.#host.requestFrame();
  }

  #off() {
    this.state = 'off';
    this.vertices = 0;
    this.frameMs = null;
    this.cpuFrameMs = null;
    this.#meshes.setNeeded(false);
    this.#host.releaseSimulation?.();
    const canvas = this.#host.wasm;
    if (canvas?.hasCloth) {
      canvas.clearCloth();
      this.#host.requestFrame();
    }
    this.#canvas = null;
  }

  /** The canvas if it has this simulation's cloth. */
  #current(): ClothCanvas | null {
    const canvas = this.#host.wasm;
    return canvas && canvas === this.#canvas && canvas.hasCloth ? canvas : null;
  }

  /**
   * One animation frame of the 3D view, before it draws: steps the cloth if the GPU finished the
   * last step (`draw`), and asks for the next frame while it runs (`more`).
   */
  #frame(): { draw: boolean; more: boolean } {
    const idle = { draw: false, more: false };
    if (this.state === 'off') return idle;
    const canvas = this.#host.wasm;
    if (!canvas) return idle;
    if (canvas !== this.#canvas) {
      // A new canvas (the 3D pane was shown again): build the cloth on it.
      this.sync();
      return idle;
    }
    if (this.state !== 'running' || this.#hidden) return idle;
    const stepped = canvas.stepCloth();
    if (stepped) this.#timeFrame();
    const motion = canvas.clothMotion();
    if (motion.stopped) {
      // The cloth worker stopped (ticket 41).
      this.#off();
      this.errorKey = 'simulation.stopped';
      return { draw: true, more: false };
    }
    this.#frames = motion.frames;
    if (this.cpuFrameMs === null && motion.cpuFrameMs != null) this.cpuFrameMs = motion.cpuFrameMs;
    if (motion.maxSpeed !== null) this.#fastest = Math.max(this.#fastest, motion.maxSpeed);
    if (motion.atRest) {
      this.state = 'rest';
      const engine = this.#engine();
      // The drape of a design of a collection (v2 ticket 12).
      // And drawn again with it: it says which trims of a garment under the cloth are covered.
      if (engine && engine.designCount > 1) void this.#keep(canvas, engine).then(() => this.#host.requestFrame());
      return { draw: stepped, more: false };
    }
    // Without WebGPU, while both steps are out the next frame that the worker sends back wakes
    // the loop (no polling meanwhile: the iPad's battery).
    return { draw: stepped, more: !motion.waits };
  }

  #timeFrame() {
    const now = performance.now();
    if (this.#lastStep > 0) {
      const interval = now - this.#lastStep;
      this.#average = this.#average > 0 ? this.#average * 0.9 + interval * 0.1 : interval;
      if (now - this.#shown >= FRAME_TIME_INTERVAL) {
        this.#shown = now;
        this.frameMs = Math.round(this.#average * 10) / 10;
      }
    }
    this.#lastStep = now;
  }

  /** For the browser test only (window.__toileSimulation); the UI does not use it. */
  #testHook() {
    const canvas = () => {
      const current = this.#current();
      if (!current) throw new Error('No cloth');
      return current;
    };
    return {
      info: () => ({
        state: this.state,
        frames: this.#frames,
        vertices: this.vertices,
        pieces: this.#pieces,
        frameMs: this.frameMs,
        builds: this.#builds,
        carried: this.#carried,
        fastest: this.#fastest,
        cpuFrameMs: this.cpuFrameMs,
        /** The memory of the drapes that are kept of the designs (v2 ticket 12). */
        drapeBytes: this.#engine()?.drapeBytes ?? 0,
      }),
      /** The GPU positions of the cloth and where each vertex is in the pattern (ticket 19). */
      slots: async (): Promise<ClothSlots> => {
        const cloth = canvas();
        const gpu = await cloth.readClothPositions();
        const slots = cloth.clothSlots?.() ?? new Float32Array();
        const positions: number[] = [];
        for (let i = 0; i < gpu.length; i += 4) positions.push(gpu[i], gpu[i + 1], gpu[i + 2]);
        return { positions, pattern: [...slots] };
      },
      /** Runs `frames` frames on the GPU and on the CPU reference from the first position (with the drag, if any). */
      compare: async (frames: number): Promise<Comparison> => {
        this.pause();
        const cloth = canvas();
        cloth.resetCloth();
        cloth.stepClothFrames(frames);
        const gpu = await cloth.readClothPositions();
        const cpu = cloth.clothReference(frames);
        const contacts = cloth.clothReferenceContacts();
        const start = cloth.clothReference(0);
        let maxDifference = 0;
        let maxMove = 0;
        for (let i = 0; i < cpu.length; i += 4) {
          const d = Math.hypot(gpu[i] - cpu[i], gpu[i + 1] - cpu[i + 1], gpu[i + 2] - cpu[i + 2]);
          const m = Math.hypot(start[i] - cpu[i], start[i + 1] - cpu[i + 1], start[i + 2] - cpu[i + 2]);
          maxDifference = Math.max(maxDifference, Number.isFinite(d) ? d : Infinity);
          maxMove = Math.max(maxMove, m);
        }
        const held = cloth.clothDrag?.() ?? null;
        const lag = (x: Float32Array, at: number) => (held ? Math.hypot(x[at] - held.targetX, x[at + 1] - held.targetY, x[at + 2] - held.targetZ) : 0);
        const drag = held ? { before: lag(start, held.slot * 4), after: lag(cpu, held.slot * 4), held: held.held } : null;
        this.reset();
        return { frames, vertices: cpu.length / 4, maxDifference, maxMove, drag, contacts };
      },
      /** Puts the cloth back at its first position and runs it (v2 ticket 04: the time to rest from the placement). */
      fromStart: () => {
        this.reset();
        this.play();
      },
      /** The drag now (tickets 17 and 34), or null. */
      drag: (): ClothDrag | null => canvas().clothDrag?.() ?? null,
      /** The GPU position of one vertex (a slot), m. */
      position: async (slot: number): Promise<[number, number, number]> => {
        const gpu = await canvas().readClothPositions();
        return [gpu[slot * 4], gpu[slot * 4 + 1], gpu[slot * 4 + 2]];
      },
      /** The GPU positions of the cloth: x, y, z, 1 per vertex, m. */
      positions: async (): Promise<number[]> => Array.from(await canvas().readClothPositions()),
      /** The cantilever lab test of a library fabric on the GPU and the CPU (ticket 18). */
      cantilever: (key: string, warp: boolean, frames: number): Promise<LabCantilever> => {
        const wasm = this.#host.wasm;
        if (!wasm) throw new Error('No 3D view');
        return wasm.labCantilever(key, warp, frames);
      },
      /** The largest distance of a GPU vertex from its first position, m. */
      distanceFromStart: async (): Promise<number> => {
        const cloth = canvas();
        const gpu = await cloth.readClothPositions();
        const start = cloth.clothReference(0);
        let distance = 0;
        for (let i = 0; i < start.length; i += 4) {
          distance = Math.max(distance, Math.hypot(gpu[i] - start[i], gpu[i + 1] - start[i + 1], gpu[i + 2] - start[i + 2]));
        }
        return distance;
      },
      /**
       * Where the GPU cloth is against the body (metres): the nearest a vertex is to the body or
       * the floor in the solver's field, the nearest to the true body surface (negative: inside),
       * and how many vertices touch (within their contact distance + 0.5 mm in the field).
       */
      contact: async (): Promise<BodyContact> => {
        const cloth = canvas();
        const distances = cloth.clothBodyDistances(await cloth.readClothPositions());
        let field = Infinity;
        let body = Infinity;
        let touching = 0;
        for (let i = 0; i < distances.length; i += 3) {
          field = Math.min(field, distances[i]);
          body = Math.min(body, distances[i + 1]);
          if (distances[i] < distances[i + 2] + 5e-4) touching++;
        }
        return { vertices: distances.length / 3, field, body, touching };
      },
      /** The most that the collar is from its place on the garment (metres), -1 without a collar (v2 ticket 21). */
      collar: async (): Promise<number> => {
        const cloth = canvas();
        return cloth.clothCollarOff(await cloth.readClothPositions());
      },
      /** How far the seams of the GPU cloth are open (metres). */
      seams: async (): Promise<SeamGaps> => {
        const cloth = canvas();
        const gaps = cloth.clothSeamGaps(await cloth.readClothPositions());
        let maxGap = 0;
        let sum = 0;
        for (const gap of gaps) {
          maxGap = Math.max(maxGap, Number.isFinite(gap) ? gap : Infinity);
          sum += gap;
        }
        return { springs: gaps.length, maxGap, meanGap: gaps.length ? sum / gaps.length : 0 };
      },
      /** The GPU time of one frame, ms: `frames` frames in one submit, waited for. */
      benchmark: async (frames: number): Promise<number> => {
        this.pause();
        const cloth = canvas();
        cloth.resetCloth();
        await cloth.readClothPositions();
        const start = performance.now();
        cloth.stepClothFrames(frames);
        await cloth.readClothPositions();
        const ms = (performance.now() - start) / frames;
        this.reset();
        return ms;
      },
    };
  }
}
