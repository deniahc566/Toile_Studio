# 15: Collide with the avatar

**What to build:** A piece on an arrangement point falls onto the avatar and stays on the body. It does not go through the avatar.

**Blocked by:** 13 Hanging cloth: first GPU solver, 14 Arrangement

**Status:** ready-for-agent

- [x] A signed distance field (SDF) of the avatar is made once, off the main thread.
- [x] Cloth vertices stay outside the avatar. Cloth thickness and friction have an effect.
- [x] The SDF uses only WebGPU default features (r16float, or r32float with manual trilinear filtering).
- [x] Test: after the cloth comes to rest, no vertex is inside the avatar.

## Notes

- SDF: `toile_sim::Body`, the mannequin's analytic signed distance on a 1 cm grid (161 × 184 × 56 nodes, f16, about 3.3 MB), plus the floor. It is made at run time in a Web Worker with the app's wasm module (`bodyField()`, about a second), not at build time, so the download stays small. A narrow band (exact values only within 5 cm of the surface) keeps it fast.
- GPU: an `r16float` 3D texture read with `textureLoad` and trilinear interpolation in the shader (no sampler, no optional feature), a `Body` uniform, and a `contacts` buffer. `solve` uses 6 of the 8 storage buffers, so 2 are free for 16 and 17. `predict` uses 4.
- Contact term in the vertex's block, the same in `energy.rs` and `solver.wgsl`:
  - a penalty starting at `2 mm + thickness/2`;
  - lagged Coulomb friction;
  - friction in the step's start point for vertices that touch;
  - a hard limit at half the contact distance (`keep_out`).
- Pins: kept. Without them a lone piece slides down the near-vertical body to the floor (tested). Seams (16) should replace them for sewn pieces.
- `gravity_start`: stays per piece. Giving touching vertices the whole gravity drop made pinned cloth on the body tremble and never come to rest.
- Tests:
  - Native (`crates/sim/tests/body.rs`): no vertex inside at rest; push-out; a lone piece slides off; friction on a slope; thickness gap.
  - Browser: an arm piece rests on the body with no vertex inside; GPU and CPU agree exactly after 40 frames with contact.
