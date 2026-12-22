# 04: The cloth follows each change (no Simulate button)

**What to build:** In the v2 editor the cloth is always live. When the user changes an option, the size, the fabric or a detail, the drape goes on from the current shape and settles. There is no Simulate button.
- New pieces start from the old drape: vertices are mapped by their position in the pattern.
- While a slider moves, a coarse mesh drapes; when it stops, the fine mesh takes over.
- The solver stops when the cloth rests, to save the battery, and starts again on the next change.
- GPU where there is WebGPU; the CPU worker of MVP 41 elsewhere.

**Blocked by:** 01 (MVP 41, the CPU worker, is done)

**Status:** done but for the times of boxes 1 and 3 (see Result)

- [ ] After a change of sleeve length (short to long) on the T-shirt, the cloth is at rest in less than 2 s with WebGPU on a desktop and in less than 6 s on the CPU path (measure in headless Chromium; write the numbers and the frames in the README).
- [x] Starting from the old drape is measurably faster than starting from the placement (give both numbers).
- [ ] A slider drag keeps 30 frames per second or more with WebGPU (coarse mesh), and the fine mesh follows within 1 s after the release.
- [x] When nothing changes, the solver stops: no GPU or CPU work per frame (browser check).
- [x] CPU = GPU difference 0 still holds for the same steps.

## Result

README: "The cloth follows each change (v2, ticket 04)" has the flow, the numbers and how they were measured (headless Chromium on a 4-CPU machine shared with other agents; SwiftShader runs the GPU solver on the CPU, so no time of a real GPU is measured).

**What goes on from the drape:** the size, the fabric, and each number option (body length, sleeve length, neck depth, band width). **What starts from the placement:** another detail (neckline or sleeve), the other kind of body, and a remake that opens a seam 30 mm more than before.

- Box 1, **not met.** Short → long sleeves rests after 222 frames: 3.7 s at 60 frames a second (2 s asked), 13.7 s here on the CPU path (6 s asked). It is another detail, so it starts from the placement; from the drape it took 444 frames and left a seam 1.4 mm open. A next step: a damped settle after a change (the same in `cpu.rs` and `solver.wgsl`).
- Box 2, met: body length 60 → 64 cm, 88 frames from the drape and 182 from the placement. The size M → L gains little (191 and 213). The other options are in the README. The ticket's short → long sleeves does not gain (box 1).
- Box 3, **not met here.** The fine mesh was back 904 and 1 081 ms after the release in two runs (SwiftShader, 1 s asked). The frame rate of a drag needs a real GPU: not measured.
- Box 4, met: at rest, 3 s with no animation frame asked and no step (WebGPU), and no cloth worker message (CPU path).
- Box 5, met: GPU against the CPU reference after 40 frames of the long-sleeved T-shirt from its first position: 0 m. From a carried state it is not compared. No solver code changed.
- No file format change.
- To know: the touch layout check of ticket 03 failed once in four runs after the merge of ticket 15 (the page was 1254 px wide in a 1024 px window, just after a theme change and a resize). The cause is not proven; a slow close of the Settings panel is likely.
