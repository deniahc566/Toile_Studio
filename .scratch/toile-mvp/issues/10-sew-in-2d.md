# 10: Sew in 2D

**What to build:** The user selects two edges to make a seam. Each seam has a color pair and a tag, and shows a warning when the two sides have different lengths.

**Blocked by:** 05 Edit points and curves

**Status:** ready-for-agent

- [x] Sew tool: select edge A, then edge B (a full segment, or the span between two points). This makes a seam with a color pair and a tag.
- [x] The inspector lists the seams. A selected seam highlights its two sides.
- [x] The canvas shows the sewing direction. The user can flip it.
- [x] A badge shows the length difference when it is more than the tolerance.
- [x] Seams follow pattern edits. When a point that a seam uses is deleted, the seam stays valid or is removed with a message.
- [x] Saved with the project and can be undone.

## Notes

- Model: `Seam { id, number, a: EdgeSpan, b: EdgeSpan, reversed }`, `EdgeSpan { piece, from, to }` in outline order (can wrap; `from == to` refused). Spans name points, so an added point stays inside a span. Tag "S{number}" as in the design system (not A/B/C); the number is stored (stable when another seam goes), the smallest free one; color = `(number - 1) % 8` → `seam-1…8`.
- Direction: A runs from → to; B runs to → from unless `reversed`. `addSeam` picks `reversed` so outlines that turn the same way sew like a zip. Ticket 16 maps the sides by fraction of length (README "Seams").
- Seams whose piece or end point is gone are removed after any changing command, in the same undo step; the app shows "1 seam was removed." Same two edges twice and overlapping sides on one piece are refused.
- File version 2 (`project.seams`, migration 1 → 2 is `no_change`); the coordinator may renumber at merge.
- Seam stroke styles are 32–47 (to stay clear of other tickets' new styles); the shader got `SHIFT` (band inside the edge) and `ARROW` flags.
- The design system also shows `status-danger` on the edge of a seam with a problem; this ticket shows it on the tag and in the list only.
