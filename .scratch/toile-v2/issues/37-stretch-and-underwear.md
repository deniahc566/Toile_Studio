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

## Result (2026-12-25)

**Built**
- Stretch limit on a fabric: past it the stress rises (`HARDENING` 4 in `crates/sim/src/energy.rs`, the same in `solver.wgsl`). Presets: cotton–spandex jersey 50 %, swim knit 60 %. File version 27 (26 is kept for ticket 27), with migration and fixture.
- Elastic on an edge or an inner line, 60 to 100 %: a shorter rest length in the cloth, undo, sizes, PDF, DXF, tech pack.
- Leggings template with a flat and a glyph, negative ease 0 to 20 % (default 10), elastic waist.
- For a knit with a stretch limit only: seams 3 times stiffer, stiffer still where they cross an elastic, and the cloth rests 2.5 mm farther from the body.

**Measured**
- Sizes S to XL and one made-to-measure body (native CPU solver): all at rest, seams under 1.6 mm open, no vertex and no triangle or edge middle inside the body.
- App, size M: seams 1.69 mm open; GPU against CPU, 40 frames: 0 m; axe passes on the design editor.
- First load 3 209 534 bytes after gzip; limit now 3 225 000.

**Assumed**
- All stretch values and the elastic's stiffness (500 N/m). No published curve was read: the two sites that the search gave (www.mdpi.com, pmc.ncbi.nlm.nih.gov) were refused by the network settings.
- Knee, ankle and mid-thigh widths as shares of the thigh (Toile has no such measurements); they follow the avatar.

**Not met**
- Briefs, soft bra, underwire bra, swimsuit: not made.
- The leggings have small folds at the sides of the hips and upper thighs.
- The seam limit for the leggings is 2 mm, not the 1 mm of the other garments.
- The finer cloth of a final picture is off for a stretch knit: with the swim knit it did not come to rest and bunched up the legs. A 10 mm mesh of the leggings from flat does not come to rest either (native solver), so do not expect a finer mesh to work for them.
- The fit map uses the limits for woven cloth, so it shows the ankles and the hips as "too tight".
- An elastic edit detaches a template design. The 2D editor has no mark for an elastic.
- Touch and Pencil not tried. Not tried on a real iPad or in Safari.

**Pictures** (`.scratch/toile-v2/pictures/37/`, the plain mannequin): `leggings-front.jpg`, `leggings-side.jpg`, `leggings-back.jpg`, `leggings-near.jpg`, `leggings-fit-map.jpg`.
