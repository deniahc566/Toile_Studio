// The avatar worker's jobs (tickets 15 and 44), each in a new worker (body-worker.ts) with the
// engine module:
// - the avatar's collision field, the signed distance field that the cloth collides with;
// - the avatar of the project's measurements: its shape and placement points, and its mesh.
// ViewportView gives them to each 3D canvas (ViewportCanvas.setAvatar, setBody).
import type { Mannequin } from '../generated/toile_web.js';
import { wasmModule } from '../wasm-engine.js';

/** A message to the avatar worker, with the compiled engine module. */
export type BodyRequest =
  /** The collision field of the avatar of `shape` (the bytes of avatarShape), or of the default mannequin (null). */
  | { type: 'field'; module: WebAssembly.Module; shape: Uint8Array | null }
  /** The avatar of these measurements (ticket 44). */
  | { type: 'avatar'; module: WebAssembly.Module; mannequin: Mannequin };

export type BodyResponse =
  /** The field's bytes (transferred) and the time to make them, ms. */
  | { type: 'field'; bytes: Uint8Array; ms: number }
  /** The avatar: its mesh (.glb), its shape and points (for setAvatar), and the time of each, ms. */
  | { type: 'avatar'; glb: Uint8Array; shape: Uint8Array; ms: { shape: number; mesh: number } }
  | { type: 'error'; error: string };

/** The avatar of measurements other than the default (ticket 44): the arguments of ViewportCanvas.setAvatar. */
export interface AvatarModel {
  glb: Uint8Array;
  shape: Uint8Array;
  /** The worker's time to make the shape and its points, and the mesh, ms. */
  ms: { shape: number; mesh: number };
}

/** Runs one job in a new worker with `module` (the compiled engine module). */
function runJob(
  module: () => Promise<WebAssembly.Module>,
  request: (module: WebAssembly.Module) => BodyRequest,
): Promise<BodyResponse> {
  return new Promise((resolve, reject) => {
    const worker = new Worker(new URL('./body-worker.ts', import.meta.url), { type: 'module' });
    const stop = (error: Error) => {
      worker.terminate();
      reject(error);
    };
    worker.onmessage = (event: MessageEvent<BodyResponse>) => {
      const answer = event.data;
      worker.terminate();
      if (answer.type === 'error') reject(new Error(answer.error));
      else resolve(answer);
    };
    worker.onerror = (event) => {
      event.preventDefault();
      stop(new Error(event.message || 'The body worker did not start.'));
    };
    module().then(
      (compiled) => worker.postMessage(request(compiled)),
      (error: unknown) => stop(error instanceof Error ? error : new Error(String(error))),
    );
  });
}

/** Makes the collision field of the avatar of `shape` (null: the default mannequin). */
export async function makeBodyField(module: () => Promise<WebAssembly.Module>, shape: Uint8Array | null = null): Promise<Uint8Array> {
  // The shape is copied: the page keeps its own bytes for the canvas.
  const answer = await runJob(module, (compiled) => ({ type: 'field', module: compiled, shape }));
  if (answer.type !== 'field') throw new Error('The body worker gave no field.');
  return answer.bytes;
}

/** Makes the avatar of `mannequin` (ticket 44). */
export async function makeAvatarModel(module: () => Promise<WebAssembly.Module>, mannequin: Mannequin): Promise<AvatarModel> {
  const answer = await runJob(module, (compiled) => ({ type: 'avatar', module: compiled, mannequin: { ...mannequin } }));
  if (answer.type !== 'avatar') throw new Error('The body worker gave no avatar.');
  return { glb: answer.glb, shape: answer.shape, ms: answer.ms };
}

/** The field of an avatar, made with the page's engine module. */
export function loadBodyField(shape: Uint8Array | null = null): Promise<Uint8Array> {
  return makeBodyField(wasmModule, shape);
}

/** The avatar of `mannequin`, made with the page's engine module. */
export function loadAvatarModel(mannequin: Mannequin): Promise<AvatarModel> {
  return makeAvatarModel(wasmModule, mannequin);
}
