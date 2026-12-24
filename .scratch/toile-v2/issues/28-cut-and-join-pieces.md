# 28: Cut and join pieces

**Why:** A fashion student needs to make complex details, not only choose them from a list (2026-12-24). The user asked for this group in this order: folds, pattern changes, layers, DXF.

**What to build:** The first pattern change that a student learns: cut a piece along a line, and join two pieces into one.

**Blocked by:** none. From MVP tickets 50 and 56 (read them).

**Status:** ready-for-agent

- [ ] **Cut** along an inner line that crosses the piece, or along a line drawn for it: two pieces, with a new seam between them, seam allowance on both sides, and notches that match. The seams, notches, grain, fabric, print and 3D place of the old piece go to the right part.
- [ ] **Join** two pieces along a seam into one (the seam goes); refused with a clear reason where it cannot lie flat.
- [ ] **Duplicate, rotate, mirror** a piece with its marks (MVP ticket 50 without the linked copy).
- [ ] Cut then join gives the first piece back (points within 0.01 mm). A live design asks before it leaves its template, as other pattern edits do.
- [ ] The garment drapes as before the cut, with the new seam closed (a yoke cut into the T-shirt's back).
- [ ] UI text in both languages (new terms in `design-system/project/01-writing.md`); touch, Pencil, mouse and keyboard; every drag has a number field; each change is one undo step; axe passes.
- [ ] README section and the Result: what was chosen, what was measured, how it looks (pictures from the front, the side and near), what is assumed, what is not met.
