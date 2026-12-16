# Toile

A browser and iPad app to make garment patterns in 2D and drape them in 3D. A Rust engine (compiled to WebAssembly) holds the project; a Svelte 5 app shows it with the `@toile/ui` components.

## Layout

| Path | What it is |
|---|---|
| `Cargo.toml` | Rust workspace. Crates are in `crates/`. |
| `crates/engine/` | `toile-engine`: the one API for every frontend. `Command` in, `Snapshot` out. Pure Rust, no web code. Native unit tests. |
| `crates/web/` | `toile-web`: the wasm-bindgen bridge. JS class `Engine` with `snapshot()` and `dispatch(command)`. The TypeScript types of the wire format are in its `lib.rs`. Later it also owns the WebGPU canvases (wgpu). |
| `package.json` | npm workspace root (`ui`, `app`) with the one lockfile and the root commands. |
| `app/` | `@toile/app`: Vite + Svelte 5 SPA in TypeScript (no SvelteKit). |
| `app/src/App.svelte` | The window: menu bar, tool rail, 2D and 3D panes, inspector, status bar. |
| `app/src/engine.svelte.ts` | `EngineStore`: engine status, the last snapshot, `dispatch()`. |
| `app/src/wasm-engine.ts` | Loads the WebAssembly engine. |
| `app/src/generated/` | wasm-bindgen output (git-ignored). Made by `npm run build:wasm -w @toile/app`. |
| `app/scripts/` | `build-wasm.mjs` (cargo + wasm-bindgen), `browser-test.mjs` (Playwright). |
| `ui/` | `@toile/ui`: the Svelte component library and `toile.css`. See `ui/README.md`. |
| `tokens/`, `scripts/build_tokens.py`, `build/` | Design tokens: source, generator, generated CSS and Rust (`build/tokens.rs`). Do not edit `build/`. |
| `design-system/` | The design system pages (writing, input, tokens, library rules). Do not edit. |
| `.scratch/toile-mvp/issues/` | The MVP tickets. |

## Command and snapshot

Every change to the project is a `Command`. The engine applies it and returns a `Snapshot`. The UI draws only from the snapshot.

```
App.svelte ──engine.dispatch({ type: 'newProject' })──▶ EngineStore (app)
   ▲                                                        │ core.dispatch(command)
   │ $state snapshot                                        ▼
   └──────────── Snapshot (plain JS object) ◀── toile-web (serde-wasm-bindgen) ◀── toile-engine: Engine::apply(Command) -> Snapshot
```

- Wire format: a command is `{ type: "<camelCase variant>", ...fields }` (serde internally tagged). Snapshot fields are camelCase; `None` is `null`.
- When you change `Command` or `Snapshot` in `crates/engine`, also change the TypeScript types in `crates/web/src/lib.rs`. The engine tests `command_wire_format` and `snapshot_wire_format` and `app/src/tests/engine.test.ts` pin the shape.
- `dispatch` throws an `Error` for an invalid command and the state does not change. A Rust panic is a `WebAssembly.RuntimeError`; then `EngineStore` stops the engine and shows "The engine stopped. Reload the page."
- Everything runs on the main thread, so `dispatch` is synchronous. No COOP/COEP headers are necessary (no wasm threads).

## Commands

Run them at the repo root.

| Command | What it does |
|---|---|
| `npm install` | Installs all workspaces. Add packages with `npm install --save-exact --before=2026-12-02 -w <workspace> <pkg>`. |
| `npm run check:all` | Everything below: Rust format, clippy and tests; ui check, tests and build; wasm build; app check, tests, build; browser test. |
| `npm run test:rust` | `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test --workspace`. |
| `npm run check:ui` | `@toile/ui`: svelte-check (warnings fail), vitest, `svelte-package` + publint. |
| `npm run check:app` | `build:deps`, then `@toile/app`: svelte-check (warnings fail), vitest, `vite build`, browser test. |
| `npm run build:deps` | Builds `ui/dist` and the wasm. The app reads `@toile/ui` from `ui/dist`, so run it after a change in `ui/` or `crates/`. |
| `npm run dev` | `build:deps`, then the Vite dev server for the app. |
| `npm run build` | `build:deps`, then the production build in `app/dist/`. |
| `npm run preview -w @toile/app` | Serves `app/dist/`. |
| `npm test -w @toile/app` | App unit tests (jsdom). They load the real wasm engine from `app/src/generated/`. |
| `npm run test:browser -w @toile/app` | Serves `app/dist/` with a plain static server and tests it in Chromium. `SCREENSHOTS=<folder>` saves screenshots. |
| `npm run dev -w @toile/ui` | The component gallery. |

Needs: Rust with the `wasm32-unknown-unknown` target, the wasm-bindgen CLI at the same version as the `wasm-bindgen` crate (`=0.2.130`, the build script checks this), Node 22, and Playwright with Chromium for the browser test (it uses the copy on the machine; it is not a dependency). The browser test starts Chromium with software WebGPU (`--enable-unsafe-webgpu --use-webgpu-adapter=swiftshader`) for the canvas tickets.

## Deploy

`npm run build` writes a static folder, `app/dist/`. Asset URLs are relative, so it works from any folder of any static file server. The server must send `.wasm` files as `application/wasm` (most hosts do); with another type the app still works, but the browser cannot compile the module while it downloads.
