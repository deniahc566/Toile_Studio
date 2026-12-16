// Loads the engine WebAssembly module (crates/web, built by `npm run build:wasm`).
// Vite copies toile_web_bg.wasm to dist/assets/; the server should send it as application/wasm
// (else compiling falls back to a slower path). The page compiles the module once: the mesh
// worker (mesh/mesh-worker.ts) gets the compiled module, so the file is downloaded once.
import init, { Engine } from './generated/toile_web.js';
import type { EngineCore } from './engine.svelte.js';

let compiled: Promise<WebAssembly.Module> | undefined;

/** The compiled engine module (downloaded and compiled on the first call). */
export function wasmModule(): Promise<WebAssembly.Module> {
  compiled ??= compile(new URL('./generated/toile_web_bg.wasm', import.meta.url));
  return compiled;
}

async function compile(url: URL): Promise<WebAssembly.Module> {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`The engine module did not load: ${response.status} ${response.statusText}`);
  try {
    // The clone keeps the body for the fallback.
    return await WebAssembly.compileStreaming(response.clone());
  } catch (error) {
    // compileStreaming needs the application/wasm type.
    console.warn('Compiling the engine module from bytes:', error);
    return WebAssembly.compile(await response.arrayBuffer());
  }
}

export async function openWasmEngine(): Promise<EngineCore> {
  await init({ module_or_path: await wasmModule() });
  return new Engine();
}

/** One more engine (after openWasmEngine): it changes a stored project that is not open. */
export function newWasmEngine(): EngineCore {
  return new Engine();
}
