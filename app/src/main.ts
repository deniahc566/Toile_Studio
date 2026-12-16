import '@fontsource/ibm-plex-sans/400.css';
import '@fontsource/ibm-plex-sans/500.css';
import '@fontsource/ibm-plex-sans/600.css';
import '@fontsource/ibm-plex-mono/400.css';
import '@fontsource/ibm-plex-mono/500.css';
import '@toile/ui/toile.css';
import { mount } from 'svelte';
import App from './App.svelte';
import { EngineStore } from './engine.svelte.js';
import { openWasmEngine } from './wasm-engine.js';

const engine = new EngineStore();
mount(App, { target: document.getElementById('app')!, props: { engine } });
void engine.load(openWasmEngine);
