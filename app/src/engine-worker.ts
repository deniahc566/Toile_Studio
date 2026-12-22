// The one script of the three workers that run the engine module: the mesh worker, the avatar
// worker ("body-worker") and the cloth worker. Each is its own worker with its own instance of the
// module; the name it starts with says which. One script, so the build has the wasm-bindgen glue
// (about 21 KB after gzip) once for the three (v2 ticket 20).
import { serveMeshes } from './mesh/mesh-worker.js';
import { serveAvatar } from './viewport/body-worker.js';
import { serveCloth } from './viewport/cloth-worker.js';
import type { EngineWorkerName } from './engine-worker-name.js';

switch (self.name as EngineWorkerName) {
  case 'mesh-worker':
    serveMeshes();
    break;
  case 'body-worker':
    serveAvatar();
    break;
  case 'cloth-worker':
    serveCloth();
    break;
}
