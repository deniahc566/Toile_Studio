# 07: Seam allowance

**What to build:** The user sets a seam allowance width for a piece, and can change it for each segment. The allowance outline shows on the canvas and changes immediately when the pattern changes.

**Blocked by:** 05 Edit points and curves

**Status:** ready-for-agent

- [x] Allowance width for each piece, with an override for each segment. Zero means no allowance.
- [x] The allowance outline shows on the canvas. Corners join correctly. The offset of a curve is accurate.
- [x] The outline changes live while the user edits the pattern.
- [x] Engine tests: offset of a rectangle and of a curve, against known values.
- [x] Saved with the project and can be undone.

## Notes

- `Piece.allowance { width, segments }` (mm, 0 to 100, default 10; segment widths by start point). Commands `setAllowance`, `setSegmentAllowance` (`width: null` resets), one undo step each; file version 7 (`no_change` step, older files get 10 mm). Segment widths follow insert point (both halves), delete point (the first segment's) and unfold.
- Offset (`offset.rs`): the outer boundary of the union of the piece, a band of quads per segment along its true offset (cubics sampled adaptively, within the tolerance of the exact offset; lines exact) and a corner piece at each outer corner (miter, cut square at 4 × the width along the bisector). The union trims inner corners, tight curves and narrow notches, so there are no loops. Width 0 follows the outline. Tested against known values: rectangle (exact), quarter circle (within 0.05 mm), concave, mixed widths, tiny piece with a large allowance, 400 random outlines.
- A folded piece gets its allowance around the full outline; the fold segment has none (`setSegmentAllowance` refuses it). An outline that crosses itself has no cutting line and the inspector says why.
- Canvas: style 18 (`Allowance`, 19 to 21 kept for this feature), `canvas-outline` at 60 %, dashed 4 3 px on the CPU. Cached per piece, so a drag recomputes only the moved piece (about 1 ms for a curved 12-segment piece). `Engine::cutting_outline` (0.01 mm) and `engine.cuttingOutline` are for export (ticket 20).
- Zoom to fit fits the outlines, not the cutting lines.
