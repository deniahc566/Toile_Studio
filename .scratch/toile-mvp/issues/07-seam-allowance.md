# 07: Seam allowance

**What to build:** The user sets a seam allowance width for a piece, and can change it for each segment. The allowance outline shows on the canvas and changes immediately when the pattern changes.

**Blocked by:** 05 Edit points and curves

**Status:** ready-for-agent

- [ ] Allowance width for each piece, with an override for each segment. Zero means no allowance.
- [ ] The allowance outline shows on the canvas. Corners join correctly. The offset of a curve is accurate.
- [ ] The outline changes live while the user edits the pattern.
- [ ] Engine tests: offset of a rectangle and of a curve, against known values.
- [ ] Saved with the project and can be undone.
