# 18: Fabric library

**What to build:** The user selects a fabric from a library of presets, puts it on a piece and changes its parameters. The drape in 3D changes in a way the user can see.

**Blocked by:** 13 Hanging cloth: first GPU solver, 25 Fabric lab tests in the simulation

**Status:** done (one box partly met: most preset values are assumed, see the box and the results)

- [x] Presets (for example cotton jersey, poplin, denim, silk) in physical units.
- [ ] Every preset comes from a published measurement of a real fabric (KES-F or FAST, or a standard test such as the cantilever bending length of ASTM D1388), not from hand tuning. Each preset records its source (paper, table, fabric) and the unit conversion to the solver's units.
  - Partly. Each preset records its source, what is assumed and why, and the conversion (`crates/engine/src/presets.rs`, the README table). No value was tuned to make a test pass. But the journal and PDF hosts were blocked from the agent's environment, so only numbers quoted in search excerpts could be used: the denim bending lengths are a published measurement (Akter et al. 2021, Heliyon 7 e08532, ASTM D1388-14); the bending of silk, wool and jersey is a typical value or inside a published range; the poplin values, all E100 strains, shear, thickness and friction, and the denim and silk weights are assumed. Replace them when the tables can be read.
- [x] Every preset passes the lab tests of ticket 25.
- [x] One lab test of ticket 25 (the cantilever of one preset) also runs on the GPU in the browser test and agrees with the CPU (moved here from ticket 25).
- [x] Put a fabric on a piece from the inspector or the pieces list. (The inspector's Fabric section, also for several selected pieces; the pieces list's Fabric submenu, ticket 37.)
- [x] Edit the fabric parameters in the inspector. Change the fabric color with a color swatch; the 3D color changes.
- [x] The warp and weft directions come from the grainline if there is one, else vertical.
- [x] A heavy fabric and a light fabric drape differently on the same piece.
- [x] Saved with the project and can be undone. (File version 8, after version 7 of ticket 07.)

**Notes:**
- Unit conversions (g = 9.80665 m/s²): KES bending B, 1 gf·cm²/cm = 9.807e-5 N·m. KES shear G, 1 gf/(cm·degree) = 56.19 N/m per radian. FAST bending B is in µN·m (1e-6 N·m), FAST shear G is in N/m, weight W in g/m². FAST E100 is the extension (%) at 100 gf/cm = 98.07 N/m, The solver's `stretch_*` is a stiffness on the Green strain, not on the engineering strain (ticket 25). Convert a measured strain ε at a load T (N/m) with k = 2T / (λ(λ² − 1)), λ = 1 + ε, not with the secant T / ε: for E100 = 3 % and 5 % this gives 3.008 % and 5.010 % in the strip test. The secant is 8–12 % off at 100 gf/cm.
- The first solver default `Fabric::COTTON` (ticket 13) is not from a measurement. Compared with published shirting data it bends about 1.5–2 times too stiffly (0.11 and 0.19 gf·cm²/cm; woven cotton measures about 0.02–0.12), and it stretches several times too easily (1000–1500 N/m, about 10 % at 100 gf/cm; a woven cotton without elastane stretches a few percent). The presets replace it.
- From ticket 25 (drape): at the app's default 20 mm mesh edge, light fabrics drape too much (cotton DC 21 % at 10 mm against 69–76 % at 5 and 2.5 mm), because a bend over one or two hinges is too cheap. A preset may need a smaller default edge length, or the inspector should say so; report the DC at the default edge.
- From ticket 25 (solver): `is_calm` fires early on fine meshes; `gravity_start = 1` on a pinned piece rests in the wrong shape. Do not depend on either for the preset tests.

**Results (ticket 18):**
- Presets: silk satin, cotton poplin (the default fabric), cotton jersey, wool suiting, denim. Values, sources and solver values: README, "Fabric library".
- Lab tests (`crates/sim/tests/lab.rs`): cantilever at `c / 8` 41.8°–44.5° for every preset and grain (41.5° ± 3°); stretch at E100 within 0.5 % of the measured point; bias `123 / EB5` in the middle half of the strip within 15 % of `G`. Between the clamps the bias strip reads up to 35 % above `G` when `k / G` is large (jersey, silk, wool): the clamps keep the strip's width.
- Drape coefficient at the default 20 mm edge: denim 86 %, poplin 51 %, wool 22 %, jersey 20 %, silk 9 %. At 5 mm: 90, 58, 49, 14, 50 %; at 2.5 mm: 92, 52, 51, 20, 55 %. The light fabrics drape too much at 20 mm (as ticket 25 found); the inspector says so when the mesh edge is more than a quarter of the bending length. Silk needs about 30 s of simulated time to settle.
- The cantilever runs of ticket 25 stopped early (`is_calm` at the end of a swing, then a slow creep); the lab now waits for the peak speeds and a still angle.
- GPU in the browser: cotton poplin cantilever, 300 frames from two starts, GPU 43.96° = CPU 43.96°.
- Update (ticket 64, 2026-12-17): the cotton jersey's bending is now KES 0.065 / 0.0325 gf·cm²/cm (was 0.02 / 0.01), fitted to a measured single jersey's drape coefficient of 41.0 % (Assefa & Govindan 2020): c 16.3 / 12.9 mm, mesh edge limit 29 mm (was 20), DC 41.0 / 41.4 / 40.6 % at 5 / 10 / 20 mm (was 23.8 / 27.1 / 30.6, lowered), 42.4 % at 2.5 mm (one start), cantilever 43.7° / 43.6° at `c / 8`, 42.8° / 42.4° at `c / 16`. The five presets' cantilever now reads 42.9°–44.2°. The numbers above are ticket 18's, with the old bending. See README, "The knits' bending".
