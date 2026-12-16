# 05: Edit points and curves

**What to build:** The user edits a piece: drags points, changes a straight segment into a Bézier curve, drags its handles, and types exact coordinates and lengths with units.

**Blocked by:** 03 Draw a piece with straight lines

**Status:** ready-for-agent

- [x] Select tool: select and drag points. Shift adds to the selection. Drag on empty canvas makes a marquee selection.
- [x] Change a segment to a cubic Bézier and back. Drag the handles.
- [x] Add a point on a segment. Delete a point; the piece stays closed and valid (minimum 3 points).
- [x] Inspector: point X and Y, and segment length, in NumberField with mm/cm/in. A typed length moves the end point along the segment.
- [x] The canvas shows segment lengths for the selection.
- [x] All edits can be undone. Engine tests check curve length accuracy.

## Notes

- Commands: `movePoints`, `setPointPosition`, `convertSegment`, `moveHandle`, `insertPoint`, `deletePoints`, `setSegmentLength`, and `beginGesture` / `commitGesture` / `cancelGesture`. A point is named by its `PointId` only (unique in the project); a segment by its start point. The snapshot gives each piece `points` and `segments` (kind, absolute handles, arc length).
- A drag is live (one command per pointer move) and one undo step: the engine keeps the project of `beginGesture` and `commitGesture` records one step; Esc sends `cancelGesture` and puts the project back. Undo and redo commit an open gesture first.
- A typed segment length scales the segment about its start point: the end point moves along the chord, and a curve keeps its shape, so the new arc length is exact.
- Delete joins the two neighbors with one segment (a line if both were lines, else a cubic with the outer handles). A piece keeps 3 or more points: "A piece needs 3 or more points. Delete fewer points, or delete the piece."
- Add point: double click (or double tap) on a segment, or Add point in the segment inspector (at the middle of the curve parameter).
- Curve length: adaptive Gauss-Legendre to 1e-9 mm; tests compare with closed forms (parabola), a quarter circle and a 100 000-piece polyline.
- Edits do not re-orient the outline (it can become counterclockwise): later tickets (seam allowance) use the sign of the signed area for "outside".
- Length labels are HTML over the canvas (no pointer input); Rust gives their positions after each frame.
- Arrow keys move the selected points 1 mm (Shift: 10 mm), one undo step per key. Handles do not snap to the grid; the grabbed point does.
- Not done: a finger drag on a point still pans (ticket 06 routes fingers and the pen); handles of a point between two curves move separately (no smooth/symmetric handle types).
