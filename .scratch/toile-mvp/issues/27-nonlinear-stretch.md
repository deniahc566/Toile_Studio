# 27: Nonlinear stretch and buckling

**What to build:** Stretch follows the measured load–strain curve of the fabric (soft at first while the yarn crimp opens, then stiff), and bending gets softer after a fold. A garment that is tight on the body then shows the real strain and fit, and folds look like the real fabric.

**Blocked by:** 18 Fabric library, 25 Fabric lab tests in the simulation, 32 Bending that holds at the garment mesh size (both change bending), 33 Fit map, 42 A fold that does not crush (it changes the same laws; done), 46 Self-collision (it changes the solver too: do 27 after it)

**Status:** parked (v2 pivot, 2026-12-20: `docs/product-v2.md`; an Advanced-layer or later feature).

- [ ] A fabric keeps a stretch curve per direction (warp, weft, bias) as measured points (for example FAST at 5, 20 and 100 gf/cm, or a KES tensile curve). The solver uses a smooth fit that stays stable for the solver.
- [ ] Bending buckling: after a fold, the bending stiffness falls to `buckling_ratio` of its value (the field is already in `Fabric`).
- [ ] The strip stretch test of ticket 25 passes at each measured load with a curve.
- [ ] The strain map (fit map) shows the strain that the curve predicts.
- [ ] Ticket 26 can measure two or three points of the curve with two or three weights.

## Notes from ticket 42 (2026-12-17)

- Read README "Solver stability (ticket 42)" and the ticket 27 notes under "Mesh size advice": the peak stretch in the 5 mm lift is shear in the fold (shear stiffening belongs here), and the area term of ticket 42 costs 10–30 % of the GPU frame on SwiftShader (its branch): a nonlinear law may let it go.
- The CPU solver and `solver.wgsl` must stay equal operation by operation; the cloth worker of ticket 41 runs the CPU solver.
