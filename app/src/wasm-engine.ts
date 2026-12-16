// Loads the engine WebAssembly module (crates/web, built by `npm run build:wasm`).
// The glue finds toile_web_bg.wasm with `new URL(..., import.meta.url)`; Vite copies the file to
// dist/assets/ and the server must send it as application/wasm (else the glue uses a slower path).
import init, { Engine } from './generated/toile_web.js';
import type { EngineCore } from './engine.svelte.js';

export async function openWasmEngine(): Promise<EngineCore> {
  await init();
  return new Engine();
}

/** One more engine (after openWasmEngine): it changes a stored project that is not open. */
export function newWasmEngine(): EngineCore {
  return new Engine();
}
