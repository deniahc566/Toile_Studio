# 26: Sew onto the inside of a piece

**Why:** A fashion student needs to make complex details, not only choose them from a list (2026-12-24). The user asked for this group in this order: folds, pattern changes, layers, DXF.

**What to build:** A seam can join an edge to a line inside another piece. So a patch pocket is a real piece of cloth on the garment, not a stitched outline (ticket 18).

**Blocked by:** none

**Status:** ready-for-agent

- [ ] The Sew tool joins an edge to an inner line (and to a part of one); both sides are meshed alike there; the seam list, the checks and Flip work as for edges.
- [ ] The chest and patch pockets of ticket 18 are cloth: their own fabric, print and colorway show on them; the mouth stays open and can gape; they lie on the garment and are never under it, with the cloth collision off too.
- [ ] A pocket can have a flap or a box pleat (with ticket 23's folds if it is there; else say what waits).
- [ ] The tech pack lists the pocket's seams as seams; the PDF marks the place.
- [ ] CPU and GPU give the same cloth (0 m). A garment without this feature drapes bit for bit as before (`settle.rs`, the drape tests) and its frame costs no more.
- [ ] Saved (the next free file version, a migration and a fixture).
- [ ] UI text in both languages (new terms in `design-system/project/01-writing.md`); touch, Pencil, mouse and keyboard; every drag has a number field; each change is one undo step; axe passes.
- [ ] README section and the Result: what was chosen, what was measured, how it looks (pictures from the front, the side and near), what is assumed, what is not met.
