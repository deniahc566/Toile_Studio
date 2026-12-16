# 25: Fabric lab tests in the simulation

**What to build:** The solver passes, in simulation, the standard tests that a textile lab uses. A fabric given in physical units then bends, stretches and drapes as those units predict, and a wrong unit or a wrong factor in the solver shows as a red test.

**Blocked by:** 13 Hanging cloth: first GPU solver

**Status:** ready-for-agent

- [ ] Cantilever bending (the principle of ASTM D1388): a strip 25 mm wide lies on a table (its vertices on the table are pinned, two rows or more so the clamp also holds the angle) and hangs over the edge by an overhang l. For l = 2c, with the bending length c = (B / w)^(1/3) and w = areal density × g, the line from the edge to the tip falls 41.5° below the horizontal at rest. Warp and weft strips, within ±3°.
- [ ] Strip stretch (the FAST principle): a strip 50 mm wide hangs from a clamp with a load on its lower clamp. At rest the strain between the clamps is load / stiffness within 5 %, warp and weft, at 5, 20 and 100 gf/cm. A 45° bias strip at 5 gf/cm gives the shear rigidity by the FAST relation G = 123 / EB5 (N/m, EB5 in %), within 15 %.
- [ ] Drape (the principle of the Cusick drape tester, BS 5058 / ISO 9073-9): a circle 30 cm across rests on a disc 18 cm across (the vertices over the disc are pinned flat). At rest the drape coefficient DC = (projected area − disc area) / (sample area − disc area) is reported with its number of nodes. DC rises with the bending length. Where a preset's source (ticket 18) gives a measured DC, the simulated DC is within 10 percentage points of it.
- [ ] The tests run on the CPU reference in `cargo test` and print the measured and the expected values. One of them also runs on the GPU in the browser test and agrees with the CPU.
- [ ] The tests use a mesh fine enough that halving the edge length changes the result by less than the tolerance (report the two values).

**Notes:**
- Air drag in `SimParams` is a damping for the motion, not physics. Its comment says a terminal speed of about 5 m/s "like a cotton sheet face-on"; a 140 g/m² sheet face-on falls at about 1.4 m/s (0.5 · ρ_air · C_d · v² = weight, C_d ≈ 1.2). Fix the comment, or make the drag act on the velocity normal to the cloth. It changes only the motion, not the shape at rest; the tests check the shape at rest.
