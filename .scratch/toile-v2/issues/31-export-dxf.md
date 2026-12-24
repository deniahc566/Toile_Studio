# 31: Export the pattern as DXF

**Why:** A fashion student needs to make complex details, not only choose them from a list (2026-12-24). The user asked for this group in this order: folds, pattern changes, layers, DXF.

**What to build:** A pattern goes to Clo3D or to the software of a school or a factory as a DXF file (AAMA, and ASTM D6673 if it is little more). From MVP ticket 48; its import part is not asked for and stays parked.

**Blocked by:** none

**Status:** ready-for-agent

- [ ] Export › Pattern (DXF), in the design editor and in Advanced: one size, or every size of the chart; each piece a block with its name, size, cut count, cut line, sew line, inner lines, notches, grain, fold line and darts, in mm, on the standard's layers. The layer table is in the README with its source, and what could not be checked is marked.
- [ ] Curves as points with an error under 0.05 mm (say how many points a piece has); corners marked as the standard asks.
- [ ] The file is read back by a reader that is not ours (for example `ezdxf`, in a check outside the app) with no error, and the lengths and areas agree within 0.1 mm and 0.1 %.
- [ ] **Not claimed without a try:** that Clo3D or Gerber opens it. Somebody who has one of them can try the file; the ticket says how.
- [ ] Texts in the file are safe for old software (ASCII piece names beside the Vietnamese ones, if the standard has no Unicode).
- [ ] UI text in both languages (new terms in `design-system/project/01-writing.md`); touch, Pencil, mouse and keyboard; every drag has a number field; each change is one undo step; axe passes.
- [ ] README section and the Result: what was chosen, what was measured, how it looks (pictures from the front, the side and near), what is assumed, what is not met.
