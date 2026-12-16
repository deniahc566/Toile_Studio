# 13: Hanging cloth: first GPU solver

**What to build:** The user presses Simulate and a piece, pinned at two points, hangs and moves under gravity in the 3D pane. The solver runs on the GPU. A CPU reference of the same solver lets tests check the GPU result.

**Blocked by:** 11 Mesh a piece, 12 3D viewport with avatar

**Status:** ready-for-agent

- [ ] Simulate (play/pause, with a shortcut). A piece pinned at two points hangs under gravity.
- [ ] The solver runs in WGSL compute shaders: VBD first choice, XPBD as fallback. Anisotropic membrane and bending.
- [ ] A CPU reference of the same algorithm. A test compares the GPU result and the CPU result after N steps, within a tolerance.
- [ ] The simulation stops when the cloth is at rest (kinetic energy below a threshold) and pauses when the tab is hidden.
- [ ] The solver stays within the WebGPU default limits.
- [ ] The status bar shows the simulation frame time.
