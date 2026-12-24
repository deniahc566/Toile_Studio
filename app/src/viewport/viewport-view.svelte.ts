// The 3D view as the UI sees it. Rust (ViewportCanvas in crates/web) owns the camera and draws;
// this class connects it to the DOM: canvas size, input, the avatar file, and one
// requestAnimationFrame only when something changed (no render loop, for the iPad battery).
// `camera` is a copy of the camera for the UI and the tests. Camera moves are UI state, not commands.
// The canvas also draws the engine's placed pieces (ticket 14); `arrange` gets taps and piece drags.
// Pointers go through the pointer policy (pen mode, palms; input/pointer-policy.svelte.ts), then
// to ViewportInput: a placed piece, the cloth (ticket 17) or the camera (viewport-input.ts).
// The fit map (ticket 33) is a view setting too: the canvas computes the strain on the GPU in each
// frame it draws, so it follows the cloth while it runs, rests and is dragged.
// Without WebGPU (ticket 41) the cloth simulates on the CPU in a worker (cloth-worker.ts): the
// first Simulate starts it for the canvas, with the avatar's collision field (prepareSimulation).
// The avatar has the project's measurements (ticket 44, setMannequin): the default one is the
// bundled mannequin.glb; another one is made in the avatar worker (body-field.ts: its mesh,
// shape and points, and its collision field once the simulation wants one). The canvas keeps the
// avatar it has until the new one is ready, then takes the mesh, the points and the field at
// once (the placed pieces and the markers move, the cloth is built again on the new body). The
// last few avatars and fields are kept, so undo and redo are quick.
// v2 ticket 22: a person can stand in place of the mannequin (setPersonChoice). It is drawn only:
// the cloth collides with the mannequin's shape. Its files load after the first picture; until
// then, and if they fail, the mannequin shows. It is fitted to each new body in the avatar worker.
// v2 ticket 11: the canvas draws each piece's fabric look, print and logos; it needs the pixels of
// the project's images (setImages: decoded once in look/textures.ts, given to each new canvas).
import {
  PersonFiles,
  ViewportCanvas,
  avatarMeasured,
  defaultFabricPreset,
  type BodyKind,
  type CameraSnapshot,
  type Engine,
  type GarmentHandle,
  type GarmentPlace,
  type Gpu,
  type Mannequin,
  type PieceId,
  type PointMarker,
  type ViewPreset,
} from '../generated/toile_web.js';
import type { AvatarJob, AvatarModel, BodyField } from './body-field.js';
import { sampleAvatarShape, sampleMannequin } from './avatar.js';
import { presetName } from '../fabric/fabric.js';
import { blockPageGestures, capturePointer } from '../input/canvas-input.js';
import { onContextLost } from '../context-lost.js';
import { DEFAULT_PERSON, TONE_FACTORS, type HairStyle, type PersonChoice } from '../person/choice.js';
import type { PersonSource } from '../person/load.js';
import type { PersonService } from '../person/service.js';
import { InputSession, PointerPolicy } from '../input/pointer-policy.svelte.js';
import { observeCanvasSize } from '../pattern/canvas-size.js';
import type { ArrangeInput } from './arrange-input.js';
import { KEY_ZOOM_STEP, OrbitNavigation, keyAction } from './orbit-navigation.js';
import { ViewportInput, type ViewportDrag, type ViewportPointer } from './viewport-input.js';
import { ImageTextures, type WantedImage } from '../look/textures.js';

/** The cloth simulation's part in the input (ticket 17); the simulation sets it. */
export interface ClothInputHost {
  /** True while a press can take the cloth (Simulate is on). */
  draggable(): boolean;
  /** The cloth was taken, moved or let go: simulate, also after it came to rest. */
  moved(): void;
}

export type ViewportStatus = 'idle' | 'ready' | 'failed';
export type AvatarStatus = 'idle' | 'loading' | 'ready' | 'failed';
/** The avatar's collision field (ticket 15). "none": it could not be made; the cloth does not collide. */
export type BodyStatus = 'idle' | 'loading' | 'ready' | 'none';

/** The short key of a body: its main measurements ("175,88,70,96"; the canvas's data-mannequin). */
export function mannequinKey(m: Mannequin): string {
  return `${m.height},${m.bust},${m.waist},${m.hip}`;
}

/** The key of a body (v2 ticket 02: every measurement and the kind shape the avatar): its cache key. */
export function bodyKey(m: Mannequin): string {
  return [m.kind ?? 'female', m.height, m.bust, m.waist, m.hip, m.neck, m.shoulder, m.backLength, m.armLength, m.underBust, m.upperArm, m.thigh, m.crotchHeight].join(',');
}

/** How many avatars (besides the default) and collision fields the view keeps (undo and redo show them at once). */
const KEEP_AVATARS = 4;
const KEEP_FIELDS = 2;

/** The worker's times for an avatar (ticket 44; the browser test reads them), ms; null: not made by the worker. */
export interface AvatarTimes {
  mannequin: string;
  shape: number | null;
  mesh: number | null;
  field: number | null;
}

/** One avatar in the view's cache: its measurements, its model and, once asked for, its collision field. */
interface Entry {
  mannequin: Mannequin;
  /** The shape and points, before the mesh: the field starts on them. */
  shape: Promise<Uint8Array>;
  model: Promise<AvatarModel>;
  /** undefined: the field could not be made (the cloth does not collide). */
  field: Promise<Uint8Array | undefined> | null;
  /** The person fitted to this avatar, by kind and hair (v2 ticket 22). */
  persons?: Map<string, Promise<Uint8Array>>;
  /** The workers' times, set where each job finishes. */
  times: Omit<AvatarTimes, 'mannequin'>;
}

/**
 * The person (v2 ticket 22): 'off' (the mannequin is chosen, or no canvas), 'loading' (its files
 * or its fit; the mannequin shows meanwhile), 'shown', or 'failed' (the mannequin stays; the next
 * change of the avatar or of the choice tries again).
 */
export type PersonStatus = 'off' | 'loading' | 'shown' | 'failed';

/** A man has one style of hair. */
const sourceKey = (kind: BodyKind, hair: HairStyle) => (kind === 'male' ? 'male' : `female ${hair}`);

export class ViewportView {
  /** The last camera, or null while no canvas draws. */
  camera: CameraSnapshot | null = $state.raw(null);
  status: ViewportStatus = $state('idle');
  avatar: AvatarStatus = $state('idle');
  body: BodyStatus = $state('idle');
  person: PersonStatus = $state('off');
  /** What a drag does now (for the cursor). */
  dragging: ViewportDrag | null = $state(null);
  /** Called with an error that stopped the canvas (a WebAssembly.RuntimeError is a Rust panic). */
  onerror: (error: unknown) => void = (error) => console.error(error);
  /** The placement points where the canvas shows them, while they are shown (ticket 14). */
  markers: PointMarker[] = $state.raw([]);
  /** The placed pieces that the last frame drew. */
  placedCount = $state(0);
  /** The handles of the design's options on the cloth (v2 ticket 08), where the last frame drew them. */
  handles: GarmentHandle[] = $state.raw([]);
  /** A tap selects parts and the cloth marks the selection (v2 ticket 08: the design editor). */
  design = false;
  /** The measurements of the avatar that the canvas shows (ticket 44), or null before it shows one. */
  mannequin: Mannequin | null = $state.raw(null);
  /** What the shown avatar's body measures (v2 ticket 02: the Model tab shows it), or null. */
  measured: Mannequin | null = $state.raw(null);
  /** Taps on placement points and pieces, and piece drags (ticket 14); set by the pane. */
  arrange: ArrangeInput | null = null;
  /** The cloth drag (ticket 17); set by the simulation. */
  cloth: ClothInputHost | null = null;
  /** Pen mode and palm rejection, shared with the other canvases of the window. */
  readonly input: InputSession;
  /**
   * Called in each frame before drawing (the simulation steps the cloth, ticket 13). `draw`: the
   * scene changed; `more`: call again in the next frame.
   */
  beforeFrame: (() => { draw: boolean; more: boolean }) | null = null;

  #canvas: ViewportCanvas | null = null;
  #frame = 0;
  /** Something changed since the last drawing. */
  #dirty = false;
  #loadAvatar: () => Promise<Uint8Array>;
  #loadBody: ((shape: Uint8Array) => Promise<BodyField>) | null;
  #makeAvatar: ((mannequin: Mannequin) => AvatarJob) | null;
  /** The measurements of the project (ticket 44); null: the default. */
  #wanted: Mannequin | null = null;
  /** The avatars by measurements, the newest last; the default one stays. */
  #cache = new Map<string, Entry>();
  /** The .glb of the avatar that the canvas shows (for the export). */
  #shownGlb: Uint8Array | null = null;
  /** The canvas that #sync brings up to date. */
  #syncing: ViewportCanvas | null = null;
  #startSolver: (() => Promise<Worker>) | null;
  /** The canvas whose cloth worker is starting (ticket 41). */
  #solverStarting = $state<ViewportCanvas | null>(null);
  /** The simulation is on and wants the field (ticket 29); nothing makes it before, nor after it goes off (ticket 44). */
  #bodyWanted = $state(false);
  #selection: PieceId[] = [];
  /** The images of the project (v2 ticket 11) and their decoded pixels. */
  #images: WantedImage[] = [];
  #textures = new ImageTextures();
  #showPoints = false;
  #fitMap = false;
  #persons: PersonService | null;
  #choice: PersonChoice = { ...DEFAULT_PERSON, model: 'mannequin' };
  /** The person that the canvas draws: the avatar's key and the hair; null: the mannequin. */
  #shownPerson: string | null = null;
  /** The kind of person whose textures a canvas has. */
  #personTextures: { canvas: ViewportCanvas; kind: BodyKind } | null = null;
  /** The files of the persons that loaded, by kind and hair. */
  #sources = new Map<string, PersonSource>();
  /** The run of #syncPerson in work. */
  #personSync: { canvas: ViewportCanvas; done: Promise<void> } | null = null;
  /** Resolves when the canvas has drawn its first picture: the person loads after it. */
  #picture: { canvas: ViewportCanvas; drawn: Promise<void>; done: () => void } | null = null;

  /**
   * `loadAvatar` gets the default avatar's glTF binary file; it is called once (again after a
   * failure). `loadBody` makes the collision field of an avatar (ticket 15, in a worker; from its
   * shape), once per avatar; without it the cloth does not collide. `input` is the window's pointer state (pen mode, palms), shared with the 2D canvas.
   * `startSolver` starts a cloth worker (cloth-solver.ts) for a canvas without WebGPU (ticket 41);
   * without it such a canvas does not simulate. `makeAvatar` makes the avatar of other
   * measurements (ticket 44, in a worker); without it the canvas shows the default avatar.
   * `persons` gives the person that stands in place of the mannequin (v2 ticket 22); without it
   * the mannequin shows.
   */
  constructor(
    loadAvatar: () => Promise<Uint8Array>,
    loadBody: ((shape: Uint8Array) => Promise<BodyField>) | null = null,
    input: InputSession = new InputSession(),
    startSolver: (() => Promise<Worker>) | null = null,
    makeAvatar: ((mannequin: Mannequin) => AvatarJob) | null = null,
    persons: PersonService | null = null,
  ) {
    this.#persons = persons;
    this.#loadAvatar = loadAvatar;
    this.#loadBody = loadBody;
    this.input = input;
    this.#startSolver = startSolver;
    this.#makeAvatar = makeAvatar;
  }

  /** Draws the 3D scene on `element` with the shared device. Returns a function that stops it. */
  attach(element: HTMLCanvasElement, gpu: Gpu, engine: Engine): () => void {
    let canvas: ViewportCanvas;
    try {
      canvas = new ViewportCanvas(gpu, engine, element);
      canvas.setClothMarks(this.design);
      canvas.setSelection(this.#selection);
      canvas.setFitMap(this.#fitMap);
    } catch (error) {
      this.#fail(error);
      return () => {};
    }
    this.#canvas = canvas;
    this.status = 'ready';

    const stopSize = observeCanvasSize(element, (size) => {
      if (this.#canvas !== canvas) return;
      canvas.resize(size.width, size.height, size.pixelWidth, size.pixelHeight);
      this.#changed();
    });
    const stopInput = this.#listen(element);
    const stopLost = onContextLost(element, () => {
      if (this.#canvas === canvas) this.#fail(new Error('The WebGL2 context of the 3D view is lost.'));
    });
    // A new canvas shows no avatar and has no field yet.
    this.mannequin = null;
    this.body = 'idle';
    this.person = 'off';
    this.#shownPerson = null;
    this.#personTextures = null;
    let done = () => {};
    const drawn = new Promise<void>((resolve) => (done = resolve));
    this.#picture = { canvas, drawn, done };
    void this.#sync(canvas);
    void this.#syncImages(canvas);

    return () => {
      stopSize();
      stopInput();
      stopLost();
      cancelAnimationFrame(this.#frame);
      this.#frame = 0;
      this.arrange?.cancel(canvas);
      if (this.#canvas === canvas) {
        this.#canvas = null;
        this.camera = null;
        this.markers = [];
        this.handles = [];
        if (this.status === 'ready') this.status = 'idle';
      }
      canvas.free();
    };
  }

  get canMove(): boolean {
    return this.camera !== null;
  }

  /** The wasm canvas while one draws (the simulation uses its cloth methods). */
  get wasm(): ViewportCanvas | null {
    return this.#canvas;
  }

  /**
   * The draped garment as a glTF binary (ticket 20): the cloth's current positions, or the placed
   * pieces if nothing is simulated; with the avatar if `includeAvatar`. A piece without a fabric
   * has the default fabric's name in the language in use. Throws if no canvas draws.
   */
  async exportGlb(includeAvatar: boolean): Promise<Uint8Array> {
    const canvas = this.#canvas;
    if (!canvas) throw new Error('The 3D view is not open.');
    const avatar = includeAvatar ? (this.#shownGlb ?? (await this.#entry(this.#mannequin()).model).glb) : undefined;
    let files: PersonFiles | undefined;
    if (includeAvatar && this.#choice.model === 'person') {
      await this.#syncPerson(canvas);
      const source = this.person === 'shown' ? this.#source() : undefined;
      if (source) files = new PersonFiles(...(await this.#persons!.images(source, this.#choice.tone)));
    }
    if (this.#canvas !== canvas) throw new Error('The 3D view is not open.');
    return canvas.exportGlb(avatar, presetName(defaultFabricPreset()), files);
  }

  /** What stands in the view (v2 ticket 22): a person or the mannequin, its tone and hair. */
  setPersonChoice(choice: PersonChoice): void {
    const before = this.#choice;
    if (before.model === choice.model && before.tone === choice.tone && before.hair === choice.hair) return;
    this.#choice = { ...choice };
    const canvas = this.#canvas;
    if (!canvas) return;
    if (before.tone !== choice.tone && this.#shownPerson !== null) {
      this.#call((c) => c.setPersonTone(...TONE_FACTORS[choice.tone]));
      this.#request();
    }
    void this.#syncPerson(canvas);
  }

  /** True once the view shows what is chosen: the mannequin, the person, or the mannequin because the person did not load. */
  get personSettled(): boolean {
    return this.#choice.model !== 'person' || !this.#persons || this.person === 'shown' || this.person === 'failed';
  }

  /** The kind of body that the canvas shows. */
  get #shownKind(): BodyKind {
    return this.mannequin?.kind ?? 'female';
  }

  /** The loaded files of the person that fits the shown body with the chosen hair. */
  #source(): PersonSource | undefined {
    return this.#sources.get(sourceKey(this.#shownKind, this.#choice.hair));
  }

  /** The person of `source` fitted to the avatar of `entry` (made once; the last two are kept). */
  #fitted(entry: Entry, source: PersonSource, shape: Uint8Array): Promise<Uint8Array> {
    const key = sourceKey(source.kind, this.#choice.hair);
    entry.persons ??= new Map();
    let fitted = entry.persons.get(key);
    if (!fitted) {
      fitted = this.#persons!.fit(source, shape);
      const made = fitted;
      made.catch(() => entry.persons?.delete(key));
      entry.persons.set(key, fitted);
      for (const old of [...entry.persons.keys()].slice(0, -2)) entry.persons.delete(old);
    }
    return fitted;
  }

  /** Draws the fitted person in place of the mannequin. */
  #givePerson(canvas: ViewportCanvas, source: PersonSource, fitted: Uint8Array, key: string) {
    try {
      if (this.#personTextures?.canvas !== canvas || this.#personTextures.kind !== source.kind) {
        const { skin, detail, hairTexture } = source;
        canvas.setPersonTextures(
          source.kind === 'male' ? 1 : 0,
          skin.rgba, skin.width, skin.height,
          detail.rgba, detail.width, detail.height,
          hairTexture.rgba, hairTexture.width, hairTexture.height,
        );
        this.#personTextures = { canvas, kind: source.kind };
      }
      // A copy: the canvas takes the bytes, and the cache keeps them.
      canvas.setPerson(fitted.slice());
      canvas.setPersonTone(...TONE_FACTORS[this.#choice.tone]);
      this.#shownPerson = key;
      this.person = 'shown';
    } catch (error) {
      if (error instanceof WebAssembly.RuntimeError) {
        this.#fail(error);
        return;
      }
      console.warn(error);
      this.person = 'failed';
    }
    this.#changed();
  }

  /**
   * Brings the canvas to the chosen person (v2 ticket 22): its files after the first picture, its
   * fit to the shown body, then the person in place of the mannequin. One run at a time; it goes
   * on until nothing changed meanwhile. A failure leaves the mannequin.
   */
  #syncPerson(canvas: ViewportCanvas): Promise<void> {
    if (this.#personSync?.canvas === canvas) return this.#personSync.done;
    const run = async () => {
      while (this.#canvas === canvas && this.#shownKey !== null) {
        const persons = this.#persons;
        if (!persons || this.#choice.model !== 'person') {
          if (this.#shownPerson !== null) {
            this.#call((c) => c.setPerson(undefined));
            this.#shownPerson = null;
            this.#changed();
          }
          this.person = 'off';
          return;
        }
        const avatarKey = this.#shownKey;
        const hair = this.#choice.hair;
        const kind = this.#shownKind;
        const key = `${avatarKey} ${hair}`;
        if (this.#shownPerson === key) {
          this.person = 'shown';
          return;
        }
        this.person = 'loading';
        const entry = this.#entry(this.#mannequin());
        const stale = () => this.#canvas !== canvas || this.#shownKey !== avatarKey || this.#choice.hair !== hair || this.#choice.model !== 'person';
        let source: PersonSource;
        let fitted: Uint8Array;
        try {
          await this.#picture?.drawn;
          source = await persons.load(kind, hair);
          this.#sources.set(sourceKey(kind, hair), source);
          const { shape } = await entry.model;
          if (stale()) continue;
          fitted = await this.#fitted(entry, source, shape);
        } catch (error) {
          if (stale()) continue;
          console.warn('The person could not be loaded; the mannequin stays.', error);
          // The mannequin, not the person of another hair.
          if (this.#shownPerson !== null) {
            this.#call((c) => c.setPerson(undefined));
            this.#shownPerson = null;
            this.#changed();
          }
          this.person = 'failed';
          return;
        }
        if (stale()) continue;
        this.#givePerson(canvas, source, fitted, key);
        return;
      }
    };
    const sync = { canvas, done: Promise.resolve() };
    this.#personSync = sync;
    sync.done = run().finally(() => {
      if (this.#personSync === sync) this.#personSync = null;
    });
    return sync.done;
  }

  /** The attach edges of the design on the cloth, as the camera sees them now (v2 ticket 08). */
  places(): GarmentPlace[] {
    let places: GarmentPlace[] = [];
    this.#call((canvas) => (places = canvas.garmentPlaces()));
    return places;
  }

  /** Draws again in the next frame. */
  requestFrame(): void {
    this.#request();
  }

  orbitBy(dx: number, dy: number): void {
    this.#canvas?.orbitBy(dx, dy);
    this.#changed();
  }

  panBy(dx: number, dy: number): void {
    this.#canvas?.panBy(dx, dy);
    this.#changed();
  }

  zoomAt(x: number, y: number, factor: number): void {
    this.#canvas?.zoomAt(x, y, factor);
    this.#changed();
  }

  /** Zooms toward the center of the canvas. */
  zoomBy(factor: number): void {
    if (this.camera) this.zoomAt(this.camera.width / 2, this.camera.height / 2, factor);
  }

  zoomIn(): void {
    this.zoomBy(KEY_ZOOM_STEP);
  }

  zoomOut(): void {
    this.zoomBy(1 / KEY_ZOOM_STEP);
  }

  resetCamera(): void {
    this.#canvas?.resetCamera();
    this.#changed();
  }

  setView(preset: ViewPreset): void {
    this.#canvas?.setView(preset);
    this.#changed();
  }

  /** The project, its meshes or the selection changed: draw again. */
  invalidate(): void {
    this.#request();
  }

  /** The selected pieces (the 2D selection): highlighted in 3D. */
  setSelection(pieces: PieceId[]): void {
    this.#selection = pieces;
    this.#call((canvas) => canvas.setSelection(pieces));
    this.#request();
  }

  /** Colors the cloth by its strain (the fit map, ticket 33), or by its fabrics. */
  setFitMap(on: boolean): void {
    if (this.#fitMap === on) return;
    this.#fitMap = on;
    this.#call((canvas) => canvas.setFitMap(on));
    this.#request();
  }

  /** Shows the placement points as markers over the canvas (`markers`). */
  setShowPoints(show: boolean): void {
    if (this.#showPoints === show) return;
    this.#showPoints = show;
    this.#updateMarkers();
  }

  #updateMarkers() {
    const canvas = this.#canvas;
    if (!this.#showPoints || !canvas) {
      if (this.markers.length > 0) this.markers = [];
      return;
    }
    this.#call((c) => (this.markers = c.pointMarkers()));
  }

  /** Calls the canvas; an error stops it (a Rust panic stops the engine too). */
  #call(run: (canvas: ViewportCanvas) => void) {
    const canvas = this.#canvas;
    if (!canvas) return;
    try {
      run(canvas);
    } catch (error) {
      this.#fail(error);
    }
  }

  /**
   * The images of the project (v2 ticket 11): the canvas gets the pixels of each one (decoded
   * once) and drops the others. Its prints and logos show once their pixels are there.
   */
  setImages(images: WantedImage[]): void {
    const same = images.length === this.#images.length && images.every((image, i) => image.id === this.#images[i].id);
    this.#images = images;
    if (same) return;
    this.#textures.keep(images.map((image) => image.id));
    const canvas = this.#canvas;
    if (canvas) void this.#syncImages(canvas);
  }

  /** True when the canvas has the pixels of every image of the project (the browser test waits for it). */
  get imagesReady(): boolean {
    const canvas = this.#canvas;
    return canvas !== null && this.#images.every((image) => canvas.hasImage(image.id));
  }

  /** Gives the canvas the pixels of the project's images that it does not have, and drops the others. */
  async #syncImages(canvas: ViewportCanvas) {
    const wanted = this.#images;
    for (const id of canvas.imageIds()) {
      if (!wanted.some((image) => image.id === id)) canvas.dropImage(id);
    }
    for (const image of wanted) {
      if (canvas.hasImage(image.id)) continue;
      const pixels = await this.#textures.pixels(image);
      if (this.#canvas !== canvas) return;
      if (!this.#images.some((other) => other.id === image.id)) continue;
      if (!pixels || canvas.hasImage(image.id)) continue;
      try {
        canvas.setImage(image.id, pixels.width, pixels.height, pixels.rgba);
      } catch (error) {
        if (error instanceof WebAssembly.RuntimeError) {
          this.#fail(error);
          return;
        }
        console.warn(error);
      }
      this.#request();
    }
  }

  /** The project's mannequin (ticket 44): the canvas shows its avatar once it is made. */
  setMannequin(mannequin: Mannequin): void {
    if (this.#wanted && bodyKey(mannequin) === bodyKey(this.#wanted)) return;
    this.#wanted = { ...mannequin };
    const canvas = this.#canvas;
    if (canvas) void this.#sync(canvas);
  }

  /** The measurements that the canvas should show. */
  #mannequin(): Mannequin {
    return this.#wanted ?? sampleMannequin();
  }

  /** The key of the avatar that the canvas shows, or null. */
  get #shownKey(): string | null {
    return this.mannequin ? bodyKey(this.mannequin) : null;
  }

  /** The worker's times of the avatar that the canvas shows (ticket 44), or null. */
  get avatarTimes(): AvatarTimes | null {
    const key = this.#shownKey;
    const entry = key === null ? undefined : this.#cache.get(key);
    return entry ? { mannequin: key!, ...entry.times } : null;
  }

  /**
   * The cache entry of `mannequin`, made if needed: the default avatar is data like the others
   * (the bundled mannequin.glb and the engine's default shape; it stays in the cache), another
   * one the worker's (the last KEEP_AVATARS stay). A failed job leaves the cache.
   */
  #entry(mannequin: Mannequin): Entry {
    const defaultKey = bodyKey(sampleMannequin());
    let key = bodyKey(mannequin);
    // Without the worker, the default avatar.
    if (!this.#makeAvatar) key = defaultKey;
    let entry = this.#cache.get(key);
    if (!entry) {
      const job: AvatarJob =
        key === defaultKey
          ? {
              shape: Promise.resolve(sampleAvatarShape()),
              model: this.#loadAvatar().then((glb): AvatarModel => ({ glb, shape: sampleAvatarShape(), ms: null })),
            }
          : this.#makeAvatar!({ ...mannequin });
      const model = job.model;
      // A failed shape fails the model too: one handler is enough.
      job.shape.catch(() => {});
      const made: Entry = {
        mannequin: key === defaultKey ? sampleMannequin() : { ...mannequin },
        shape: job.shape,
        model,
        field: null,
        times: { shape: null, mesh: null, field: null },
      };
      model.then(
        (done) => {
          if (done.ms) made.times = { ...made.times, ...done.ms };
        },
        () => {
          if (this.#cache.get(key) === made) this.#cache.delete(key);
        },
      );
      entry = made;
    }
    this.#cache.delete(key);
    this.#cache.set(key, entry);
    let avatars = this.#cache.size - (this.#cache.has(defaultKey) ? 1 : 0);
    for (const old of this.#cache.keys()) {
      if (avatars <= KEEP_AVATARS) break;
      if (old !== defaultKey) {
        this.#cache.delete(old);
        avatars--;
      }
    }
    return entry;
  }

  /** The collision field of an entry's avatar, made once on its shape (the last KEEP_FIELDS stay). */
  #field(entry: Entry): Promise<Uint8Array | undefined> {
    if (!entry.field) {
      const load = this.#loadBody;
      // On the shape, while the worker makes the mesh.
      entry.field = load
        ? entry.shape
            .then((shape) => load(shape))
            .then((field) => {
              entry.times = { ...entry.times, field: field.ms };
              return field.bytes;
            })
            .catch((error: unknown) => {
              console.warn('The avatar collision field could not be made:', error);
              entry.field = null;
              return undefined;
            })
        : Promise.resolve(undefined);
      const withFields = [...this.#cache.values()].filter((e) => e.field && e !== entry).reverse();
      for (const old of withFields.slice(KEEP_FIELDS - 1)) old.field = null;
    }
    return entry.field;
  }

  /** True if the canvas changed or the measurements are not `key` any more (a newer job comes). */
  #stale(canvas: ViewportCanvas, key: string): boolean {
    return this.#canvas !== canvas || bodyKey(this.#mannequin()) !== key;
  }

  /**
   * Brings the canvas up to the project's mannequin: its avatar, and its collision field once
   * the simulation wants one (ticket 29). One run at a time; it goes on until nothing changed
   * meanwhile, so the newest measurements win.
   */
  async #sync(canvas: ViewportCanvas) {
    if (this.#syncing === canvas) return;
    this.#syncing = canvas;
    try {
      while (this.#canvas === canvas) {
        const key = bodyKey(this.#mannequin());
        if (this.#shownKey !== key) {
          if (!(await this.#showAvatar(canvas, key))) return;
        } else if (this.#bodyWanted && this.body === 'idle') {
          await this.#showBody(canvas, key);
        } else break;
      }
    } finally {
      if (this.#syncing === canvas) this.#syncing = null;
    }
  }

  /** Shows the avatar of `key`, with its field if the simulation wants one (at once). False if it failed. */
  async #showAvatar(canvas: ViewportCanvas, key: string): Promise<boolean> {
    const entry = this.#entry(this.#mannequin());
    const withBody = this.#bodyWanted;
    if (this.#shownKey === null) this.avatar = 'loading';
    if (withBody) this.body = 'loading';
    let model: AvatarModel;
    let field: Uint8Array | undefined;
    // A person whose files are here is fitted with the avatar, so the mannequin does not show
    // between two bodies.
    const source = this.#choice.model === 'person' ? this.#sources.get(sourceKey(entry.mannequin.kind ?? 'female', this.#choice.hair)) : undefined;
    const hair = this.#choice.hair;
    let fitted: Uint8Array | undefined;
    try {
      [model, field, fitted] = await Promise.all([
        entry.model,
        withBody ? this.#field(entry) : undefined,
        source
          ? entry.model
              .then(({ shape }) => this.#fitted(entry, source, shape))
              .catch(() => undefined)
          : undefined,
      ]);
    } catch (error) {
      if (this.#canvas === canvas) this.avatar = 'failed';
      console.warn(error);
      return false;
    }
    if (this.#stale(canvas, key)) return true;
    try {
      // A new avatar drops the canvas's field (and its person).
      canvas.setAvatar(model.glb, model.shape);
      this.#shownPerson = null;
      this.#shownGlb = model.glb;
      this.mannequin = entry.mannequin;
      this.measured = avatarMeasured(model.shape);
      this.avatar = 'ready';
      this.body = 'idle';
      if (withBody) this.#setBody(canvas, field);
    } catch (error) {
      if (error instanceof WebAssembly.RuntimeError) this.#fail(error);
      else {
        this.avatar = 'failed';
        console.warn(error);
      }
      return false;
    }
    if (source && fitted && this.#choice.model === 'person' && this.#choice.hair === hair) {
      this.#givePerson(canvas, source, fitted, `${key} ${hair}`);
    } else {
      // The files load after the first picture; the mannequin shows until then.
      if (this.#choice.model === 'person' && this.#persons) this.person = 'loading';
      void this.#syncPerson(canvas);
    }
    this.#changed();
    return true;
  }

  /** Gives the canvas the field of the avatar it shows (`key`). */
  async #showBody(canvas: ViewportCanvas, key: string) {
    this.body = 'loading';
    const field = await this.#field(this.#entry(this.#mannequin()));
    if (this.#stale(canvas, key)) return;
    try {
      this.#setBody(canvas, field);
    } catch (error) {
      this.#fail(error);
      return;
    }
    this.#changed();
  }

  /** Sets the canvas's field (undefined: none, the cloth does not collide); a field it refuses is none. */
  #setBody(canvas: ViewportCanvas, field: Uint8Array | undefined) {
    try {
      canvas.setBody(field);
    } catch (error) {
      if (error instanceof WebAssembly.RuntimeError) throw error;
      console.warn(error);
      canvas.setBody(undefined);
      field = undefined;
    }
    this.body = field ? 'ready' : 'none';
  }

  /**
   * Starts what the cloth waits for (each Simulate, and each "body" sync of the simulation): the
   * avatar's collision field (ticket 29), once the avatar is shown, and without WebGPU the cloth
   * worker (ticket 41). The field is kept (a canvas shown again gets it at once; ticket 44: the
   * fields of the last avatars).
   */
  prepareSimulation(): void {
    const canvas = this.#canvas;
    this.#bodyWanted = true;
    if (!canvas) return;
    // Without WebGPU: the cloth worker too (again if it stopped). It does not need the avatar.
    void this.#startClothWorker(canvas);
    void this.#sync(canvas);
  }

  /** The simulation is off: a new avatar comes without its field (the next Simulate makes it). */
  releaseSimulation(): void {
    this.#bodyWanted = false;
  }

  /** The field (or the cloth worker) was asked for and is not ready yet (the simulation shows "Preparing the avatar"). */
  get pending(): boolean {
    return this.#bodyWanted && ((this.body !== 'ready' && this.body !== 'none') || this.#solverStarting !== null);
  }

  /** Starts the cloth worker of a canvas that simulates on the CPU (ticket 41), if it needs one. */
  async #startClothWorker(canvas: ViewportCanvas) {
    if (!this.#startSolver || this.#solverStarting === canvas || !canvas.wantsClothWorker) return;
    this.#solverStarting = canvas;
    let worker: Worker;
    try {
      worker = await this.#startSolver();
    } catch (error) {
      // The simulation waits; the next Simulate tries again.
      console.warn('The cloth worker did not start:', error);
      return;
    } finally {
      if (this.#solverStarting === canvas) this.#solverStarting = null;
    }
    if (this.#canvas !== canvas) {
      worker.terminate();
      return;
    }
    try {
      canvas.setClothWorker(worker, () => this.#request());
    } catch (error) {
      worker.terminate();
      this.#fail(error);
      return;
    }
    this.#changed();
  }

  #changed() {
    if (!this.#canvas) return;
    try {
      this.camera = this.#canvas.camera();
    } catch (error) {
      this.#fail(error);
      return;
    }
    this.#updateMarkers();
    this.#request();
  }

  /** Draws in the next frame. */
  #request() {
    this.#dirty = true;
    this.#schedule();
  }

  /** One animation frame: the simulation steps (`beforeFrame`), and the canvas draws if something changed. */
  #schedule() {
    if (this.#frame || !this.#canvas) return;
    this.#frame = requestAnimationFrame(() => {
      this.#frame = 0;
      const canvas = this.#canvas;
      if (!canvas) return;
      try {
        const frame = this.beforeFrame?.() ?? { draw: false, more: false };
        const draw = this.#dirty || frame.draw;
        this.#dirty = false;
        // false: the surface was not ready (it is configured again); try in the next frame.
        if (draw && !canvas.render()) this.#dirty = true;
        else if (draw && this.#picture?.canvas === canvas) this.#picture.done();
        if (draw && this.design) {
          const handles = canvas.garmentHandles();
          if (handles.length > 0 || this.handles.length > 0) this.handles = handles;
        }
        const placed = canvas.placedPieceCount();
        if (placed !== this.placedCount) this.placedCount = placed;
        if (this.#dirty || frame.more) this.#schedule();
      } catch (error) {
        this.#fail(error);
      }
    });
  }

  #fail(error: unknown) {
    this.#canvas = null;
    this.camera = null;
    this.markers = [];
    this.status = 'failed';
    this.onerror(error);
  }

  /** Pointer, wheel, Safari gesture and key input on the canvas. Returns a function that removes it. */
  #listen(element: HTMLCanvasElement): () => void {
    const navigation = new OrbitNavigation(this);
    const position = (event: { clientX: number; clientY: number }) => {
      const rect = element.getBoundingClientRect();
      return { x: event.clientX - rect.left, y: event.clientY - rect.top };
    };
    const pointer = (event: PointerEvent): ViewportPointer => ({
      pointerId: event.pointerId,
      pointerType: event.pointerType,
      button: event.button,
      shiftKey: event.shiftKey,
      modKey: event.ctrlKey || event.metaKey,
      ...position(event),
    });
    const updateCursor = () => (this.dragging = input.dragging);
    const input: ViewportInput = new ViewportInput(navigation, {
      canvas: () => this.#canvas,
      arrange: () => this.arrange,
      clothDraggable: () => this.cloth?.draggable() ?? false,
      tapSelects: () => this.design,
      clothMoved: () => {
        this.cloth?.moved();
        this.#request();
      },
      guard: (run) => {
        try {
          run();
        } catch (error) {
          this.#fail(error);
        }
      },
      changed: () => updateCursor(),
    });
    // The policy holds a finger or the pen until it is a tap, a drag or a gesture, and drops palms.
    const policy = new PointerPolicy<ViewportPointer>(this.input, input);

    const onPointerDown = (event: PointerEvent) => {
      const result = policy.down(pointer(event));
      if (result === 'free') return;
      event.preventDefault(); // no mouse events after a touch
      if (result === 'ignored') return; // a palm
      capturePointer(element, event.pointerId);
      if (document.activeElement !== element) element.focus({ preventScroll: true });
      updateCursor();
    };
    const onPointerMove = (event: PointerEvent) => policy.move(pointer(event));
    const onPointerUp = (event: PointerEvent) => {
      policy.up(pointer(event));
      updateCursor();
    };
    const onPointerCancel = (event: PointerEvent) => {
      policy.cancel(pointer(event));
      updateCursor();
    };
    // The middle button must not start the browser's autoscroll; the right button pans.
    const onMouseDown = (event: MouseEvent) => {
      if (event.button === 1) event.preventDefault();
    };
    // No context menu in the 3D view (a long press of a finger or the pen does nothing either).
    const onContextMenu = (event: Event) => event.preventDefault();
    const onWheel = (event: WheelEvent) => {
      const { x, y } = position(event);
      const wheel = { x, y, deltaY: event.deltaY, deltaMode: event.deltaMode, ctrlKey: event.ctrlKey };
      if (navigation.wheel(wheel)) event.preventDefault();
    };
    const onGestureStart = (event: Event) => {
      if (navigation.gestureStart()) event.preventDefault();
    };
    const onGestureChange = (event: Event) => {
      const gesture = event as Event & { scale: number; clientX: number; clientY: number };
      const { x, y } = position(gesture);
      if (navigation.gestureChange(gesture.scale, x, y)) event.preventDefault();
    };
    const onGestureEnd = () => navigation.gestureEnd();
    // Arrow keys and + − on the focused canvas. They repeat while held, like scrolling.
    // The app's + and − (2D zoom) see defaultPrevented and do nothing.
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.defaultPrevented) return;
      if (event.key === 'Escape' && input.escape()) {
        event.preventDefault();
        return;
      }
      const action = keyAction(event);
      if (!action) return;
      event.preventDefault();
      if (action.kind === 'zoom') this.zoomBy(action.factor);
      else if (action.kind === 'pan') this.panBy(action.dx, action.dy);
      else this.orbitBy(action.dx, action.dy);
    };
    const onBlur = () => {
      policy.reset();
      input.reset();
    };

    const options = { passive: false };
    const listeners: [EventTarget, string, EventListener][] = [
      [element, 'pointerdown', onPointerDown as EventListener],
      [element, 'pointermove', onPointerMove as EventListener],
      [element, 'pointerup', onPointerUp as EventListener],
      [element, 'pointercancel', onPointerCancel as EventListener],
      [element, 'lostpointercapture', onPointerCancel as EventListener],
      [element, 'mousedown', onMouseDown as EventListener],
      [element, 'contextmenu', onContextMenu],
      [element, 'wheel', onWheel as EventListener],
      [element, 'gesturestart', onGestureStart],
      [element, 'gesturechange', onGestureChange],
      [element, 'gestureend', onGestureEnd],
      [element, 'keydown', onKeyDown as EventListener],
      [window, 'blur', onBlur],
    ];
    for (const [target, type, listener] of listeners) target.addEventListener(type, listener, options);
    const stopGestures = blockPageGestures(element);
    return () => {
      for (const [target, type, listener] of listeners) target.removeEventListener(type, listener);
      stopGestures();
      policy.reset();
      input.reset();
      this.dragging = null;
    };
  }
}
