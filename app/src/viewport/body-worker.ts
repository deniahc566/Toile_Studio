// The avatar worker (tickets 15 and 44): a dedicated module worker with its own instance of the
// engine module. It does one job off the main thread, sends the bytes back and is done:
// - "field": the avatar's collision field (bodyField: the mannequin's signed distance field on a
//   grid, about a second of work), of the default mannequin or of a shape;
// - "avatar": the mannequin of the project's measurements (ticket 44): its shape and placement
//   points (avatarShape) and its mesh as a .glb file (avatarMesh), with the time of each.
// Started by body-field.ts; it gets the compiled module from the page, so the .wasm file is not
// downloaded again.
import { avatarMesh, avatarShape, bodyField, initSync } from '../generated/toile_web.js';
import type { BodyRequest, BodyResponse } from './body-field.js';

// The app's TypeScript has the DOM types, not the worker types: only what this file uses.
const scope = self as unknown as {
  onmessage: ((event: MessageEvent<BodyRequest>) => void) | null;
  postMessage(message: BodyResponse, transfer?: Transferable[]): void;
};

scope.onmessage = (event) => {
  const request = event.data;
  try {
    initSync({ module: request.module });
    if (request.type === 'field') {
      const start = performance.now();
      const bytes = bodyField(request.shape ?? undefined);
      scope.postMessage({ type: 'field', bytes, ms: performance.now() - start }, [bytes.buffer]);
      return;
    }
    const start = performance.now();
    const shape = avatarShape(request.mannequin);
    const made = performance.now();
    const glb = avatarMesh(shape);
    const ms = { shape: made - start, mesh: performance.now() - made };
    scope.postMessage({ type: 'avatar', glb, shape, ms }, [glb.buffer, shape.buffer]);
  } catch (error) {
    scope.postMessage({ type: 'error', error: error instanceof Error ? error.message : String(error) });
  }
};
