# 04: The cloth follows each change (no Simulate button)

**What to build:** In the v2 editor the cloth is always live. When the user changes an option, the size, the fabric or a detail, the drape goes on from the current shape and settles. There is no Simulate button.
- New pieces start from the old drape: vertices are mapped by their position in the pattern.
- While a slider moves, a coarse mesh drapes; when it stops, the fine mesh takes over.
- The solver stops when the cloth rests, to save the battery, and starts again on the next change.
- GPU where there is WebGPU; the CPU worker of MVP 41 elsewhere.

**Blocked by:** 01 (MVP 41, the CPU worker, is done)

**Status:** ready-for-agent

- [ ] After a change of sleeve length (short to long) on the T-shirt, the cloth is at rest in less than 2 s with WebGPU on a desktop and in less than 6 s on the CPU path (measure in headless Chromium; write the numbers and the frames in the README).
- [ ] Starting from the old drape is measurably faster than starting from the placement (give both numbers).
- [ ] A slider drag keeps 30 frames per second or more with WebGPU (coarse mesh), and the fine mesh follows within 1 s after the release.
- [ ] When nothing changes, the solver stops: no GPU or CPU work per frame (browser check).
- [ ] CPU = GPU difference 0 still holds for the same steps.
