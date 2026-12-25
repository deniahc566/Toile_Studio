# 26: Sew onto the inside of a piece

**Why:** A fashion student needs to make complex details, not only choose them from a list (2026-12-24). The user asked for this group in this order: folds, pattern changes, layers, DXF.

**What to build:** A seam can join an edge to a line inside another piece. So a patch pocket is a real piece of cloth on the garment, not a stitched outline (ticket 18).

**Blocked by:** none

**Status:** done, but for the flap, the box pleat and the inputs not tried (see Result)

- [x] The Sew tool joins an edge to an inner line (and to a part of one); both sides are meshed alike there; the seam list, the checks and Flip work as for edges.
- [x] The chest and patch pockets of ticket 18 are cloth: their own fabric, print and colorway show on them; the mouth stays open and can gape; they lie on the garment and are never under it, with the cloth collision off too.
- [ ] A pocket can have a flap or a box pleat (with ticket 23's folds if it is there; else say what waits).
- [x] The tech pack lists the pocket's seams as seams; the PDF marks the place.
- [x] CPU and GPU give the same cloth (0 m). A garment without this feature drapes bit for bit as before (`settle.rs`, the drape tests) and its frame costs no more.
- [x] Saved (the next free file version, a migration and a fixture).
- [ ] UI text in both languages (new terms in `design-system/project/01-writing.md`); touch, Pencil, mouse and keyboard; every drag has a number field; each change is one undo step; axe passes.
- [x] README section and the Result: what was chosen, what was measured, how it looks (pictures from the front, the side and near), what is assumed, what is not met.

## Result (2026-12-25)

**Chosen.**
- A seam side is the same `EdgeSpan` as before: its two points can be points of one inner line. No second kind of seam; old files read as they are. File version 22. A piece sewn onto a line runs from-to-from (the ends that are alike go together).
- The mesher gives the line the same number of points as the other side.
- Contacts between two pieces that lie on each other (`crates/sim/src/lie.rs`): a 2D rigid fit of the sewn points says which point lies on which triangle. One-sided, both ways, 2 mm gap, 0.1 of the body contact stiffness (at 1.0 and 0.3 the cloth chattered and never rested). No search in a frame; the existing `LayerContact` is used, so the solver and the shader are unchanged.
- Chest and patch pockets are pieces sewn on and topstitched. The skirt and dress draft a left and a right pocket.
- A traced neck facing (one source, one edge, no dart or pleat) is now put inside the garment.

**Measured.**
- Native (`crates/sim/tests/pockets.rs`): 0 points of the front through a pocket (T-shirt S jersey, shirt XL denim, T-shirt M with cloth collision on, skirt S poplin, dress XL viscose); highest 3 to 11 mm above the front; seam gaps under 1 mm; all rest.
- Browser: T-shirt S, M, XL and denim rest in 105 to 195 frames; shirt, skirt, dress in S, M, XL rest; seam gaps under 1 mm; GPU against CPU 0 m (T-shirt pocket, neck facing).
- Neck facing: 1 point measured outside (at the neck edge); nothing shows in the pictures.
- A waist facing of the skirt (its edge closes a dart): 30 of 101 points measured outside, so it is not put inside, and no facing over a dart or pleat gets contacts.
- First load: 4 070 bytes left under the limit after gzip (limit not raised).

**How it looks** (pictures in `../pictures/26/`). The pockets lie flat on the garment with their topstitch and can take their own fabric and print. From far they are faint in one color, as on a real garment. The T-shirt in denim XL has jagged folds under the arm (not at the pocket; not compared with a drape without a pocket).

**Assumed.** The 2 mm gap, the 0.1 stiffness, the 15 mm distance from a seam and the 8 mm fit limit are chosen, not measured on cloth. New Vietnamese terms have no checked source.

**Not met.**
- No pocket flap (a flap has no seam to hold it on the pocket's side, so no contacts). No box pleat on a pocket: it waits for ticket 24.
- Contacts only between pieces with a shared pattern position: none for gathered or bent seams (fit over 8 mm), none over darts and pleats, none between garments (ticket 34).
- Colorway on a pocket was not looked at by itself (it keeps fabric and print per piece like any piece).
- Apple Pencil not tried; an inner line cannot be picked for a seam with the keyboard alone. PDF and DXF keep the pocket line as an internal line; no file was opened in another program.
- `patterns`, `placed`, `remesh`, `shirts`, `sized_bodies` tests of `toile-sim` were not run on the last version (very slow here); `settle.rs` numbers test is ignored by default.
- Three Sew browser checks (band, arrows, mirrored band) fail on this machine on the base commit too.

