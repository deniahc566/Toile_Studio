import '@fontsource/ibm-plex-sans/400.css';
import '@fontsource/ibm-plex-sans/500.css';
import '@fontsource/ibm-plex-sans/600.css';
import '@fontsource/ibm-plex-mono/400.css';
import '@fontsource/ibm-plex-mono/500.css';
// The Vietnamese files again, after the others: the letters that latin-ext also has (đ, ă, ơ, ư)
// then come from the Vietnamese file, so a Vietnamese page does not download latin-ext for them
// (v2 ticket 20: about 50 KB less before the first screen).
import '@fontsource/ibm-plex-sans/vietnamese-400.css';
import '@fontsource/ibm-plex-sans/vietnamese-500.css';
import '@fontsource/ibm-plex-sans/vietnamese-600.css';
import '@fontsource/ibm-plex-mono/vietnamese-400.css';
import '@fontsource/ibm-plex-mono/vietnamese-500.css';
import './fonts.css';
import '@toile/ui/toile.css';
import { mount } from 'svelte';
import App from './App.svelte';
import { startLocale } from './i18n/i18n.svelte.js';
import { followLocale } from './i18n/document.svelte.js';
import { EngineStore } from './engine.svelte.js';
import { GpuStore } from './gpu.svelte.js';
import { MeshStore } from './mesh/meshes.svelte.js';
import { WorkerMeshRunner } from './mesh/worker-runner.js';
import { MyFabrics } from './fabric/my-fabrics.svelte.js';
import { ProjectSession } from './projects.svelte.js';
import { isStandalone, localMemory, StoragePersistence } from './pwa/persistence.svelte.js';
import { startPwa } from './pwa/start.js';
import { openProjectStorage } from './storage/worker-storage.js';
import { newWasmEngine, openWasmEngine, wasmModule } from './wasm-engine.js';
import { openWasmGpu } from './wasm-gpu.js';
import { ViewSettings } from './viewport/view-settings.svelte.js';
import { Route } from './route.svelte.js';

// The language (ticket 39): the saved choice, else Vietnamese (v2, ticket 03). The page's lang,
// title and manifest follow it.
startLocale();
followLocale(document);
const engine = new EngineStore();
const gpu = new GpuStore();
// The projects in OPFS (a storage worker) and autosave. It saves at once when the page goes away.
// At the first change it asks the browser to keep the projects (persistent storage).
const persistence = new StoragePersistence(navigator.storage, { memory: localMemory(), standalone: isStandalone() });
const storage = openProjectStorage();
const projects = new ProjectSession(engine, storage, { scratch: newWasmEngine, persistence });
projects.autosave.listen(window);
// My fabrics (ticket 35) are in the same storage.
const myFabrics = new MyFabrics(storage);
void myFabrics.refresh();
// Offline use and "Reload to update" (production builds); the theme color.
startPwa({ flush: () => projects.autosave.flush() });
// Piece meshes are made in a worker with its own instance of the engine module (mesh/).
const meshes = new MeshStore(() => engine, () => new WorkerMeshRunner(wasmModule));
// The view settings (theme, density, layout, fit map), kept on this device.
const settings = new ViewSettings(localMemory());
// The screen (v2, ticket 03): the home screen, the design editor or the advanced editor, in the address.
const route = new Route(window);
mount(App, { target: document.getElementById('app')!, props: { engine, gpu, projects, myFabrics, meshes, settings, route } });
const engineReady = engine.load(openWasmEngine);
// Storage reads the last project while the engine loads; it opens when the engine is ready.
void projects.restore(engineReady);
// The GPU code is in the same wasm module, so it starts after the engine loaded the module.
void engineReady.then(() => gpu.load(openWasmGpu));
// For diagnostics and the browser test: the graphics API in use ("webgpu", "webgl2", or null
// while it opens or without one) and the adapter.
Object.defineProperty(window, '__toile', {
  value: {
    get graphics() {
      return gpu.status === 'ready' ? gpu.api : null;
    },
    get adapter() {
      return gpu.gpu?.adapter ?? null;
    },
  },
});
