// The avatar's collision field (ticket 15): the signed distance field that the cloth collides
// with. A worker (body-worker.ts) makes it once from the engine module; ViewportView gives the
// bytes to each 3D canvas (ViewportCanvas.setBody).
import { wasmModule } from '../wasm-engine.js';

/** The message to the body worker: the compiled engine module. */
export interface BodyRequest {
  module: WebAssembly.Module;
}

export type BodyResponse =
  /** The field's bytes (transferred). */
  | { type: 'field'; bytes: Uint8Array }
  | { type: 'error'; error: string };

/** Makes the field in a new worker with `module` (the compiled engine module). */
export function makeBodyField(module: () => Promise<WebAssembly.Module>): Promise<Uint8Array> {
  return new Promise((resolve, reject) => {
    const worker = new Worker(new URL('./body-worker.ts', import.meta.url), { type: 'module' });
    const stop = (error: Error) => {
      worker.terminate();
      reject(error);
    };
    worker.onmessage = (event: MessageEvent<BodyResponse>) => {
      const answer = event.data;
      worker.terminate();
      if (answer.type === 'field') resolve(answer.bytes);
      else reject(new Error(answer.error));
    };
    worker.onerror = (event) => {
      event.preventDefault();
      stop(new Error(event.message || 'The body worker did not start.'));
    };
    module().then(
      (compiled) => worker.postMessage({ module: compiled } satisfies BodyRequest),
      (error: unknown) => stop(error instanceof Error ? error : new Error(String(error))),
    );
  });
}

/** The field of the app's avatar, made with the page's engine module. */
export function loadBodyField(): Promise<Uint8Array> {
  return makeBodyField(wasmModule);
}
