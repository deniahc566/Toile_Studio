import '@fontsource/ibm-plex-sans/400.css';
import '@fontsource/ibm-plex-sans/500.css';
import '@fontsource/ibm-plex-sans/600.css';
import '@fontsource/ibm-plex-mono/400.css';
import '@fontsource/ibm-plex-mono/500.css';
import '@toile/ui/toile.css';
import { mount } from 'svelte';
import App from './App.svelte';
import { EngineStore } from './engine.svelte.js';
import { GpuStore } from './gpu.svelte.js';
import { ProjectSession } from './projects.svelte.js';
import { isStandalone, localMemory, StoragePersistence } from './pwa/persistence.svelte.js';
import { startPwa } from './pwa/start.js';
import { openProjectStorage } from './storage/worker-storage.js';
import { newWasmEngine, openWasmEngine } from './wasm-engine.js';
import { openWasmGpu } from './wasm-gpu.js';

const engine = new EngineStore();
const gpu = new GpuStore();
// The projects in OPFS (a storage worker) and autosave. It saves at once when the page goes away.
// At the first change it asks the browser to keep the projects (persistent storage).
const persistence = new StoragePersistence(navigator.storage, { memory: localMemory(), standalone: isStandalone() });
const projects = new ProjectSession(engine, openProjectStorage(), { scratch: newWasmEngine, persistence });
projects.autosave.listen(window);
// Offline use and "Reload to update" (production builds); the theme color.
startPwa({ flush: () => projects.autosave.flush() });
mount(App, { target: document.getElementById('app')!, props: { engine, gpu, projects } });
const engineReady = engine.load(openWasmEngine);
// Storage reads the last project while the engine loads; it opens when the engine is ready.
void projects.restore(engineReady);
// The GPU code is in the same wasm module, so it starts after the engine loaded the module.
void engineReady.then(() => gpu.load(openWasmGpu));
