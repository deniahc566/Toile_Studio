/// <reference types="node" />
// The real engine (crates/web, from `npm run build:wasm`) for tests in Node: the bytes come from the disk.
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { Engine, initSync } from '../generated/toile_web.js';
import type { EngineCore } from '../engine.svelte.js';

const wasmPath = join(dirname(fileURLToPath(import.meta.url)), '../generated/toile_web_bg.wasm');

export function openNodeEngine(): EngineCore {
  initSync({ module: readFileSync(wasmPath) });
  return new Engine();
}
