# 37: Stretch garments and underwear

**Why:** The user wants Toile to come near Clo3D here too (2026-12-24: "still to be done"), for a fashion student and for pictures that sell.

**What to build:** Close-fitting garments: a bra, briefs, a swimsuit, leggings. They live from stretch, elastic and small shaped pieces.

**Blocked by:** 26; elastic from MVP ticket 54 and nonlinear stretch from MVP ticket 27 are part of it

**Status:** partly done (leggings; no briefs, no bra)

- [x] **Elastic** on an edge or a line with a ratio; **stretch that gets stiffer** as the cloth is pulled, so a knit holds the body and does not balloon.
- [x] Negative ease in the drafts (a garment smaller than the body); the fit map shows how tight it is.
- [ ] Templates: briefs and a soft bra first; an underwire bra only if the cups read well.
- [x] Shown as a shop shows them: on the plain mannequin, or on the adult model in a neutral standing pose; never anything else.
- [x] CPU and GPU give the same cloth (0 m). Garments that do not use this drape bit for bit as before.
- [x] Saved (the next free file version, a migration and a fixture).
- [ ] UI text in both languages (new terms in `design-system/project/01-writing.md`); touch, Pencil, mouse and keyboard; each change is one undo step; axe passes.
- [ ] README section and the Result: what was chosen, what was measured, how it looks (pictures from the front, the side and near), what is assumed, what is not met.

## Result (2026-12-26, third round)

**Built**
- Stretch limit on a fabric: past it the stress rises (`HARDENING` 4 in `crates/sim/src/energy.rs`, the same in `solver.wgsl`). Presets: cotton–spandex jersey 50 %, swim knit 60 %. File version 27 (ticket 27 is 26), with migration and fixture.
- Elastic on an edge or an inner line, 60 to 100 %: a shorter rest length in the cloth (it adds its stiffness to the cloth's), undo, sizes, PDF, DXF. A template's elastic is in the tech pack. An elastic set by hand detaches the design, and a detached design has no tech pack.
- Leggings template with a flat and a glyph, negative ease 0 to 20 % (default 10), elastic waist. Drawn again in the second round: the front and back side seams have the same length, the inseams are within 3 mm, the lines are smooth curves.
- The fit map judges a fabric with a stretch limit by the share of that limit: fits under 50 %, tight 50 to 80 %, too tight above 80 %. Other fabrics as before.
- For a knit with a stretch limit only: seams 10 times stiffer, stiffer still where they cross an elastic, and the cloth rests 2.5 mm farther from the body.
- With ticket 27 merged: an edge keeps its elastic and its interfaced strip through mirror, copy, cut, join and a new size (tests in `interfacing/tests.rs`). A join lost the strip of an edge that it made one again; that is fixed.
- The seams of a stretch knit are covered in the drawing, as the seams of a lined garment are (ticket 27).
- With leggings in swim knit, the Fabric panel says that they can slide down and a seam can stay open, and names the jersey.

**Girths: how much narrower the pattern is than the mannequin** (first round → now, %)

| Level | S | M | L | XL |
|---|---|---|---|---|
| Waist | 9 → 9 | 9 → 9 | 9 → 9 | 9 → 9 |
| Hip | 11 → 10 | 11 → 11 | 11 → 10 | 11 → 10 |
| Under the crotch | −2 → 13 | −3 → 12 | −4 → 11 | −5 → 11 |
| Mid thigh | −2 → 12 | −3 → 13 | −5 → 12 | −8 → 11 |
| Knee | 18 → 9 | 18 → 11 | 15 → 10 | 12 → 8 |
| Calf | 28 → 11 | 28 → 13 | 26 → 12 | 23 → 10 |
| Ankle | 17 → 9 | 17 → 10 | 13 → 9 | 11 → 8 |

The lumps came from the pattern: more cloth than leg at the thigh (negative numbers above), too little at the calf, a knee 4 cm too low, and side seams of straight lines with corners. The hip's outline in the pictures is the mannequin's own: the cloth is 6 to 10 mm outside the body at every height from 74 to 102 cm.

**Measured**
- Jersey, sizes S to XL and one made-to-measure body (native CPU solver): all at rest, seams under 0.8 mm open, no vertex and no triangle or edge middle inside the body.
- App, size M: seams 0.74 mm open; GPU against CPU, 40 frames: 0 m; axe passes on the design editor.
- Fit map, size M: 82 % of the cloth fits, 17 % is tight, under 1 % too tight (share of the limit: half of the cloth under 30 %, 95 % under 65 %). So the strain is mostly 5 to 25 %, not everywhere: it is higher at the waist elastic and in patches on the inner side of the knee and the calf.
- Seams: the even strain did not close them. The stiffer seam springs did (3 → 10 times).
- Cloth tests (`cargo test --release -p toile-sim`), engine, render, web, mesher, avatar, app and ui tests pass; clippy and fmt are clean; the app check has no errors. Browser: the two checks of this ticket and the check of ticket 27 pass. In the second round the two mockup export checks passed, and 5 of 6 fit map checks. The sixth (the narrow bodice) fails on this machine: the WebGPU 3D canvas comes out blank in screenshots, so no pixel changes while the cloth runs. It fails the same way with this ticket's fit map shader changes taken out. It was not run on the branch without the ticket. CI must run it.
- First load 3 268 632 bytes after gzip, with tickets 24 and 27; limit now 3 284 000.

**Assumed**
- All stretch values, the fit map's bands and the elastic's stiffness (500 N/m). No published curve was read: the two sites that the search gave (www.mdpi.com, pmc.ncbi.nlm.nih.gov) were refused by the network settings.
- Mid-thigh, knee, calf and ankle widths, from the mannequin's legs as a function of the thigh (Toile has no such measurements). The mannequin's mid thigh is about 62 % of its thigh measurement, much less than on most people: a pattern that is even on the mannequin is narrow at the thigh for a real person. A change of the mannequin is ticket 38.

**Not met**
- Briefs, soft bra, underwire bra, swimsuit: not made.
- Swim knit on the leggings: seams 1.6 mm open in L and XL, and in S the waist slides 4 cm down. The cause is not clear (the two faults are not the same), so the app says it at the choice of fabric. The template is for the jersey.
- A fine line still shows along each seam, like a stitch line. With the seam covers it is mostly darker than the cloth; a short part near the waist stays lighter.
- The finer cloth of a final picture is off for a stretch knit: with the swim knit it did not come to rest and bunched up the legs. A 10 mm mesh of the leggings from flat did not come to rest either (native solver, first round).
- An elastic edit detaches a template design. The 2D editor has no mark for an elastic.
- Touch and Pencil not tried. Not tried on a real iPad or in Safari.

**Pictures** (`.scratch/toile-v2/pictures/37/`, the plain mannequin, a dark blue jersey): `leggings-front.jpg`, `leggings-side.jpg`, `leggings-back.jpg`, `leggings-near.jpg`, `leggings-fit-map.jpg`.
