# 28: Zoom to fit includes the cutting line

**What to build:** Zoom to fit (also when a project opens) shows the whole cutting line of every piece, not only the outlines. Today a piece with a wide seam allowance can have its cutting line off screen after Zoom to fit (found in ticket 07).

**Blocked by:** None (can start immediately)

**Status:** done

- [x] Zoom to fit uses the bounds of the cutting lines (ticket 07, `cuttingOutline`) where a piece has one, else the outline.
- [x] Also after a reload and when a project opens.
- [x] Browser check: a piece with a 100 mm allowance, Zoom to fit, the whole cutting line is inside the canvas.
