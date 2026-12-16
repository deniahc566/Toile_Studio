# 26: Measure your own fabric

**What to build:** A user without a fabric tester measures a fabric with a kitchen scale, a ruler and a weight, types the numbers in the app, and gets a fabric in physical units in the library. This suits a small workshop or brand that has no lab instrument.

**Blocked by:** 18 Fabric library, 25 Fabric lab tests in the simulation

**Status:** done

- [x] Weight: the user cuts a 10 × 10 cm square and weighs it. The app gives the areal density (grams × 100 = g/m²).
- [x] Bending: the user slides a strip 2.5 cm wide over a table edge until its tip touches a 41.5° line, for the warp and the weft. The app gives a printable 41.5° guide. Bending length c = overhang / 2, bending rigidity B = w · c³ (w = areal density × g). ("Print the guide" in the dialog prints a true-scale sheet with a 15 cm scale; the dialog and the sheet say to print at 100 %.)
- [x] Stretch: the user hangs a strip 5 cm wide with two marks 10 cm apart, hangs a known weight (500 g on 5 cm is 100 gf/cm), and measures the new distance, for the warp, the weft and the 45° bias (25 g on 5 cm is 5 gf/cm, for the shear). The app gives the stretch stiffness and the shear rigidity (G = 123 / EB5). (The engine uses `G = T / (4 ε)`, which is 122.6 / EB5 at 5 gf/cm and also works for another weight; see Results.)
- [x] Thickness and friction get typical values for the fabric type; the user can change them.
- [x] A short guide in the app shows each step (English, ASD-STE100 style), with a picture for each test.
- [x] The fabric goes to "My fabrics" with the raw measurements and the date, is saved with the project and can be exported. ("My fabrics" is a group of the project's fabric select; the fabric is a project fabric, in the `.toile` file and its export. There is no library across projects.)
- [x] Test: a worked example (known measurements) gives the expected physical values, and the resulting fabric passes the lab tests of ticket 25.

**Results (ticket 26):**
- Engine: `crates/engine/src/measure.rs` (`FabricMeasurements`, `values()`, `properties()`, the messages, `FABRIC_TYPES`), command `addMeasuredFabric` (one undo step), `Fabric.measurements`. The conversions are the presets' (`Bending::Length`, `stretch_stiffness`, and the new `Shear::Bias` in `presets.rs`). File version 9 (8 → 9 is `no_change`; an older file opens with no measured fabric; fixture `VERSION_9`).
- UI: "Measure a fabric" in the Fabric section opens `MeasureFabricDialog.svelte` (a picture and short steps per test, the values from the engine as the user types, the engine's message at a field that is not valid). `BendingGuide.svelte` is the printed guide. The Fabric section shows the measurements and the date, and a note when the values changed after the measurement.
- Bias formula: a tension `T` at 45° gives a shear stress `T / 2` in the thread axes; with threads that do not stretch, the shear angle is `γ = 2ε`. The solver's shear energy is `½ G γ²` with the engineering `γ`, so `G = T / (4 ε)`; the lab test of ticket 25 computes its expected `G` the same way. At 5 gf/cm (4.903 N/m) this is 122.6 / EB5 (EB5 in %).
- Worked example (a medium linen): square 1.85 g; overhang 50 / 44 mm; 500 g: warp 102.5 mm, weft 104 mm; 25 g: bias 102 mm. Expected by hand: W 185 g/m², c 25 / 22 mm, B 28.347 / 19.318 µN·m, k 3779.7 / 2311.2 N/m, G 61.29 N/m (FAST 123 / 2 = 61.5). The engine gives these values (test `the_worked_example_gives_the_values_of_a_hand_calculation`, and the dialog's unit test).
- Lab tests of the measured fabric (`crates/sim/tests/lab.rs`, `a_measured_fabric_has_the_values_of_the_hand_calculation_and_passes_the_lab_tests`, CPU reference): cantilever at `c / 8` 44.0° (warp), 43.4° (weft) (41.5° ± 3°); stretch at 100 gf/cm 2.51 % and 4.01 % (2.5 and 4 % typed); bias `123 / EB5` in the middle half of the strip 60.3 N/m (−2 % from G; between the clamps EB5 is 1.75 %, which gives +14 %); drape DC 68 % at 20 mm. The simulated bending length is 0.01 % short because the solver's gravity is 9.81, not 9.80665.
- Browser (`browser-test-measure.mjs`): the worked example in the dialog, an error, axe; the printed guide (10 cm = 377.95 CSS px at 96 dpi, the line at 41.50°); the fabric on a placed piece under "My fabrics"; a reload keeps the measurements.
- Not done: the warp / weft bending ratio is not limited to 5.8 (the solver's bending clamps beyond it, ticket 25); the print is checked in Chromium only (not AirPrint on an iPad); the date is the app's date, the user does not type it.
- Found: the mesh edge warning of the Fabric section (ticket 18) failed axe's color contrast (the warning color on the panel, about 4:1). It now has ink text and a warning icon.
