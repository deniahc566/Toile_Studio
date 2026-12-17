# 63: Simplify the code of tickets 41, 39 and 42 (/simplify)

**What to build:** The user asked to run /simplify before every merge (2026-12-17). Tickets 41, 39 and 42 were merged before that rule, so /simplify ran on `git diff d1327f4..add23ee` afterwards: four read-only reviews (reuse, simplification, efficiency, altitude). This ticket applies their findings, deduplicated below. It is a cleanup: no feature changes, except where a line says so.

**Blocked by:** None.

**Status:** done

## Rules

- Do not change the solver's math or the order of its floating-point operations (`crates/sim/src/cpu.rs`, `energy.rs`, `solver.wgsl`). Data movement around it is fine. The browser test's GPU-vs-CPU and worker-vs-reference comparisons must still give 0 m, and the fit map 0 %.
- Each fix is one commit (or a few related ones) with a plain message, so a fix can be reverted alone.
- Skip a fix that turns out to change intended behaviour or to need changes far outside the diff: say so in the Result.

## Fix

### The CPU cloth (ticket 41: `crates/web/src/cloth*.rs`, `cpu_cloth.rs`, `simulation.rs`, `fit_map.rs`, `app/src/viewport/`)

- [x] **One frame path without copies.** `Frame.positions` becomes `Vec<Vec3>` (glam has the bytemuck feature; the wire's `list` takes any Pod). The worker encodes `w.list(&solver.x)` into a `Writer` with the exact capacity; the page moves the Vec into `CpuCloth` in `take_frame` and writes `bytemuck::cast_slice(&self.positions)` into `CpuMesh`. Better if simple: decode only the header in `on_message` and copy positions and normals once in `take_frame` (frames that are dropped are never decoded).
- [x] **One `vec4_positions(&[Vec3])`** in `toile_sim::gpu` (today the private `first_positions`), used at all the sites that pack positions as vec4 with w = 1 (`cloth.rs` `shown_positions`, `cloth_worker.rs` `ReadPositions`, `simulation.rs`, `fit_map.rs`, `gpu.rs` `set_state`). The GPU arm of `Cloth::shown_positions` is `read_positions`. The CPU drag pick takes `CpuCloth::positions()` directly (no vec4 round trip).
- [x] **Vertex normals:** use `toile_avatar::scene::smooth_normals` with the setup's draw indices computed once per setup (worker and page), or compute each face normal once and gather; drop `cloth_worker::vertex_normals`. The normals are only drawn.
- [x] **The `Cloth` interface does not leak.** Move the variant-specific code of `simulation.rs` into `cloth.rs`: `Cloth::advance(gpu, holds) -> bool` ("a new frame to draw"), `Cloth::before_draw(queue)` (no-op on the GPU), `Cloth::error()` and `Cloth::frame_ms()` (None on the GPU), `impl Drop for CpuCloth` posting `Clear`, one `cpu_solver()` predicate for the three `api == WebGl2` checks. `Read` moves to `cloth.rs`. Small per-frame allocations go (`Inbox::receive` returns an Option, `motions` reuses its Vec, the GPU returns `Option<Motion>`).
- [x] **One epoch.** Keep `Inbox.epoch`; drop `WorkerLink.epoch` and the `epoch` fields of `Request::Setup`, `Reset` and `State` (the worker ignores them; only `Step`'s epoch is echoed).
- [x] **No setup clone to encode it:** the `Setup` request borrows the setup (or `encode_setup(epoch, params, &setup, body)` with exact capacity); `write_setup` ignores `body` already.
- [x] **No reset right after building a CPU cloth** (`build_cloth` calls `reset()` after `CpuCloth::new`: a second solver build in the worker, normals twice, a second mesh upload). Do not change `CpuSolver::reset` in `cpu.rs`.
- [x] **The body field is not serialised again**, if it stays simple: JavaScript already holds the field's bytes (`ViewportView`); post them to the cloth worker from JavaScript and drop `Request::Body` (saves about 6.6 MB of page wasm memory on the iPad at the first Simulate). If it is not simple, at least borrow the bytes on encode and decode. After ticket 44 this happens on each change of the avatar measurements while the cloth runs, not once per session (`WorkerLink::send_body` in `cpu_cloth.rs`): also keep a `Weak<Body>` or a generation number instead of the strong `Arc<Body>` in `body_sent`, and copy the incoming field once (`set_body` takes a `Uint8Array` and copies it straight into the `Vec<u16>`, here and in the cloth worker).
- [x] **No polling on the CPU path:** `#frame` in `simulation.svelte.ts` returns `more` only when a frame came or a step can be sent; the worker's `onFrame` wakes the loop (check that a re-mesh read still gets a wake-up). Battery on the iPad.
- [x] **Fit map on the CPU:** build the slot-to-triangle adjacency once per `CpuCloth` and reuse the output Vec (`slot_strains_with(setup, &adjacency, x, &mut out)` next to `slot_strains`, the same loop, the same results). Drop `ViewportRenderer::has_fit_strains` (the `strained` flag alone decides).
- [x] **The fit-map test hook does not branch on the solver.** `read_cloth_strains` on the CPU computes the strains of the worker's positions (read them, then `slot_strains`), as on the GPU ("the strain of the solver's positions now"); `fitMapTestHook` reads both with `Promise.all`; drop `FitMapCanvas.solver` and the `solver` getter. Keep the CPU check's pixel test as the real check.
- [x] **One error convention for keys.** `buildCloth` throws `message_error(&Message::new("simulation.notReady"))`; `ClothMotion.error` becomes `stopped: bool` and the app sets `simulation.stopped`; one `keyOf(error)` in `i18n.svelte.ts` used by `simulation.svelte.ts` and `reasonOf`; `errorText` and `reasonOf` merge (`errorText(error, fallback)`).
- [x] **`prepareBody`:** one guard (`first = !bodyWanted`), a `finally` for `#solverStarting`; the doc of `clothSync` "body" says it also waits for the cloth worker. The cloth worker starts without waiting for the avatar if that is simple.
- [x] **The slow-CPU proposal uses the fabric rule:** cap the proposed edge by `meshEdgeLimit(properties)` of the pieces' fabrics (`app/src/fabric/fabric.ts`) instead of the fixed 40 mm, so the app never proposes an edge that its own inspector warns about. (A behaviour change the review found: say it in the Result.)
- [x] Small: merge `startClothWorker` into `startAppClothWorker`; inline `slowMessage` and `useEdgeLabel`; one helper for "an Error's message or a fallback" in `cpu_cloth.rs`; `Writer::bytes` goes (use `list`); `strip_setup` in `cloth_wire.rs` tests and `strip_over_a_ball` share one fixture.

### Ticket 42 (`crates/sim/src/gpu.rs`, around the solver, not in it)

- [x] `GpuCloth::reset` and `set_state` share one `restart(...)` (the energy-check reset block and the encode/submit tail); `slack` is computed from `setup.masses` there, not stored.
- [x] The `changes` buffer is created zeroed by wgpu (`create_buffer`), not uploaded from a zero Vec.

### Ticket 39 (i18n)

- [x] `<html lang>` has one owner: `ToileProvider`; drop it from `followLocale`.
- [x] `EngineMessage` is declared once (import the generated type, `Partial`/`Omit` where needed).
- [x] The fit levels use `ui.fits`, `ui.tight`, `ui.tooTight` from `@toile/ui`; drop `fit.fits/tight/tooTight` from both catalogs; `fitBins` uses `plain()` and loses its `locale` parameter.
- [x] `@toile/ui`: one `getUiText()` in `context.ts` returning `{ text(key, values?), number(v, d) }` bound to the provider's locale, used by the 9 components that each repeat `getLocale()` + `uiText`/`formatNumber`.
- [x] Dead or duplicated bits: `LOCALES` (unused) and `isLocale` (use one list); `formatNumber`/`formatPlain` share the comma step; `LocaleState` becomes a module `$state`; `MANIFESTS` is not exported; `FabricPanel`'s `fixed` alias of `num` goes.
- [x] The redundant test in `app/src/tests/i18n.test.ts` (key counts, already covered) goes, and `|| !(key in vi)`; `catalogs` is not exported.

### Tests and samples

- [x] `app/scripts/browser-test-cpu.mjs` and `browser-test-i18n.mjs` use the shared helpers (put `mm`, `hook`, `seams`, `waitForState`, `picture` with the device pixel ratio, `warm`, `blue`, `onCloth`, `open` for a plain browser, `waitForStatus` on the helper object that `browser-test.mjs` passes, or in one shared module) instead of their copies.
- [x] `crates/engine/src/sample.rs`: one helper builds the pieces, curves, seams and placement for both the bodice and the T-shirt.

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

- [x] `npm run check:all` passes; the CPU checks give 0 m and 0 %; the frame time of the CPU path is not worse (measure the T-shirt `benchmark` before and after, paired runs).
- [x] README updated where it describes what changed (the cloth worker's messages, the fit map on the CPU).

## Result

Every line of the Fix list is done, one commit (or a few) each, on branch `claude/ticket-63`; nothing of the list was skipped. The solver's math is unchanged (`cpu.rs`, `energy.rs`, `solver.wgsl` untouched): every GPU-against-CPU and worker-against-reference comparison of the browser checks gives 0 m, every fit map 0 %.

- **The cloth worker (ticket 41).** One epoch (the inbox's; only `Step` carries it). The page writes its setup without a copy, in one Vec of its exact size (`encode_setup`; a debug assertion checks `setup_size`). A frame is its head, the vertex count, the positions and the normals: the worker writes the solver's positions as they are (`encode_frame`, one allocation); the page reads only the head of each frame (36 bytes) and copies the positions and normals of the newest one once, from the message into the cloth; the mesh gets them by `cast_slice`. The normals are `smooth_normals` with the setup's draw indices (made once per setup, worker and page); `vertex_normals` goes. `toile_sim::gpu::vec4_positions` is the one vec4 packing (GPU uploads, the worker's read, the test hooks, the fit map's strip); the CPU drag pick takes the shown positions as they are. `Cloth` has `advance`, `before_draw`, `start`, `waits`, `error`, `frame_ms` and `motions(each)` (no Vec per frame), `CpuCloth`'s drop posts `Clear`, `GpuShared::cpu_solver()` is the one test of the API; `simulation.rs` has no variant match left but the constructor. A new CPU cloth is not reset after it is built. The collision field: `setBody` takes a `Uint8Array` and keeps it; `send_body` posts a copy of those JavaScript bytes to the worker once per field (a `Weak<Body>` of the field sent last; this covers ticket 44's new field per avatar); `Request::Body` goes; page and worker copy the bytes once, straight into the field's values (`Body::from_header`). The fit map on the CPU makes the slot-to-triangle adjacency once per cloth and reuses its strains Vec (`slot_strains_with`); `has_fit_strains` goes. The fit map's test hook reads the worker's positions and gives the reference's strains of them with `Promise.all`, as on the GPU (the CI failure of 0.0019 % in ticket 44's run was the race of the old two-step read; after the change 5 of 5 runs give 0 %); the `solver` getter goes. `buildCloth` throws `simulation.notReady` as an engine message, `ClothMotion.stopped` replaces `error`, one `keyOf(error)`, and `reasonOf` merges into `errorText(error, fallback)`. `prepareBody` (ticket 44 had already made it one flow): the cloth worker starts without the avatar, `#solverStarting` is cleared in one `finally`, the `"body"` doc names the worker. The small items: one `startAppClothWorker`, the toast texts inline, `text_of` in `cpu_cloth.rs`, `Writer::bytes` goes, one test strip for the wire and the worker.
- **No polling without WebGPU.** `#frame` asks for the next animation frame only after a frame came or while a step can be sent (`ClothMotion.waits`); each frame that comes back wakes the view (also a frame of an epoch before, since it frees a step); after a re-mesh read that builds nothing, `#remesh` asks for a frame. A first version asked for none after a frame came either; in 8 paired runs the time between shown frames was then 0–29 ms longer than before in 6 of them (headless Chromium wakes later from a worker message than from a running frame loop). With one more frame after a frame came (the ticket's wording), 4 paired runs gave the same as before (median 79.0 against 76.8 ms, within the noise).
- **The slow-CPU proposal (a behaviour change).** The proposed mesh edge length is capped at the smallest `meshEdgeLimit` of the placed pieces' fabrics (their project fabric, else the default fabric), not at 40 mm: the app never proposes an edge length that its inspector warns about. The T-shirt (cotton poplin, limit 34 mm) gets 28–31 mm proposed; the check allows 21–40 mm.
- **Ticket 42.** `GpuCloth::reset` and `set_state` share `restart()`; the slack comes from `setup.masses` there; the `changes` buffer is made zeroed by wgpu.
- **Ticket 39.** `<html lang>` is `ToileProvider`'s only; `EngineMessage` is the generated type; the fit levels use `ui.fits`, `ui.tight`, `ui.tooTight` (three app keys go; `fitBins(scale)` uses `plain()`); `getUiText()` in `@toile/ui` serves the nine components (`getLocale` goes); one list of locales for `isLocale` (`LOCALES` not exported), one decimal-comma step, the language a module `$state`, `MANIFESTS` and `catalogs` not exported, `FabricPanel`'s `fixed` goes; the redundant i18n test and `!(key in vi)` go.
- **Tests and samples.** `browser-test.mjs` has the 3D helpers once (`mm`, `simulationInfo`, `seamGaps`, `picture3d` with the device pixel ratio, `warm`, `blue`, `onCloth`, `openPlain`: one Chromium without WebGPU for the WebGL2 and the CPU checks); the CPU checks use them and ticket 44's `waitForCanvasData`; the Vietnamese checks use `openApp` (it now takes the status text to wait for) and `waitForStatus`. The other check files (sim, remesh, fabric, drag, fit) still have their own copies of some of these: outside the two files of this line, a later cleanup. `sample.rs`: `front_and_back`, `add_piece` and `place` build the bodice, the T-shirt and the folded bodice; the three sample files are the same, byte for byte.
- **From the Skipped list:** the short test that each key of `MeshError`, `LoadError`, `AllowanceError`, `MeasurementField` and `FabricValue` is in a key list is added (`message.rs`, the mesher's `lib.rs`).
- **Benchmark** (the T-shirt check, CPU path; the build of 89072ea in its own worktree with its own scripts, and this branch, one after the other, 12 pairs, load 2–100 from the other agents' builds): the worker alone (`benchmark`, 60 frames) 38.5–61.0 ms, median 43.7, before; 37.3–54.8 ms, median 44.4, after: the same within the noise. Before the first change, in this worktree: 38.9 and 39.9 ms. The worker's frame while it draws (frames 11–40), in the last 4 pairs (the final loop rule): 54.6–77.7 ms (median 63.1) before, 49.5–80.9 ms (median 57.9) after. The longest cloth-worker message on the main thread: 0.5–7.8 ms before, 0.2–0.4 ms in most runs after.
- **Size:** the wasm is 2.5 KB smaller than ticket 43's build (3 688 646 against 3 691 126 bytes; gzip the same).
- **Full check** (`npm run check:all` after the merge of tickets 43, 44 and 45, c87c314; load 5–80 from the other agents): Rust fmt and clippy clean, 519 Rust tests passed; `@toile/ui` svelte-check 0 errors, 59 tests; the app svelte-check 0 errors, 386 tests; the browser test 125 passed, 1 failed: "Show mesh: the page stays responsive while the worker meshes a large piece" (a task of 811 ms under load; HANDOFF lists it as flaky), which passed alone (longest task 0 ms). In that run the T-shirt on the CPU: 37.8 ms alone, 47.7 ms while it draws, 52.4 ms between shown frames, "Use 31 mm"; every GPU-against-CPU and worker-against-reference comparison 0 m, every fit map 0 %.
- **After ticket 64** landed on main (merged into this branch with no conflict, after the full check): Rust fmt and clippy clean, the engine and web library tests (228 and 28) passed; the app svelte-check 0 errors, 387 tests; the browser checks of the CPU path (4: 0 m, 0 %; the T-shirt 37.3 ms alone, 39.0 ms while it draws) and of the fabric library (2) passed.
- **Flaky under load:** "Fabric (ticket 30): the sample bodice at rest goes on from its shape in Denim, then Silk satin" timed out once waiting for rest (240 s) with a load average of 66; it passed alone (0 m against the CPU).

