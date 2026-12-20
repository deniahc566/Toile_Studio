# 49: Grading (sizes)

**What to build:** A pattern is made in one base size and graded to the other sizes. Toile has one size per piece. Add sizes to a project and grade rules on points, show the graded nest in 2D, and switch the 3D garment to a size. The user asked for it (2026-12-17, the gap list against Clo3D).

**Blocked by:** None. Works better after 44 (mannequin measurements: a size can set the mannequin) and 48 (DXF can export the graded sizes); keep them in mind.

**Status:** parked (v2 pivot, 2026-12-20: `docs/product-v2.md`; an Advanced-layer or later feature).

- [ ] Sizes: the project has a list of sizes (names such as S, M, L, XL; a base size). Saved in the project (file version change with migration and fixture tests). Add, rename, delete, reorder; one undo step each.
- [ ] Grade rules: a point can have a grade step (dx, dy per size step, mm) from the base, entered in the inspector (NumberFields; "every drag has a number"), copied to other points, and the same step for several selected points. Points without a rule do not move. Curves follow their points (their handles keep their offsets or grade with them: say which).
- [ ] 2D: the nest of all sizes shows (each size's outline thin, the base size full), with a size switch; the active size is the one that the 3D view and the simulation use. Seam lengths stay checked per size (the seam difference of ticket 10 for each size).
- [ ] 3D: switching the size builds the garment of that size (and, if ticket 44 is merged, may set the mannequin's measurements from a size table if the project has one).
- [ ] Export: glTF of the active size; the DXF of ticket 48 if it is merged exports all sizes (AAMA grading as the standard has it) or say it is left for later.
- [ ] UI text in both languages ("nhảy mẫu" is in the glossary), tests (engine grading, file migration, UI) and browser checks; README section.
