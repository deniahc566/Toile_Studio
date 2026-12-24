# 30: Trace a new piece from others

**Why:** A fashion student needs to make complex details, not only choose them from a list (2026-12-24). The user asked for this group in this order: folds, pattern changes, layers, DXF.

**What to build:** Draw a piece from parts of pieces that exist: a facing from the neckline and the shoulder, a pocket bag, a yoke, a lining.

**Blocked by:** 28

**Status:** ready-for-agent

- [ ] **Trace:** choose edges and inner lines of one or more pieces, close the outline with lines where it is open: a new piece, with the grain of the first one.
- [ ] **Offset** an edge or a line by a distance (a facing 5 cm wide in two steps); **round a corner** with a radius.
- [ ] The new piece can be sewn to the one it came from at once ("Sew to its source"), and it says where it came from; it does not follow later changes of the source (say so in the app).
- [ ] Tried on three tasks: a neck facing for the T-shirt, a yoke for the skirt, a pocket bag.
- [ ] UI text in both languages (new terms in `design-system/project/01-writing.md`); touch, Pencil, mouse and keyboard; every drag has a number field; each change is one undo step; axe passes.
- [ ] README section and the Result: what was chosen, what was measured, how it looks (pictures from the front, the side and near), what is assumed, what is not met.
