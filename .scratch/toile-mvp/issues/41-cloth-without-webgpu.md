# 41: Simulate the cloth without WebGPU (the CPU solver in WASM)

**What to build:** On a browser without WebGPU (Safari 17 on iPadOS 17.5.1, ticket 40), the cloth simulates on the CPU: the same VBD solver that is the CPU reference today (`cpu.rs`, `energy.rs`), compiled to WASM and run in a worker, with its positions drawn by the WebGL2 view of ticket 40. The user can simulate, sew, drag the cloth, change the fabric and the pattern while it simulates, see the fit map and export glTF, as with WebGPU, at a smaller mesh if the CPU needs it.

**Blocked by:** 40 Draw the 2D pattern and the 3D view without WebGPU

**Status:** ready-for-agent

- [ ] Without WebGPU, Simulate runs the CPU solver in a worker; the main thread stays responsive (no task over 50 ms from the solver). With WebGPU nothing changes.
- [ ] The same features as on the GPU: seams (ticket 16 and 31), the body (ticket 15), drag (ticket 17 and 34), edit while simulating (ticket 19 and 30), fabrics (ticket 18), the fit map on the CPU (ticket 33 has the CPU reference), glTF export (ticket 20).
- [ ] Speed: measure the sample bodice and a T-shirt at 20 mm edges in headless Chromium (CPU and WASM, no GPU) and write the frame times in the README. If the default mesh is too slow on the CPU, the app proposes a larger mesh edge length on the CPU path and says so. Use WASM SIMD; threads (SharedArrayBuffer, which needs cross-origin isolation headers on Cloudflare Pages) only if the numbers need them, and say what you chose.
- [ ] The cloth on the CPU path equals the CPU reference (a native test and a browser test compare positions after N frames: difference 0).
- [ ] Browser checks without WebGPU: simulate the sample bodice to rest, drag, change the fabric, edit a piece while it simulates, the fit map shows, export glTF; the main thread stays responsive.
- [ ] Ticket 22's next try on the user's iPad (iPadOS 17.5.1) records the frame rate and memory on this path.
