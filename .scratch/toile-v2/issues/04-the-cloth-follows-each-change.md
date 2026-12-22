# 04: The cloth follows each change (no Simulate button)

**What to build:** In the v2 editor the cloth is always live. When the user changes an option, the size, the fabric or a detail, the drape goes on from the current shape and settles. There is no Simulate button.
- New pieces start from the old drape: vertices are mapped by their position in the pattern.
- While a slider moves, a coarse mesh drapes; when it stops, the fine mesh takes over.
- The solver stops when the cloth rests, to save the battery, and starts again on the next change.
- GPU where there is WebGPU; the CPU worker of MVP 41 elsewhere.

**Blocked by:** 01 (MVP 41, the CPU worker, is done)

**Status:** partly done: boxes 1, 2 and 3 are open (see Result)

- [ ] After a change of sleeve length (short to long) on the T-shirt, the cloth is at rest in less than 2 s with WebGPU on a desktop and in less than 6 s on the CPU path (measure in headless Chromium; write the numbers and the frames in the README).
- [ ] Starting from the old drape is measurably faster than starting from the placement (give both numbers).
- [ ] A slider drag keeps 30 frames per second or more with WebGPU (coarse mesh), and the fine mesh follows within 1 s after the release.
- [x] When nothing changes, the solver stops: no GPU or CPU work per frame (browser check).
- [x] CPU = GPU difference 0 still holds for the same steps.

## Result

README: "The cloth follows each change (v2, ticket 04)" has the flow, the numbers and how they were measured (headless Chromium on a 4-CPU machine shared with other agents; SwiftShader runs the GPU solver on the CPU, so no time of a real GPU is measured).

- Box 1, **not met.** Short → long sleeves in the app: at rest 884 frames from the drape (68.6 s on the CPU path here; 14.7 s at 60 frames a second; 2 s and 6 s asked). It varies: 2 127 frames in an earlier run, and one WebGPU run was not at rest in 900 s. The long sleeves do not settle well from any start, and their underarm seams stay 4–16 mm open. The browser checks do not assert this case, because it fails. Possible next steps: a damped settle after a change (the same in `cpu.rs` and `solver.wgsl`), and how the long sleeve lies on the avatar's arms (v2 02 / 05).
- Box 2, **met for the body length only**: 145 frames from the drape, 221 from the placement (native 138 and 216). Size M → L: 182 and 192 (native 270 and 180). Long sleeves: 884 and 731 (native 282 and 726).
- Box 3, **half met.** The fine mesh is back 420–766 ms after the release (SwiftShader). The frame rate of a drag needs a real GPU: not measured.
- Box 4, met: at rest, 3 s with no animation frame asked and no step (WebGPU), and no cloth worker message (CPU path).
- Box 5, met: GPU against the CPU reference after 40 frames of the long-sleeved T-shirt from its first position: 0 m. From a carried state it is not compared. No solver code changed.
- No file format change.
