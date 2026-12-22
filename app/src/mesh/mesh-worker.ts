// The mesh worker: a dedicated module worker with its own instance of the engine module
// (crates/web). It meshes pieces with meshPiece (toile_mesher), off the main thread, and sends
// the mesh bytes back. Started by worker-runner.ts; it gets the compiled module from the page,
// so the .wasm file is not downloaded again. Its script is engine-worker.ts.
import { initSync, meshPiece } from '../generated/toile_web.js';
import type { MeshRequest, MeshResponse } from './protocol.js';

export function serveMeshes() {
  // The app's TypeScript has the DOM types, not the worker types: only what this file uses.
  const scope = self as unknown as {
    onmessage: ((event: MessageEvent<MeshRequest>) => void) | null;
    postMessage(message: MeshResponse, transfer?: Transferable[]): void;
  };

  let ready = false;

  scope.onmessage = (event) => {
    const request = event.data;
    if (request.type === 'init') {
      try {
        initSync({ module: request.module });
        ready = true;
      } catch (error) {
        scope.postMessage({ type: 'failed', error: error instanceof Error ? error.message : String(error) });
      }
      return;
    }
    if (!ready) {
      scope.postMessage({ type: 'error', id: request.id, error: 'mesh.failed', crashed: true });
      return;
    }
    try {
      const bytes = meshPiece(request.input);
      scope.postMessage({ type: 'mesh', id: request.id, bytes }, [bytes.buffer]);
    } catch (error) {
      // A Rust panic shows as a RuntimeError: after it, this instance is not safe to use.
      const crashed = error instanceof WebAssembly.RuntimeError;
      if (crashed) ready = false;
      scope.postMessage({
        type: 'error',
        id: request.id,
        error: crashed ? 'mesh.failed' : messageKey(error),
        crashed,
      });
    }
  };
}

/** The key of the message for the user (ticket 39: meshPiece throws an Error with a `key`). */
function messageKey(error: unknown): string {
  const key = (error as { key?: unknown } | null)?.key;
  if (typeof key === 'string') return key;
  console.error(error);
  return 'mesh.failed';
}
