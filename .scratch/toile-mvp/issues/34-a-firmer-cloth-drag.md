# 34: A firmer cloth drag

**What to build:** When the user takes the cloth in 3D, it follows the pointer closely and settles calmly after the release. Today one vertex is pulled by a soft 50 N/m spring: it lags a few millimetres at 0.2 m/s, and a stiffer spring on one vertex stretched its triangles so far that the cloth oscillated after the release (ticket 17).

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] The grab holds a small patch of the cloth (for example the picked triangle's vertices, or the vertices within a radius, weighted), so a stiffer pull does not overstretch one vertex.
- [ ] At 0.2 m/s the grabbed point stays within 5 mm of the pointer's target while the cloth can follow; when pins hold the cloth back, no triangle stretches more than 25 %.
- [ ] After the release the cloth comes to rest within the same time as today, without oscillation.
- [ ] CPU and GPU stay equal operation by operation (the browser comparison with a drag); mouse, touch and pen work as in ticket 17.
