// The avatar worker (tickets 15 and 44): a dedicated module worker with its own instance of the
// engine module. It does one job off the main thread, sends the bytes back and is done:
// - "field": the avatar's collision field (bodyField: the mannequin's signed distance field on a
//   grid, about a second of work), of the default mannequin or of a shape;
// - "avatar": the mannequin of the project's measurements (ticket 44): its shape and placement
//   points (avatarShape), sent at once, then its mesh as a .glb file (avatarMesh), each with its
//   time;
// - "person": a person fitted to the avatar (v2 ticket 22), with the person's own module.
// Started by body-field.ts; it gets the compiled module from the page, so the .wasm file is not
// downloaded again. Its script is engine-worker.ts.
import { runFit } from '../person/fit.js';
import { avatarMesh, avatarShape, bodyField, initSync } from '../generated/toile_web.js';
import type { BodyRequest, BodyResponse } from './body-field.js';

export function serveAvatar() {
  // The app's TypeScript has the DOM types, not the worker types: only what this file uses.
  const scope = self as unknown as {
    onmessage: ((event: MessageEvent<BodyRequest>) => void) | null;
    postMessage(message: BodyResponse, transfer?: Transferable[]): void;
  };

  scope.onmessage = (event) => {
    const request = event.data;
    try {
      if (request.type === 'person') {
        const fitted = runFit(request.module, request.body, request.hair, request.shape);
        scope.postMessage({ type: 'person', fitted }, [fitted.buffer]);
        return;
      }
      initSync({ module: request.module });
      if (request.type === 'field') {
        const start = performance.now();
        const bytes = bodyField(request.shape);
        scope.postMessage({ type: 'field', bytes, ms: performance.now() - start }, [bytes.buffer]);
        return;
      }
      // The shape first (a copy: the mesh needs it here), so that the page can start the field on
      // it while the mesh is made.
      const start = performance.now();
      const shape = avatarShape(request.mannequin);
      const made = performance.now();
      scope.postMessage({ type: 'shape', shape, ms: made - start });
      const glb = avatarMesh(shape);
      scope.postMessage({ type: 'mesh', glb, ms: performance.now() - made }, [glb.buffer]);
    } catch (error) {
      scope.postMessage({ type: 'error', error: error instanceof Error ? error.message : String(error) });
    }
  };
}
