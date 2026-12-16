# 05: Edit points and curves

**What to build:** The user edits a piece: drags points, changes a straight segment into a Bézier curve, drags its handles, and types exact coordinates and lengths with units.

**Blocked by:** 03 Draw a piece with straight lines

**Status:** ready-for-agent

- [ ] Select tool: select and drag points. Shift adds to the selection. Drag on empty canvas makes a marquee selection.
- [ ] Change a segment to a cubic Bézier and back. Drag the handles.
- [ ] Add a point on a segment. Delete a point; the piece stays closed and valid (minimum 3 points).
- [ ] Inspector: point X and Y, and segment length, in NumberField with mm/cm/in. A typed length moves the end point along the segment.
- [ ] The canvas shows segment lengths for the selection.
- [ ] All edits can be undone. Engine tests check curve length accuracy.
