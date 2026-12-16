# 18: Fabric library

**What to build:** The user selects a fabric from a library of presets, puts it on a piece and changes its parameters. The drape in 3D changes in a way the user can see.

**Blocked by:** 13 Hanging cloth: first GPU solver, 25 Fabric lab tests in the simulation

**Status:** ready-for-agent

- [ ] Presets (for example cotton jersey, poplin, denim, silk) in physical units.
- [ ] Every preset comes from a published measurement of a real fabric (KES-F or FAST, or a standard test such as the cantilever bending length of ASTM D1388), not from hand tuning. Each preset records its source (paper, table, fabric) and the unit conversion to the solver's units.
- [ ] Every preset passes the lab tests of ticket 25.
- [ ] One lab test of ticket 25 (the cantilever of one preset) also runs on the GPU in the browser test and agrees with the CPU (moved here from ticket 25).
- [ ] Put a fabric on a piece from the inspector or the pieces list.
- [ ] Edit the fabric parameters in the inspector. Change the fabric color with a color swatch; the 3D color changes.
- [ ] The warp and weft directions come from the grainline if there is one, else vertical.
- [ ] A heavy fabric and a light fabric drape differently on the same piece.
- [ ] Saved with the project and can be undone.

**Notes:**
- Unit conversions (g = 9.80665 m/s²): KES bending B, 1 gf·cm²/cm = 9.807e-5 N·m. KES shear G, 1 gf/(cm·degree) = 56.19 N/m per radian. FAST bending B is in µN·m (1e-6 N·m), FAST shear G is in N/m, weight W in g/m². FAST E100 is the extension (%) at 100 gf/cm = 98.07 N/m, The solver's `stretch_*` is a stiffness on the Green strain, not on the engineering strain (ticket 25). Convert a measured strain ε at a load T (N/m) with k = 2T / (λ(λ² − 1)), λ = 1 + ε, not with the secant T / ε: for E100 = 3 % and 5 % this gives 3.008 % and 5.010 % in the strip test. The secant is 8–12 % off at 100 gf/cm.
- The first solver default `Fabric::COTTON` (ticket 13) is not from a measurement. Compared with published shirting data it bends about 1.5–2 times too stiffly (0.11 and 0.19 gf·cm²/cm; woven cotton measures about 0.02–0.12), and it stretches several times too easily (1000–1500 N/m, about 10 % at 100 gf/cm; a woven cotton without elastane stretches a few percent). The presets replace it.
- From ticket 25 (drape): at the app's default 20 mm mesh edge, light fabrics drape too much (cotton DC 21 % at 10 mm against 69–76 % at 5 and 2.5 mm), because a bend over one or two hinges is too cheap. A preset may need a smaller default edge length, or the inspector should say so; report the DC at the default edge.
- From ticket 25 (solver): `is_calm` fires early on fine meshes; `gravity_start = 1` on a pinned piece rests in the wrong shape. Do not depend on either for the preset tests.
