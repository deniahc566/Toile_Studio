# 15: Advanced: open a design in the pattern editor

**What to build:** The MVP's editor is the Advanced layer:
- Advanced › Edit pattern opens a design's pieces in the pattern editor (draw, points, seams, fold, notches, darts and pleats of 47, layers of 46, placement, fabrics, mesh).
- Before the first edit the app says that the design will leave its template, and the user confirms. The design then keeps its pieces, not its recipe.
- Undo goes back to the template design.
- A detached design shows in the strip like the others.

**Blocked by:** 03

**Status:** ready-for-agent

- [ ] Advanced › Edit pattern opens the editor with the design's pieces; the first change asks to detach; Cancel changes nothing.
- [ ] After detaching, the design is plain pieces in the file and the template options are gone from the toolbar; undo restores the template design.
- [ ] The MVP's browser checks still pass inside Advanced.
- [ ] An MVP project opens as one detached design.
