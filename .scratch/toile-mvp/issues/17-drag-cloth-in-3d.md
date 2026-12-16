# 17: Drag cloth in 3D

**What to build:** While the simulation runs, the user can take the cloth with the mouse, a finger or the pen and pull it. When the user releases it, the cloth falls back.

**Blocked by:** 13 Hanging cloth: first GPU solver

**Status:** ready-for-agent

- [x] Pointer down on the cloth takes the nearest vertex. Drag moves it in the view plane. Release lets it go.
- [x] Works with mouse, touch and pen.
- [x] Picking does not stall each frame on a GPU readback.

## Notes

- Spring `½ k |x − target|²` on the dragged vertex (`toile_sim::Drag`, k = 50 N/m), in its 3 × 3 block in `solve`: the same in `cpu.rs` and `solver.wgsl` (a 32-byte uniform at binding 16, no storage buffer). `Drag::for_setup` refuses pins and non-finite targets, clamps k (≤ 1e5 N/m) and the target (≤ 2 m from the first position).
- Pick: one async readback of the positions per press (`pickCloth`), then the camera ray against the cloth triangles (`drag::pick`), the nearest unpinned corner; the avatar hides the cloth; a near miss takes the nearest vertex on the screen (6/8/16 px). The press waits a few frames; its moves catch up.
- Input: the 3D pane now uses `PointerPolicy` (pen mode, palms, held presses; no long press in 3D) with `ViewportInput` as its sink. A drag on empty space orbits; two fingers pinch; a second finger or the pen lets the cloth go.
- Found: a stiff spring (200–2000 N/m) stretches the triangles around the vertex so far that, after the release, 6 steps × 6 iterations do not take the energy out (cotton at 20 and 30 mm edge: the cloth swings farther than it was pulled, for many seconds; a pull up in the cloth's plane stays up). Hence the soft spring; the solver is not changed. On the torso, a pull up falls back 40–80 % in 2–3 s, then creeps, and the rest watch can stop it 2–5 cm higher. See README (Drag the cloth).
- Tests: `crates/sim/tests/drag.rs`, `app/src/tests/viewport-input.test.ts`, `app/scripts/browser-test-drag.mjs`.
