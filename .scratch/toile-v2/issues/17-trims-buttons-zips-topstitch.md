# 17: Trims: buttons, zips and topstitch

**What to build:** The trims that a garment needs to look finished and that the tech pack (ticket 13) lists. Split from ticket 07 on 2026-12-22; it replaces MVP ticket 53 (read it for its research).
- A trim is part of a piece or a seam, and a template or a detail can declare it, in the template format: buttons along an edge (count or spacing, offset, size), a zip along a seam (length, visible or invisible).
- Buttons and zips show in 3D on the cloth and follow it, on WebGPU and WebGL2.
- Topstitch is a look on a seam or an edge (offset, one or two rows), not geometry that the solver sees.
- The design keeps its trims; a list gives each trim with its size and count, for the tech pack.

The trims do not change the simulation: a closed zip is a sewn seam, a buttoned front is sewn where it overlaps.

**Blocked by:** 05

**Status:** ready-for-agent

- [ ] The trim model in the engine and the template format, with a file version, a migration and fixture tests; a change of a trim is one undo step.
- [ ] Buttons and zips show in 3D, sit on the cloth and follow it while it moves (browser check on WebGPU and WebGL2); the frame time with 12 buttons is measured.
- [ ] Topstitch shows on a seam in 3D (offset, one or two rows).
- [ ] A selected part shows its trims in the toolbar: size, count or spacing, color; touch, keyboard, axe.
- [ ] `Engine` gives the list of trims of a design (kind, size, count, color) for the tech pack; a test counts them.
- [ ] glTF export has the trims.
- [ ] UI text in both catalogs (MVP 39 rules).
