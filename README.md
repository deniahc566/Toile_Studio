# Toile

A browser and iPad app to make garment patterns in 2D and drape them in 3D. A Rust engine (compiled to WebAssembly) holds the project; a Svelte 5 app shows it with the `@toile/ui` components.

## Layout

| Path | What it is |
|---|---|
| `Cargo.toml` | Rust workspace. Crates are in `crates/`. |
| `crates/engine/` | `toile-engine`: the one API for every frontend. `Command` in, `Snapshot` out. Project, pieces (`piece.rs`), undo history (`history.rs`), stable IDs (`id.rs`), the outline being drawn (`draft.rs`, UI state), geometry (`Path`: lines and cubic Béziers in mm; area, length, hit tests), the project file (`document.rs`: `Engine::save`, `Engine::load`, version, migrations). Pure Rust, no web or GPU code. Native unit tests. |
| `crates/tokens/` | `toile-tokens`: the generated `build/tokens.rs` as a crate (`dark`, `light`, `stroke`, `Theme`). |
| `crates/render/` | `toile-render`: draws engine data with wgpu. `View` (zoom, pan, mm ↔ px), `PatternRenderer` (grid + strokes, `pattern.wgsl`), `Palette` from the tokens. No web code; native tests (view math, WGSL validated with naga). |
| `crates/web/` | `toile-web`: the wasm-bindgen bridge. JS classes `Engine` (`snapshot()`, `dispatch(command)`), `Gpu` (the one WebGPU device) and `PatternCanvas` (one surface per canvas; its tool methods are in `pattern_tools.rs`). `Engine.save()` and `Engine.load(bytes)` are in `document.rs`. The TypeScript types of the wire format are in its `lib.rs`. |
| `package.json` | npm workspace root (`ui`, `app`) with the one lockfile and the root commands. |
| `app/` | `@toile/app`: Vite + Svelte 5 SPA in TypeScript (no SvelteKit). |
| `app/src/App.svelte` | The window: menu bar, tool rail, 2D and 3D panes, inspector, status bar. |
| `app/src/engine.svelte.ts` | `EngineStore`: engine status, the last snapshot, `dispatch()`. |
| `app/src/editor.svelte.ts` | `Editor`: the piece selection (UI state), undo, redo, rename, delete, and their keys. |
| `app/src/PiecesPanel.svelte`, `EditMenu.svelte`, `HistoryButtons.svelte` | The pieces list and piece inspector, the Edit menu, the Undo and Redo buttons. |
| `app/src/projects.svelte.ts`, `autosave.svelte.ts` | `ProjectSession`: the stored project that is open, restore at start, new, open, open file, rename, delete. `Autosave`: the debounced save. |
| `app/src/storage/` | The project storage: OPFS in a module worker (`storage-worker.ts`, `opfs-store.ts`, two slots per project in `slots.ts`) and its client (`worker-storage.ts`). |
| `app/src/FileMenu.svelte`, `OpenProjectDialog.svelte`, `SaveStatus.svelte`, `export.ts` | The File menu, the Open project dialog, "Saved" in the status bar, export (share sheet or download). |
| `app/src/wasm-engine.ts` | Loads the WebAssembly engine. |
| `app/src/gpu.svelte.ts`, `app/src/wasm-gpu.ts` | `GpuStore`: WebGPU status (`loading`, `ready`, `unsupported`, `failed`, `lost`) and the shared `Gpu`. |
| `app/src/PatternPane.svelte` | The 2D pane: the WebGPU canvas and its notices. |
| `app/src/pattern/` | `PatternView` (draw on demand, input → navigation or tools), `Navigation` (wheel, pinch, pan gestures; pure), `Tools` (Select and Draw piece: clicks, taps, keys), canvas size (`ResizeObserver`), zoom label. |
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
- Commands: `newProject`, `renameProject { name }`, `addPiece { points }`, `renamePiece { piece, name }`, `deletePieces { pieces }`, `undo`, `redo`. The error message of a refused command is for the user (a toast).
- Undo: the history keeps snapshots of the whole project (pieces are `Arc<Piece>`, so a step copies only the pieces it changes), at most 200 steps. Each command that changes the project is one step with a label (`Snapshot.undo`/`redo`, e.g. "Add piece"). A command that changes nothing makes no step and does not increase `revision`. `newProject` clears the history. A new command type needs no undo code.
- IDs: `PieceId` and `PointId` are numbers from one counter in `Engine`, outside the project and the history, so undo and redo keep them and a new piece never gets the ID of an undone one.
- A piece: points by ID, and a closed outline of segments between them (`Curve::Line` or `Curve::Cubic`). `addPiece` makes the outline clockwise on the screen; it refuses fewer than 3 points, two equal points that follow each other, and an outline without area.
- UI state is not a command and not in undo: the view, the selection, the tool, snap to grid, and the outline being drawn (`Draft`, kept by `PatternCanvas`). Only the closed outline is a command (`addPiece`, one undo step).

## Project file and storage

- The engine owns the file format (`crates/engine/src/document.rs`). `Engine::save()` gives a `.toile` file: UTF-8 JSON, pretty-printed: `{ "format": "toile", "version": 1, "nextId": 9, "project": { "name": …, "pieces": [{ "id", "name", "points": { "<PointId>": { "x", "y" } }, "outline": [{ "start", "curve": { "type": "line" } }] }] } }`. `project` is the serde shape of `Project` and `Piece` (camelCase, enums tagged with `type`). No UI state and no undo history. `nextId` restores the ID counter (if it is too small, the largest ID + 1).
- `Engine::load(bytes)` is not a `Command` (the bytes do not fit the JSON wire format, and it is not an undo step): like `newProject` it replaces the project and clears the history; it also sets the ID counter and increases `revision`. Errors (`LoadError`): not a Toile file, a newer version, damaged, too large. The state does not change, and damaged data never panics (the tests cut and change every byte of a file). In JS, `engine.load(bytes)` throws an `Error`: `message` for the user, `detail` for the console.
- An older file goes through `MIGRATIONS` (one step per version, on the JSON) before serde reads it; a newer file is refused.
- **Add saved data (later tickets: curves, allowance, notches, grainline, seams, arrangement, fabrics):** (1) put the field in `Project`, `Piece` or their parts with `#[serde(default)]` (data made from other data, a cache: `#[serde(skip)]`); (2) increase `FILE_VERSION` and add a step to `MIGRATIONS` (`no_change` if the default is enough), so an older cached app refuses the file and does not save it again without the field; a rename or a new structure changes the JSON in its step; (3) check the new data in `check_project` or `Piece::check_loaded` (for example, a seam refers to pieces and points that exist); (4) keep the `VERSION_1` fixture test and add one for the new version. UI state never goes into `Project`.
- Storage (`app/src/storage/`): OPFS, written with sync access handles in a dedicated module worker (Safari has them only in a worker, from 15.2; it does not have `createWritable` on the main thread for certain). Each project has two slot files, `toile/projects/<id>.0.toile` and `<id>.1.toile`: a header line (sequence number, name, time, length, CRC-32 of the header fields and the bytes), then the `.toile` bytes. A save writes the slot that does not have the newest good copy, so a crash during a write keeps the last save. The project list comes from the slot headers (no index file that can disagree). `toile/last-project` has the project to open at start.
- Autosave (`Autosave`): 500 ms after the last change (the key is the engine `revision`), and at once on `visibilitychange` to hidden and on `pagehide`; Mod+S saves at once. Before the engine gets another project (new, open, open file), `flush()` takes the bytes of the open one synchronously. The status bar shows "Saving", "Saved" or "Not saved".
- `ProjectSession`: at start, storage reads the last project while the wasm loads, then it opens. New project is stored at once. The Open project dialog (File menu, Mod+O) lists the projects with Open, Rename (the open project: a `renameProject` command; another project: a scratch engine loads, renames and saves it) and Delete (a `ConfirmDialog`; if it is the open project, the last saved one opens, else a new project). Open file (`<input type="file" accept=".toile">`) opens a file as a new stored project. Export project (`export.ts`) uses the share sheet on a touch device when `navigator.canShare({ files })` is true, else a download.
- Without OPFS (an old browser, some private modes) a warning shows, nothing is saved ("Not saved") and Export still works. Two tabs that change the same project are not handled: the last write wins.

## 2D canvas (WebGPU)

```
main.ts ── Gpu.init() ──▶ GpuStore ──┐                       toile-web: Gpu (adapter, device, queue: one for all canvases)
                                     ▼                                  │
PatternPane ── PatternView.attach(canvas) ── new PatternCanvas(gpu, engine, canvas) ── one wgpu surface
   input, ResizeObserver, theme ─▶ panBy / zoomAt / resize / setTheme ─▶ View (in Rust) ─▶ requestAnimationFrame ─▶ render()
                                                                     toile-render: PatternRenderer draws engine.pieces(), the selection and the draft
```

- wgpu 31 with only the WebGPU backend (`default-features = false`; WGSL goes to the browser as text). No WebGL fallback: without WebGPU the 2D pane shows a message and the rest of the app works. Native builds compile the same crates (clippy, tests); only the canvas surface is wasm32-only.
- `PatternCanvas` reads the engine directly (`Rc<RefCell<toile_engine::Engine>>` shared with `Engine`). The renderer has two stroke layers: `Pattern` (pieces; built again when the revision or the selection changes) and `Overlay` (the draft: placed lines, rubber band, square point handles). A layer is built again only when its key or the stroke tolerance changes.
- Input: `PatternView` gives a pointer to `Navigation` first (Space, middle button, fingers), else to `Tools`. A touch tap (under 10 px and 500 ms) is a click; one finger that moves pans. Hit tests are in Rust in mm (`Engine::piece_at`) with a tolerance in CSS px (mouse 6, pen 8, touch 16) converted through the view. Snap to grid uses the minor grid step on the screen (`grid_step` in `ViewSnapshot`, `data-grid-step` on the canvas).
- The view (zoom, pan) is UI state: not a `Command`, not in undo. It lives in Rust (`toile_render::View`) next to the renderer. JS gets a `ViewSnapshot` after each change; the canvas has `data-zoom`, `data-scale`, `data-origin-x/y` for tests.
- Units: mm, y down. Zoom 1 = real size at 96 CSS px per inch (`CSS_PX_PER_MM`). Device px = CSS px × the canvas pixel ratio.
- Draw on demand: one `requestAnimationFrame` after a change, no loop. The canvas size comes from `ResizeObserver` (`device-pixel-content-box` where the browser has it, else round(CSS × devicePixelRatio)), clamped to the device's `maxTextureDimension2D`.
- Strokes: segments as instanced quads with analytic antialiasing in the fragment shader (no MSAA). Widths are in CSS px (tokens), so a line has the same width at every zoom. Béziers are flattened on the CPU to 0.2 device px, again only when the zoom crosses a power of two. Later tickets add a `StrokeStyle` (seam, grain, mesh) and its token, not a new pipeline. A stroke with the `MARKER` flag is a square (point handles).
- The grid is procedural (a fullscreen triangle), pixel-snapped: lines at 1, 10, 100 mm … with a fade between levels, so it is never denser than 6 CSS px.
- Colors are linear sRGB from the tokens, drawn to an `*-srgb` view of the canvas texture. A theme change calls `setTheme` and draws again.
- The 3D pane (ticket 12) and the cloth solver (13) use the same `Gpu` device: add a second canvas class next to `PatternCanvas`.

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
| `npm run test:browser -w @toile/app` | Serves `app/dist/` with a plain static server and tests it in Chromium. `SCREENSHOTS=<folder>` saves screenshots; `ONLY=<text>` runs only the checks whose name has the text. |
| `npm run dev -w @toile/ui` | The component gallery. |

Needs: Rust with the `wasm32-unknown-unknown` target, the wasm-bindgen CLI at the same version as the `wasm-bindgen` crate (`=0.2.130`, the build script checks this), Node 22, and Playwright with Chromium for the browser test (it uses the copy on the machine; it is not a dependency). The browser test starts Chromium with software WebGPU (`--enable-unsafe-webgpu --use-webgpu-adapter=swiftshader --use-angle=vulkan --enable-features=Vulkan`; without the Vulkan flags headless Chromium loses the device at the first canvas frame) and checks pixel colors on the canvas.

## Deploy

`npm run build` writes a static folder, `app/dist/`. Asset URLs are relative, so it works from any folder of any static file server. The server must send `.wasm` files as `application/wasm` (most hosts do); with another type the app still works, but the browser cannot compile the module while it downloads.
