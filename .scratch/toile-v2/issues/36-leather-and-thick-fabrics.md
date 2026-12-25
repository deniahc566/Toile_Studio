# 36: Leather and thick fabrics

**Why:** The user wants Toile to come near Clo3D here too (2026-12-24: "still to be done"), for a fashion student and for pictures that sell.

**What to build:** Leather, faux leather, wool coating, padded cloth: they fold round, stand off the body and show their edge.

**Blocked by:** 32

**Status:** built; two look boxes not met in full (see Result)

- [x] Presets for leather, faux leather, wool coating and quilted cloth: weight, bend, stretch and thickness with their sources (published measurements; what is assumed is marked), checked in the fabric lab.
- [ ] The look: leather grain with a soft highlight, a visible cut edge, a quilt that puffs; the layers keep a distance that fits the thickness.
- [ ] A simple jacket in each of them reads as that material to a person who is not told.
- [ ] CPU and GPU give the same cloth (0 m). Garments that do not use this drape bit for bit as before.
- [ ] UI text in both languages (new terms in `design-system/project/01-writing.md`); touch, Pencil, mouse and keyboard; each change is one undo step; axe passes.
- [x] README section and the Result: what was chosen, what was measured, how it looks (pictures from the front, the side and near), what is assumed, what is not met.

## Result (2026-12-25)

**Chosen.** Three new presets under "Leather and quilted cloth" (leather, faux leather, quilted) and a new look for wool coating, whose physics did not change. The looks are procedural, in their own fragment stages (`crates/render/src/material.wgsl`). Quilted cloth has a pattern (diamonds, squares, channels) and a cell size (file version 24). Final pictures give thick fabrics a thicker cut edge (at most 4 mm) and lift a quilt between its seams (at most 6 mm); the puff stays down at edges, folds, buttons, zippers and under a piece that lies on it (a pocket), and a quilt's seam lines lie on the puff. The solver did not change. The table of values is in the README.

**Measured** (release, lab).
- Drape coefficient at 5 mm: leather 92.5 %, faux leather 91.0 %, quilted 96.6 %. At 20, 30 and 40 mm they are within 10 points (leather 87.6, 85.2, 83.1 %). Cantilever and stretch tests pass for the three.
- Sample bodice: sews and rests in all of them; nearest vertex to the body 1.0 mm (leather), 1.2 (faux), 2.2 (coating), 5.0 (quilted).
- First load: 3 197 106 bytes after gzip with tickets 26 and 36; limit 3 212 000.
- Cantilever of the leather, GPU and CPU: 43.49 and 43.64 degrees on both.
- A poplin shirt's live and Final pictures are byte for byte those of the build before the review's fixes.

**Looked at.** Shirt and A-line skirt in each, live view (WebGL2) front, side and near, and Final front, side and back (`../pictures/36/`), and a quilted shirt with a chest pocket in Final. To the author all four read as their material; quilted and leather best, wool coating the weakest near (an even speckle).

**Assumed.** Only search excerpts of the sources could be read. Stretch, shear, friction and the bending lengths of the three presets are assumed. The leather drapes 92.5 %, above the 47 to 70 % published for soft sheep garment leather: chosen for jacket-like folds. A softer leather went outside the 10-point band on coarse meshes.

**Not met, or not checked.**
- Nobody who was not told has named the materials. No jacket (ticket 35): a shirt with collar and sleeves stands for it.
- The live view shows no cut edge, and its puff is light only: the outline is smooth.
- CPU against GPU was measured by the leather's cantilever only, not on a garment (0 m). No solver code changed, so other garments drape as before.
- "Other fabrics look and run as before" follows from the code (their shader functions and pipelines are unchanged); no before and after pictures, no frame time, no real GPU, no iPad or Safari.
- Keyboard and touch are in the browser check of the two new controls; Pencil was not tried. The Vietnamese names need the user's review.
- On this machine the screenshots of the WebGPU canvas are empty (the same with the build before this ticket), so the new browser check runs in WebGL2.

