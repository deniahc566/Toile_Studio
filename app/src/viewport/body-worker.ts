// The body worker (ticket 15): a dedicated module worker with its own instance of the engine
// module that makes the avatar's collision field once, off the main thread (bodyField: the
// mannequin's signed distance field, about a second of work), sends the bytes back and is done.
// Started by body-field.ts; it gets the compiled module from the page, so the .wasm file is not
// downloaded again.
import { bodyField, initSync } from '../generated/toile_web.js';
import type { BodyRequest, BodyResponse } from './body-field.js';

// The app's TypeScript has the DOM types, not the worker types: only what this file uses.
const scope = self as unknown as {
  onmessage: ((event: MessageEvent<BodyRequest>) => void) | null;
  postMessage(message: BodyResponse, transfer?: Transferable[]): void;
};

scope.onmessage = (event) => {
  try {
    initSync({ module: event.data.module });
    const bytes = bodyField();
    scope.postMessage({ type: 'field', bytes }, [bytes.buffer]);
  } catch (error) {
    scope.postMessage({ type: 'error', error: error instanceof Error ? error.message : String(error) });
  }
};
