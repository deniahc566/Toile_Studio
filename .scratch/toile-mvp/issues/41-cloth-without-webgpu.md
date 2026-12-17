# 41: Simulate the cloth without WebGPU (the CPU solver in WASM)

**What to build:** On a browser without WebGPU (Safari 17 on iPadOS 17.5.1, ticket 40), the cloth simulates on the CPU: the same VBD solver that is the CPU reference today (`cpu.rs`, `energy.rs`), compiled to WASM and run in a worker, with its positions drawn by the WebGL2 view of ticket 40. The user can simulate, sew, drag the cloth, change the fabric and the pattern while it simulates, see the fit map and export glTF, as with WebGPU, at a smaller mesh if the CPU needs it.

**Blocked by:** 40 Draw the 2D pattern and the 3D view without WebGPU

**Status:** done, except the last box (the iPad numbers: the user records them in ticket 22)

- [x] Without WebGPU, Simulate runs the CPU solver in a worker; the main thread stays responsive (no task over 50 ms from the solver). With WebGPU nothing changes.
- [x] The same features as on the GPU: seams (ticket 16 and 31), the body (ticket 15), drag (ticket 17 and 34), edit while simulating (ticket 19 and 30), fabrics (ticket 18), the fit map on the CPU (ticket 33 has the CPU reference), glTF export (ticket 20).
- [x] Speed: measure the sample bodice and a T-shirt at 20 mm edges in headless Chromium (CPU and WASM, no GPU) and write the frame times in the README. If the default mesh is too slow on the CPU, the app proposes a larger mesh edge length on the CPU path and says so. Use WASM SIMD; threads (SharedArrayBuffer, which needs cross-origin isolation headers on Cloudflare Pages) only if the numbers need them, and say what you chose.
- [x] The cloth on the CPU path equals the CPU reference (a native test and a browser test compare positions after N frames: difference 0).
- [x] Browser checks without WebGPU: simulate the sample bodice to rest, drag, change the fabric, edit a piece while it simulates, the fit map shows, export glTF; the main thread stays responsive.
- [ ] Ticket 22's next try on the user's iPad (iPadOS 17.5.1) records the frame rate and memory on this path.

## Result

- How: the CPU reference solver (`toile_sim::CpuSolver`) runs in a Web Worker (`app/src/viewport/cloth-worker.ts`, `crates/web/src/cloth_worker.rs`) with its own instance of the wasm module (the page sends the compiled module: no second download). The page keeps the setup and draws the frames that come back (`cpu_cloth.rs`, `CpuMesh`); `cloth.rs` gives the simulation, the drag, the fit map and the export one interface for the GPU and the CPU cloth. Messages are transferred `ArrayBuffer`s (`cloth_wire.rs`); at most 2 steps are out. No `SharedArrayBuffer`, no threads. See README "The cloth without WebGPU (ticket 41)".
- Main thread (headless Chromium, WebGL2 on SwiftShader): the longest animation-frame callback while the cloth runs 6–9 ms, the longest cloth-worker message 0.6 ms. The browser still has tasks of 50–80 ms: SwiftShader draws the WebGL2 canvas on the CPU (also with a paused cloth and the camera orbiting); they are not the solver's.
- Same features: seams, the body, the drag (the held patch of ticket 34), a fabric change and a point edit while it simulates (the cloth goes on: carried "kept"/"mapped"), the fit map (`toile_sim::strain` on the page, only when the positions changed), the glTF export (the worker's positions). Simulate, the Simulation menu and the fit map switch are on with WebGL2; the note of ticket 40 is gone.
- Equal to the reference: native `cloth_worker::tests::the_worker_simulates_the_cloth_of_the_cpu_reference` (bit for bit through the wire: body, drag and release, multi-frame steps, reset, state); browser: the worker against the page's CPU reference after 40 frames 0 m (the bodice), with a drag 0 m; fit map against the reference 0 %.
- Speed (one core of the 4-CPU test machine, while two other builds ran: ±20 %): the sample bodice at 20 mm, 1 509 vertices, 24.3 ms a frame in the worker, at rest after 378 frames; the T-shirt (new sample `t-shirt`, used by the tests only) at 20 mm, 2 404 vertices, 38–53 ms a frame. Above 33.3 ms a frame the app proposes a larger edge length once (toast, button "Use 28 mm" for the T-shirt: 1 274 vertices; the cloth goes on with it).
- SIMD: on (`.cargo/config.toml`, `+simd128` for wasm32). Measured on the solver alone (1 923-vertex strip, best of 7): native 19.2 ms, wasm 22.0 ms, wasm + SIMD 21.7 ms: about 1 %, the same numbers bit for bit, and the wasm 10 KB gzip smaller. LLVM vectorises little of the per-vertex 3-vector math; explicit SIMD over 4 vertices of a colour is the next step if the iPad needs it. Threads: not used (they need COOP/COEP headers, and the numbers do not need them yet).
- Size: the wasm grows by 23 KB gzip (20 KB brotli), and the cloth worker's JS chunk is 19.6 KB gzip.
- Not met: the iPad numbers (frame rate and memory on iPadOS 17.5.1) are for ticket 22: the status bar shows the frame time while the cloth simulates.
