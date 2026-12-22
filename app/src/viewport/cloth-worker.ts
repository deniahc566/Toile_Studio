// The cloth worker (ticket 41): without WebGPU, the cloth solver runs on the CPU here, in its own
// instance of the engine module (crates/web: ClothWorker, the CPU reference solver), so the page
// never waits for a frame. ViewportView starts it at the first Simulate and gives it to the 3D
// canvas (ViewportCanvas.setClothWorker), which sends the messages and takes the replies: each is
// one ArrayBuffer, transferred (crates/web/src/cloth_wire.rs). The first message gives the compiled
// module, so the .wasm file is not downloaded again. The avatar's collision field comes as its
// bytes (a Uint8Array, a copy of the page's: bodyField()) before the first setup that collides.
// Its script is engine-worker.ts.
import { ClothWorker, initSync } from '../generated/toile_web.js';

/** The first message to the cloth worker. */
export interface ClothWorkerInit {
  type: 'init';
  module: WebAssembly.Module;
}

/** The worker's reply when it cannot go on (the page shows a message). */
export interface ClothWorkerError {
  type: 'error';
  error: string;
}

export function serveCloth() {
  // The app's TypeScript has the DOM types, not the worker types: only what this file uses.
  const scope = self as unknown as {
    onmessage: ((event: MessageEvent<ClothWorkerInit | ArrayBuffer | Uint8Array>) => void) | null;
    postMessage(message: ArrayBuffer | ClothWorkerError, transfer?: Transferable[]): void;
  };

  let solver: ClothWorker | null = null;
  let failed: string | null = null;

  scope.onmessage = (event) => {
    const data = event.data;
    if (!(data instanceof ArrayBuffer || data instanceof Uint8Array)) {
      try {
        initSync({ module: data.module });
        solver = new ClothWorker();
      } catch (error) {
        fail(error);
      }
      return;
    }
    if (!solver) {
      fail(new Error(failed ?? 'The cloth worker did not start.'));
      return;
    }
    try {
      if (data instanceof Uint8Array) {
        solver.setBody(data);
        return;
      }
      const reply = solver.handle(new Uint8Array(data));
      if (reply) scope.postMessage(reply.buffer as ArrayBuffer, [reply.buffer]);
    } catch (error) {
      // A Rust panic shows as a RuntimeError: after it, this instance is not safe to use.
      if (error instanceof WebAssembly.RuntimeError) solver = null;
      fail(error);
    }
  };

  function fail(error: unknown) {
    failed = error instanceof Error ? error.message : String(error);
    scope.postMessage({ type: 'error', error: failed });
  }
}
