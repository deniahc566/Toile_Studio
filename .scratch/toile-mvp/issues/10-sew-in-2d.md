# 10: Sew in 2D

**What to build:** The user selects two edges to make a seam. Each seam has a color pair and a tag, and shows a warning when the two sides have different lengths.

**Blocked by:** 05 Edit points and curves

**Status:** ready-for-agent

- [ ] Sew tool: select edge A, then edge B (a full segment, or the span between two points). This makes a seam with a color pair and a tag.
- [ ] The inspector lists the seams. A selected seam highlights its two sides.
- [ ] The canvas shows the sewing direction. The user can flip it.
- [ ] A badge shows the length difference when it is more than the tolerance.
- [ ] Seams follow pattern edits. When a point that a seam uses is deleted, the seam stays valid or is removed with a message.
- [ ] Saved with the project and can be undone.
