# 26: Measure your own fabric

**What to build:** A user without a fabric tester measures a fabric with a kitchen scale, a ruler and a weight, types the numbers in the app, and gets a fabric in physical units in the library. This suits a small workshop or brand that has no lab instrument.

**Blocked by:** 18 Fabric library, 25 Fabric lab tests in the simulation

**Status:** ready-for-agent

- [ ] Weight: the user cuts a 10 × 10 cm square and weighs it. The app gives the areal density (grams × 100 = g/m²).
- [ ] Bending: the user slides a strip 2.5 cm wide over a table edge until its tip touches a 41.5° line, for the warp and the weft. The app gives a printable 41.5° guide. Bending length c = overhang / 2, bending rigidity B = w · c³ (w = areal density × g).
- [ ] Stretch: the user hangs a strip 5 cm wide with two marks 10 cm apart, hangs a known weight (500 g on 5 cm is 100 gf/cm), and measures the new distance, for the warp, the weft and the 45° bias (25 g on 5 cm is 5 gf/cm, for the shear). The app gives the stretch stiffness and the shear rigidity (G = 123 / EB5).
- [ ] Thickness and friction get typical values for the fabric type; the user can change them.
- [ ] A short guide in the app shows each step (English, ASD-STE100 style), with a picture for each test.
- [ ] The fabric goes to "My fabrics" with the raw measurements and the date, is saved with the project and can be exported.
- [ ] Test: a worked example (known measurements) gives the expected physical values, and the resulting fabric passes the lab tests of ticket 25.
