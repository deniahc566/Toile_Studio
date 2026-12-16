# 19: Edit the pattern while simulating

**What to build:** While the garment is on the avatar, the user edits the pattern in 2D. Only that piece is meshed again, its 3D state moves to the new mesh, and the simulation continues without a jump.

**Blocked by:** 16 Sew in 3D

**Status:** done

- [x] A 2D edit during the simulation re-meshes only that piece, in the worker.
- [x] The 3D state is moved to the new mesh. The simulation continues without an explosion.
- [x] Other pieces and their seams are not affected.
- [x] The UI does not freeze during the re-mesh.

## Notes

- Only the edited piece is meshed again: the mesh cache already keys each piece by its own mesh input, and a seam now keeps its edge count while the fresh count stays within a quarter of it (`mesh_inputs_keeping`, `KEEP_RATIO`). Without that, an edit that lengthens a seam by a few millimetres changed the count and so the mesh of the piece on the other side.
- `clothSync` says `remesh` when only piece generations changed (same pieces, placements and seams). The view then reads the cloth state once (`readClothState`: positions, velocities, seam springs, one async readback; the solver holds while it reads), and builds the new cloth from it. A placement or seam change still builds from the first positions, as before.
- `toile_sim::carry_state`: a piece with the same mesh keeps its state vertex by vertex. A re-meshed piece puts each new vertex into the old piece's 2D triangles (a grid of cells): its 3D position takes the barycentric weights on the old 3D positions, its velocity the same weights clamped to the triangle. A vertex outside the old outline extends the nearest triangle (the weights are not clamped) for its position, then leaves the body; its velocity is the nearest point's. A piece whose points all moved by one step (Move) is found in pattern space by that step.
- Not the "nearest point" for positions outside: tried, and on the sample bodice with the hem 10 mm lower it folded the new strip onto the old edge (stretch down to 0.49, the fastest vertex 1.76 m/s, 42 mm moves). With the extension: 0.24 m/s, 15 mm.
- A seam spring keeps its stiffness if its vertices did not change and its gap did not grow; a seam that the edit opened starts soft again (SEAM_START) and closes at the sew speed.
- A fabric or grainline change (ticket 18) still builds the cloth from its first position; only a change of meshes alone is a re-mesh.
- With the default fabric (cotton poplin, ticket 18) the hem edit makes the back's hem corner fold anew where the closing seam pulls it (up to 51 mm natively; the test fabric 13 mm). The native tests use the test fabric as `sew.rs` does, plus that case in the default fabric; the browser check runs the app's default.
- Tests: `crates/sim/tests/remesh.rs`, `crates/mesher/tests/seams.rs`, `app/src/tests/simulation.test.ts`, `app/scripts/browser-test-remesh.mjs`. Numbers in the README (Edit while simulating).
