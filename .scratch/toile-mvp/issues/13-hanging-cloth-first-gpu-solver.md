# 13: Hanging cloth: first GPU solver

**What to build:** The user presses Simulate and a piece, pinned at two points, hangs and moves under gravity in the 3D pane. The solver runs on the GPU. A CPU reference of the same solver lets tests check the GPU result.

**Blocked by:** 11 Mesh a piece, 12 3D viewport with avatar

**Status:** ready-for-agent

- [x] Simulate (play/pause, with a shortcut). A piece pinned at two points hangs under gravity.
- [x] The solver runs in WGSL compute shaders: VBD first choice, XPBD as fallback. Anisotropic membrane and bending.
- [x] A CPU reference of the same algorithm. A test compares the GPU result and the CPU result after N steps, within a tolerance.
- [x] The simulation stops when the cloth is at rest (kinetic energy below a threshold) and pauses when the tab is hidden.
- [x] The solver stays within the WebGPU default limits.
- [x] The status bar shows the simulation frame time.

## Notes

- Algorithm: VBD (no XPBD fallback was needed). Implicit Euler, 6 steps × 6 iterations per 1/60 s frame, Gauss–Seidel over a smallest-last colouring (7 colours), anisotropic StVK membrane in the warp/weft frame and quadratic (Bergou) bending, both calibrated (bending matches the plate energy within 15 %). Details and the rules for tickets 14–19: README, "Simulation".
- The start point of a step is `x + h v + s h² g` with `s` per vertex (`ClothSetup::gravity_start`): 0 for a pinned (hanging) piece, 1 for a free one. The paper's adaptive share pumped energy into a hanging cloth (it never came to rest); a fixed 1 makes it jitter and stretch; 0 makes a free piece fall too slowly in its own plane. Ticket 15 must revisit it for cloth resting on the body.
- GPU vs CPU: the browser test runs 30 frames of a 426-vertex piece on the GPU and in wasm; on SwiftShader they agree to the bit (tolerance 0.1 mm for GPUs that fuse multiply-adds).
- SwiftShader (CPU) GPU time per frame: ≈ 70–90 ms at 426 vertices (dispatch overhead: ≈ 265 dispatches a frame), ≈ 180–220 ms at 5.7k, ≈ 720–810 ms at 22.5k. Real GPUs are expected to be far faster; not measured on an iPad.
- A pattern change rebuilds the cloth at its first position (running or paused as it was); keeping the 3D state is ticket 19.
- After the merge with ticket 14: the cloth is the pieces placed on the avatar. Each starts at `placed_positions` (where the 3D view showed it) and is pinned at its two highest outline corners until the body holds it (15); Simulate needs a placed piece; a piece without a placement is not simulated; the placed preview of a simulated piece hides while the cloth shows. The flat start in front of the avatar (`place::initial_positions`) is only used by the native solver tests now.
