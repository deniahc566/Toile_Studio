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
import { openWasmEngine } from './wasm-engine.js';
import { openWasmGpu } from './wasm-gpu.js';

const engine = new EngineStore();
const gpu = new GpuStore();
mount(App, { target: document.getElementById('app')!, props: { engine, gpu } });
// The GPU code is in the same wasm module, so it starts after the engine loaded the module.
void engine.load(openWasmEngine).then(() => gpu.load(openWasmGpu));
