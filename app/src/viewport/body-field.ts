// The avatar worker's jobs (tickets 15 and 44), each in a new worker (body-worker.ts) with the
// engine module:
// - the avatar's collision field, the signed distance field that the cloth collides with;
// - the avatar of the project's measurements: its shape and placement points, and its mesh;
// - a person fitted to the avatar (v2 ticket 22), with the person's own module.
// ViewportView gives them to each 3D canvas (ViewportCanvas.setAvatar, setBody).
import type { Mannequin } from '../generated/toile_web.js';
import { wasmModule } from '../wasm-engine.js';

/** A message to the avatar worker, with the compiled engine module. */
export type BodyRequest =
  /** The collision field of the avatar of `shape` (the bytes of avatarShape or defaultAvatarShape). */
  | { type: 'field'; module: WebAssembly.Module; shape: Uint8Array }
  /** The avatar of these measurements (ticket 44). */
  | { type: 'avatar'; module: WebAssembly.Module; mannequin: Mannequin }
  /** The person of these files fitted to `shape` (v2 ticket 22); `module`: the person's fit (crates/person-web). */
  | { type: 'person'; module: WebAssembly.Module; body: Uint8Array; hair: Uint8Array; shape: Uint8Array };

export type BodyResponse =
  /** The field's bytes (transferred) and the time to make them, ms. */
  | { type: 'field'; bytes: Uint8Array; ms: number }
  /** The avatar's shape and points (a copy, sent before the mesh: the field can start on it) and the time to make them, ms. */
  | { type: 'shape'; shape: Uint8Array; ms: number }
  /** Then its mesh (.glb, transferred) and the time to make it, ms. */
  | { type: 'mesh'; glb: Uint8Array; ms: number }
  /** The fitted person (transferred), for ViewportCanvas.setPerson. */
  | { type: 'person'; fitted: Uint8Array }
  | { type: 'error'; error: string };

/** An avatar (ticket 44): the arguments of ViewportCanvas.setAvatar, its mesh and its shape and points. */
export interface AvatarModel {
  glb: Uint8Array;
  shape: Uint8Array;
  /** The worker's time to make the shape and its points, and the mesh, ms; null: not made by the worker (the default, made by make-mannequin). */
  ms: { shape: number; mesh: number } | null;
}

/** The worker's avatar job: its shape and points come first (the collision field can start on them), then the whole model. */
export interface AvatarJob {
  shape: Promise<Uint8Array>;
  model: Promise<AvatarModel>;
}

/**
 * Starts one job in a new worker with `module` (the compiled engine module). `answer` gets each
 * message and returns true when the job is done (the worker stops); `fail` gets an error.
 */
function startJob(
  module: () => Promise<WebAssembly.Module>,
  request: (module: WebAssembly.Module) => BodyRequest,
  answer: (message: BodyResponse) => boolean,
  fail: (error: Error) => void,
) {
  const worker = new Worker(new URL('../engine-worker.ts', import.meta.url), { type: 'module', name: 'body-worker' });
  const stop = (error: Error) => {
    worker.terminate();
    fail(error);
  };
  worker.onmessage = (event: MessageEvent<BodyResponse>) => {
    const message = event.data;
    if (message.type === 'error') stop(new Error(message.error));
    else if (answer(message)) worker.terminate();
  };
  worker.onerror = (event) => {
    event.preventDefault();
    stop(new Error(event.message || 'The body worker did not start.'));
  };
  module().then(
    (compiled) => worker.postMessage(request(compiled)),
    (error: unknown) => stop(error instanceof Error ? error : new Error(String(error))),
  );
}

/** A collision field and the worker's time to make it, ms. */
export interface BodyField {
  bytes: Uint8Array;
  ms: number;
}

/** Makes the collision field of the avatar of `shape` (copied to the worker: the page keeps its bytes). */
export function makeBodyField(module: () => Promise<WebAssembly.Module>, shape: Uint8Array): Promise<BodyField> {
  return new Promise((resolve, reject) =>
    startJob(
      module,
      (compiled) => ({ type: 'field', module: compiled, shape }),
      (message) => {
        if (message.type !== 'field') return false;
        resolve({ bytes: message.bytes, ms: message.ms });
        return true;
      },
      reject,
    ),
  );
}

/** A promise and its two ends (Promise.withResolvers is newer than Safari 17.5). */
export function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: Error) => void;
  const promise = new Promise<T>((yes, no) => {
    resolve = yes;
    reject = no;
  });
  return { promise, resolve, reject };
}

/** Makes the avatar of `mannequin` (ticket 44): its shape and points first, then its mesh. */
export function makeAvatarModel(module: () => Promise<WebAssembly.Module>, mannequin: Mannequin): AvatarJob {
  const shape = deferred<Uint8Array>();
  const model = deferred<AvatarModel>();
  let made: { shape: Uint8Array; ms: number } | null = null;
  startJob(
    module,
    (compiled) => ({ type: 'avatar', module: compiled, mannequin: { ...mannequin } }),
    (message) => {
      if (message.type === 'shape') {
        made = { shape: message.shape, ms: message.ms };
        shape.resolve(message.shape);
        return false;
      }
      if (message.type !== 'mesh' || !made) return false;
      model.resolve({ glb: message.glb, shape: made.shape, ms: { shape: made.ms, mesh: message.ms } });
      return true;
    },
    (error) => {
      // A rejection after a resolution does nothing.
      shape.reject(error);
      model.reject(error);
    },
  );
  return { shape: shape.promise, model: model.promise };
}

/** The field of an avatar, made with the page's engine module. */
export function loadBodyField(shape: Uint8Array): Promise<BodyField> {
  return makeBodyField(wasmModule, shape);
}

/** The avatar of `mannequin`, made with the page's engine module. */
export function loadAvatarModel(mannequin: Mannequin): AvatarJob {
  return makeAvatarModel(wasmModule, mannequin);
}

/** The person of `body` and `hair` fitted to the avatar of `shape` (v2 ticket 22). */
export function fitPersonModel(module: WebAssembly.Module, body: Uint8Array, hair: Uint8Array, shape: Uint8Array): Promise<Uint8Array> {
  return new Promise((resolve, reject) =>
    startJob(
      () => Promise.resolve(module),
      (compiled) => ({ type: 'person', module: compiled, body, hair, shape }),
      (message) => {
        if (message.type !== 'person') return false;
        resolve(message.fitted);
        return true;
      },
      reject,
    ),
  );
}
