# 32: Bending that holds at the garment mesh size

**What to build:** A garment at the default 20 mm mesh edge drapes like the same fabric at a fine mesh. Today a hinge stores sin²(θ / 2), so a fold over few edges is too cheap: at 20 mm the light fabrics drape far too much (Cusick drape of wool, jersey and silk far below their 5 mm values, ticket 18). Also, the solver's bending clamps when the warp / weft bending ratio is above 5.8 or below 1 / 5.8 (`bend_stiffness`), and a measured fabric (ticket 26) can have such a ratio.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] The Cusick drape coefficient of each library preset at 20 mm edges is within 10 points of its value at 5 mm (the lab test of ticket 25).
- [ ] The cantilever of every preset stays at 41.5° ± 3° at the edge lengths the lab tests use, and the cylinder test (plate energy at any grain angle within 10 %) still passes.
- [ ] Any warp / weft bending ratio from 1 / 20 to 20 works: a cylinder test at a ratio of 10 passes, with no clamp.
- [ ] CPU and GPU stay equal operation by operation; the frame time of the sample bodice does not grow by more than 10 %.
- [ ] The README says which bending model the solver uses now and why.
