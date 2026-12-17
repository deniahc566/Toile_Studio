# 30: Keep the cloth's shape on a fabric or grainline change

**What to build:** The user changes a piece's fabric (another preset, a measured fabric, an edited value) or its grainline while the cloth simulates or rests. The cloth goes on from its current shape with the new fabric, as a pattern edit does since ticket 19. It does not jump back to its first position. Only Reset, a placement change, or a piece put on or taken off the avatar starts again from the first position.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] A fabric change keeps every vertex's position and velocity and the seams' state; the new stiffness, weight and friction apply from the next step. A cloth at rest simulates again.
- [ ] A grainline change does the same (the mesh is the same; only the warp and weft directions change).
- [ ] A fabric color change still only redraws.
- [ ] Browser check: the sample bodice at rest in cotton poplin, then Denim: no vertex moves at the change, the cloth settles to a new shape, then Silk satin the same. GPU and CPU stay equal.
- [ ] Unit tests for the new sync result, and a native test of the state carried over a fabric change.
