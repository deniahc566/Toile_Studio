# 19: Edit the pattern while simulating

**What to build:** While the garment is on the avatar, the user edits the pattern in 2D. Only that piece is meshed again, its 3D state moves to the new mesh, and the simulation continues without a jump.

**Blocked by:** 16 Sew in 3D

**Status:** ready-for-agent

- [ ] A 2D edit during the simulation re-meshes only that piece, in the worker.
- [ ] The 3D state is moved to the new mesh. The simulation continues without an explosion.
- [ ] Other pieces and their seams are not affected.
- [ ] The UI does not freeze during the re-mesh.
