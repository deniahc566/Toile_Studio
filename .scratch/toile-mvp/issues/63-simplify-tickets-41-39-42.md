# 63: Simplify the code of tickets 41, 39 and 42 (/simplify)

**What to build:** The user asked to run /simplify before every merge (2026-12-17). Tickets 41, 39 and 42 were merged before that rule, so /simplify ran on `git diff d1327f4..add23ee` afterwards: four read-only reviews (reuse, simplification, efficiency, altitude). This ticket applies their findings, deduplicated below. It is a cleanup: no feature changes, except where a line says so.

**Blocked by:** None.

**Status:** ready-for-agent

## Rules

- Do not change the solver's math or the order of its floating-point operations (`crates/sim/src/cpu.rs`, `energy.rs`, `solver.wgsl`). Data movement around it is fine. The browser test's GPU-vs-CPU and worker-vs-reference comparisons must still give 0 m, and the fit map 0 %.
- Each fix is one commit (or a few related ones) with a plain message, so a fix can be reverted alone.
- Skip a fix that turns out to change intended behaviour or to need changes far outside the diff: say so in the Result.

## Fix

### The CPU cloth (ticket 41: `crates/web/src/cloth*.rs`, `cpu_cloth.rs`, `simulation.rs`, `fit_map.rs`, `app/src/viewport/`)

- [ ] **One frame path without copies.** `Frame.positions` becomes `Vec<Vec3>` (glam has the bytemuck feature; the wire's `list` takes any Pod). The worker encodes `w.list(&solver.x)` into a `Writer` with the exact capacity; the page moves the Vec into `CpuCloth` in `take_frame` and writes `bytemuck::cast_slice(&self.positions)` into `CpuMesh`. Better if simple: decode only the header in `on_message` and copy positions and normals once in `take_frame` (frames that are dropped are never decoded).
- [ ] **One `vec4_positions(&[Vec3])`** in `toile_sim::gpu` (today the private `first_positions`), used at all the sites that pack positions as vec4 with w = 1 (`cloth.rs` `shown_positions`, `cloth_worker.rs` `ReadPositions`, `simulation.rs`, `fit_map.rs`, `gpu.rs` `set_state`). The GPU arm of `Cloth::shown_positions` is `read_positions`. The CPU drag pick takes `CpuCloth::positions()` directly (no vec4 round trip).
- [ ] **Vertex normals:** use `toile_avatar::scene::smooth_normals` with the setup's draw indices computed once per setup (worker and page), or compute each face normal once and gather; drop `cloth_worker::vertex_normals`. The normals are only drawn.
- [ ] **The `Cloth` interface does not leak.** Move the variant-specific code of `simulation.rs` into `cloth.rs`: `Cloth::advance(gpu, holds) -> bool` ("a new frame to draw"), `Cloth::before_draw(queue)` (no-op on the GPU), `Cloth::error()` and `Cloth::frame_ms()` (None on the GPU), `impl Drop for CpuCloth` posting `Clear`, one `cpu_solver()` predicate for the three `api == WebGl2` checks. `Read` moves to `cloth.rs`. Small per-frame allocations go (`Inbox::receive` returns an Option, `motions` reuses its Vec, the GPU returns `Option<Motion>`).
- [ ] **One epoch.** Keep `Inbox.epoch`; drop `WorkerLink.epoch` and the `epoch` fields of `Request::Setup`, `Reset` and `State` (the worker ignores them; only `Step`'s epoch is echoed).
- [ ] **No setup clone to encode it:** the `Setup` request borrows the setup (or `encode_setup(epoch, params, &setup, body)` with exact capacity); `write_setup` ignores `body` already.
- [ ] **No reset right after building a CPU cloth** (`build_cloth` calls `reset()` after `CpuCloth::new`: a second solver build in the worker, normals twice, a second mesh upload). Do not change `CpuSolver::reset` in `cpu.rs`.
- [ ] **The body field is not serialised again**, if it stays simple: JavaScript already holds the field's bytes (`ViewportView`); post them to the cloth worker from JavaScript and drop `Request::Body` (saves about 6.6 MB of page wasm memory on the iPad at the first Simulate). If it is not simple, at least borrow the bytes on encode and decode. After ticket 44 this happens on each change of the avatar measurements while the cloth runs, not once per session (`WorkerLink::send_body` in `cpu_cloth.rs`): also keep a `Weak<Body>` or a generation number instead of the strong `Arc<Body>` in `body_sent`, and copy the incoming field once (`set_body` takes a `Uint8Array` and copies it straight into the `Vec<u16>`, here and in the cloth worker).
- [ ] **No polling on the CPU path:** `#frame` in `simulation.svelte.ts` returns `more` only when a frame came or a step can be sent; the worker's `onFrame` wakes the loop (check that a re-mesh read still gets a wake-up). Battery on the iPad.
- [ ] **Fit map on the CPU:** build the slot-to-triangle adjacency once per `CpuCloth` and reuse the output Vec (`slot_strains_with(setup, &adjacency, x, &mut out)` next to `slot_strains`, the same loop, the same results). Drop `ViewportRenderer::has_fit_strains` (the `strained` flag alone decides).
- [ ] **The fit-map test hook does not branch on the solver.** `read_cloth_strains` on the CPU computes the strains of the worker's positions (read them, then `slot_strains`), as on the GPU ("the strain of the solver's positions now"); `fitMapTestHook` reads both with `Promise.all`; drop `FitMapCanvas.solver` and the `solver` getter. Keep the CPU check's pixel test as the real check.
- [ ] **One error convention for keys.** `buildCloth` throws `message_error(&Message::new("simulation.notReady"))`; `ClothMotion.error` becomes `stopped: bool` and the app sets `simulation.stopped`; one `keyOf(error)` in `i18n.svelte.ts` used by `simulation.svelte.ts` and `reasonOf`; `errorText` and `reasonOf` merge (`errorText(error, fallback)`).
- [ ] **`prepareBody`:** one guard (`first = !bodyWanted`), a `finally` for `#solverStarting`; the doc of `clothSync` "body" says it also waits for the cloth worker. The cloth worker starts without waiting for the avatar if that is simple.
- [ ] **The slow-CPU proposal uses the fabric rule:** cap the proposed edge by `meshEdgeLimit(properties)` of the pieces' fabrics (`app/src/fabric/fabric.ts`) instead of the fixed 40 mm, so the app never proposes an edge that its own inspector warns about. (A behaviour change the review found: say it in the Result.)
- [ ] Small: merge `startClothWorker` into `startAppClothWorker`; inline `slowMessage` and `useEdgeLabel`; one helper for "an Error's message or a fallback" in `cpu_cloth.rs`; `Writer::bytes` goes (use `list`); `strip_setup` in `cloth_wire.rs` tests and `strip_over_a_ball` share one fixture.

### Ticket 42 (`crates/sim/src/gpu.rs`, around the solver, not in it)

- [ ] `GpuCloth::reset` and `set_state` share one `restart(...)` (the energy-check reset block and the encode/submit tail); `slack` is computed from `setup.masses` there, not stored.
- [ ] The `changes` buffer is created zeroed by wgpu (`create_buffer`), not uploaded from a zero Vec.

### Ticket 39 (i18n)

- [ ] `<html lang>` has one owner: `ToileProvider`; drop it from `followLocale`.
- [ ] `EngineMessage` is declared once (import the generated type, `Partial`/`Omit` where needed).
- [ ] The fit levels use `ui.fits`, `ui.tight`, `ui.tooTight` from `@toile/ui`; drop `fit.fits/tight/tooTight` from both catalogs; `fitBins` uses `plain()` and loses its `locale` parameter.
- [ ] `@toile/ui`: one `getUiText()` in `context.ts` returning `{ text(key, values?), number(v, d) }` bound to the provider's locale, used by the 9 components that each repeat `getLocale()` + `uiText`/`formatNumber`.
- [ ] Dead or duplicated bits: `LOCALES` (unused) and `isLocale` (use one list); `formatNumber`/`formatPlain` share the comma step; `LocaleState` becomes a module `$state`; `MANIFESTS` is not exported; `FabricPanel`'s `fixed` alias of `num` goes.
- [ ] The redundant test in `app/src/tests/i18n.test.ts` (key counts, already covered) goes, and `|| !(key in vi)`; `catalogs` is not exported.

### Tests and samples

- [ ] `app/scripts/browser-test-cpu.mjs` and `browser-test-i18n.mjs` use the shared helpers (put `mm`, `hook`, `seams`, `waitForState`, `picture` with the device pixel ratio, `warm`, `blue`, `onCloth`, `open` for a plain browser, `waitForStatus` on the helper object that `browser-test.mjs` passes, or in one shared module) instead of their copies.
- [ ] `crates/engine/src/sample.rs`: one helper builds the pieces, curves, seams and placement for both the bodice and the T-shirt.

## Skipped, with the reason

- The message-key lists (`KEYS` in `error.rs` and the others, `messageKeys()`): replacing them with a source scan is fragile (keys built with `format!`); keep them. A test that each `key()` of `MeshError`, `LoadError`, `AllowanceError`, `MeasurementField` and `FabricValue` is in its list would close the drift: add it if it is short.
- The `NewProject { name }` / `AddPiece { name }` test boilerplate (about 200 lines in 29 files): worth a helper, but it touches the same test files as the running tickets 44 and 45: do it after they merge (a later cleanup).
- Moving `ClothSetup`'s bytes and checks into `toile_sim` (`cloth_wire.rs` `write_setup`/`read_setup`/`check_setup`): about 200 lines moved for cohesion only; later.
- A shared bounds-checked `Reader` for `cloth_wire.rs` and `toile_mesher`: two crates, low value.
- Lazy loading of the second language's catalog (about 10 KB gzip): later, with a size measurement.
- Worker read replies and their JS round trip (two extra copies per re-mesh read): low value.
- `CpuCloth`'s `strained` and `unwritten` flags as one revision counter: fine as is.
- `manifest.vi.webmanifest` duplicates the icon list: fine as is.
- The `drag.rs` tolerances and the 250 ms long-task backstop: the reviews found them right.

## Checks

- [ ] `npm run check:all` passes; the CPU checks give 0 m and 0 %; the frame time of the CPU path is not worse (measure the T-shirt `benchmark` before and after, paired runs).
- [ ] README updated where it describes what changed (the cloth worker's messages, the fit map on the CPU).
