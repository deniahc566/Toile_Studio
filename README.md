# Toile

A browser and iPad app to make garment patterns in 2D and drape them in 3D. A Rust engine (compiled to WebAssembly) holds the project; a Svelte 5 app shows it with the `@toile/ui` components.

## Layout

| Path | What it is |
|---|---|
| `Cargo.toml` | Rust workspace. Crates are in `crates/`. |
| `crates/engine/` | `toile-engine`: the one API for every frontend. `Command` in, `Snapshot` out. Project, pieces (`piece.rs`), undo history (`history.rs`), stable IDs (`id.rs`), the outline being drawn (`draft.rs`, UI state), geometry (`Path`: lines and cubic Béziers in mm; area, length, hit tests), segment math (`curve.rs`), point edits (`edit.rs`, `piece/edit.rs`), drag gestures (`gesture.rs`), point and handle hit tests (`hit.rs`). Pure Rust, no web or GPU code. Native unit tests. |
| `crates/tokens/` | `toile-tokens`: the generated `build/tokens.rs` as a crate (`dark`, `light`, `stroke`, `Theme`). |
| `crates/render/` | `toile-render`: draws engine data with wgpu. `View` (zoom, pan, mm ↔ px), `PatternRenderer` (grid + strokes, `pattern.wgsl`), `Palette` from the tokens. No web code; native tests (view math, WGSL validated with naga). |
| `crates/web/` | `toile-web`: the wasm-bindgen bridge. JS classes `Engine` (`snapshot()`, `dispatch(command)`), `Gpu` (the one WebGPU device) and `PatternCanvas` (one surface per canvas; its tool methods are in `pattern_tools.rs` and `pattern_edit.rs`). The TypeScript types of the wire format are in its `lib.rs`. |
| `package.json` | npm workspace root (`ui`, `app`) with the one lockfile and the root commands. |
| `app/` | `@toile/app`: Vite + Svelte 5 SPA in TypeScript (no SvelteKit). |
| `app/src/App.svelte` | The window: menu bar, tool rail, 2D and 3D panes, inspector, status bar. |
| `app/src/engine.svelte.ts` | `EngineStore`: engine status, the last snapshot, `dispatch()`. |
| `app/src/editor.svelte.ts` | `Editor`: the piece selection (UI state), undo, redo, rename, delete, and their keys. |
| `app/src/PiecesPanel.svelte`, `EditMenu.svelte`, `HistoryButtons.svelte` | The pieces list and piece inspector, the Edit menu, the Undo and Redo buttons. |
| `app/src/PointPanel.svelte` | The inspector of the selected points and segments (ticket 05). |
| `app/src/wasm-engine.ts` | Loads the WebAssembly engine. |
| `app/src/gpu.svelte.ts`, `app/src/wasm-gpu.ts` | `GpuStore`: WebGPU status (`loading`, `ready`, `unsupported`, `failed`, `lost`) and the shared `Gpu`. |
| `app/src/PatternPane.svelte` | The 2D pane: the WebGPU canvas and its notices. |
| `app/src/pattern/` | `PatternView` (draw on demand, input → navigation or tools), `Navigation` (wheel, pinch, pan gestures; pure), `Tools` (Select and Draw piece: clicks, taps, keys), canvas size (`ResizeObserver`), zoom label. |
| `app/src/generated/` | wasm-bindgen output (git-ignored). Made by `npm run build:wasm -w @toile/app`. |
| `app/scripts/` | `build-wasm.mjs` (cargo + wasm-bindgen), `browser-test.mjs` (Playwright; the ticket 05 checks are in `browser-test-edit.mjs`). |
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
- Commands: `newProject`, `addPiece { points }`, `renamePiece { piece, name }`, `deletePieces { pieces }`, `undo`, `redo`, and the point edits of the next section. The error message of a refused command is for the user (a toast).
- Undo: the history keeps snapshots of the whole project (pieces are `Arc<Piece>`, so a step copies only the pieces it changes), at most 200 steps. Each command that changes the project is one step with a label (`Snapshot.undo`/`redo`, e.g. "Add piece"). A command that changes nothing makes no step and does not increase `revision`. `newProject` clears the history. A new command type needs no undo code.
- IDs: `PieceId` and `PointId` are numbers from one counter in `Engine`, outside the project and the history, so undo and redo keep them and a new piece never gets the ID of an undone one.
- A piece: points by ID, and a closed outline of segments between them (`Curve::Line` or `Curve::Cubic`). `addPiece` makes the outline clockwise on the screen; it refuses fewer than 3 points, two equal points that follow each other, and an outline without area.
- UI state is not a command and not in undo: the view, the selection, the tool, snap to grid, and the outline being drawn (`Draft`, kept by `PatternCanvas`). Only the closed outline is a command (`addPiece`, one undo step).

## Edit points and curves (ticket 05)

- Commands: `movePoints { points, delta }`, `setPointPosition { point, position }`, `convertSegment { segment, kind: "line" | "cubic" }`, `moveHandle { segment, handle: "start" | "end", position }`, `insertPoint { segment, t }`, `deletePoints { points }`, `setSegmentLength { segment, length }`, and `beginGesture`, `commitGesture`, `cancelGesture`. A `PointId` is unique in the project, so a point needs no piece ID; a segment is named by its start point. Positions are absolute mm.
- Snapshot: each piece has `points [{ id, x, y }]` and `segments [{ start, end, kind, ctrl1, ctrl2, length }]` in outline order (`ctrl1`/`ctrl2`: absolute handle positions of a cubic, else `null`; `length`: arc length, mm).
- Gestures: a drag sends one command per pointer move between `beginGesture` and `commitGesture`. The engine changes at once (the inspector and the canvas follow), and `commitGesture` records the whole drag as one undo step with the label of its first edit. `cancelGesture` (Esc, pointercancel, another tool) puts back the project as at `beginGesture`; IDs are not used again. `undo`/`redo` commit an open gesture first, `newProject` drops it, and `beginGesture` commits an open one. A refused command in a gesture does not stop it (the app sends drag commands with `EngineStore.tryDispatch`: no toast).
- Rules in the engine (`crates/engine/src/piece/edit.rs`): after each edit the piece must have 3 or more points, segments of 0.01 mm or more, and an area; else the command is refused and nothing changes. Edits do not re-orient the outline, so it can be clockwise or counterclockwise: use the sign of the signed area for "outside". Line → curve puts the handles at 1/3 and 2/3 of the chord. `insertPoint` splits with de Casteljau (the shape stays the same). `deletePoints` joins the neighbors with one segment: a line if both sides were lines, else a cubic with the outer handles. `setSegmentLength` scales the segment about its start point: the end point moves along the chord and a curve keeps its shape (the handles scale too), so the new arc length is exact. Curve lengths use adaptive Gauss-Legendre (1e-9 mm).
- Select tool (`app/src/pattern/select-tool.ts`, hit tests and drag math in `crates/web/src/pattern_edit.rs`): a click selects a point or a segment (Shift, Ctrl or ⌘ adds or removes), a drag from empty space or a piece is a marquee, a drag on a point or segment moves the selection (the grabbed point snaps to the grid; handles do not snap), a drag on a curve handle moves it, a double click or double tap on a segment adds a point. Delete or Backspace deletes the selected points (else the selected pieces); the arrow keys move them 1 mm (Shift: 10 mm), one undo step per key. The canvas keeps the pointer (pointer capture) during a Select tool drag.
- The selection has pieces, points and segments (`Editor`); the pieces of selected points and segments are selected too. Handles: square for points (filled when selected), round for curve handles (stroke flag `ROUND`), shown for the selected pieces and the curves that the selection touches.
- Length labels: HTML over the canvas (`pattern/LengthLabels.svelte`, `pointer-events: none`), for the selected segments and the two segments of each selected point. Rust gives their CSS positions after each frame (`PatternCanvas.lengthLabels`).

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
- Strokes: segments as instanced quads with analytic antialiasing in the fragment shader (no MSAA). Widths are in CSS px (tokens), so a line has the same width at every zoom. Béziers are flattened on the CPU to 0.2 device px, again only when the zoom crosses a power of two. Later tickets add a `StrokeStyle` (seam, grain, mesh) and its token, not a new pipeline. A stroke with the `MARKER` flag is a square (point handles); with `MARKER | ROUND` it is a circle (curve handles).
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
