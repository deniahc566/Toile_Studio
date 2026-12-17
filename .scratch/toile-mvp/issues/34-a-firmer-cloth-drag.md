# 34: A firmer cloth drag

**What to build:** When the user takes the cloth in 3D, it follows the pointer closely and settles calmly after the release. Today one vertex is pulled by a soft 50 N/m spring: it lags a few millimetres at 0.2 m/s, and a stiffer spring on one vertex stretched its triangles so far that the cloth oscillated after the release (ticket 17).

**Blocked by:** None (can start immediately)

**Status:** done, except part of one box: with corner pins, for pulls in the cloth's plane on a 10 mm mesh, and for a lift on a 5 mm mesh (the bending of a sharp fold runs away), a triangle can still stretch more than 25 % (see Results)

- [x] The grab holds a small patch of the cloth (for example the picked triangle's vertices, or the vertices within a radius, weighted), so a stiffer pull does not overstretch one vertex.
- [ ] At 0.2 m/s the grabbed point stays within 5 mm of the pointer's target while the cloth can follow; when pins hold the cloth back, no triangle stretches more than 25 %. (Partly: within 5 mm, 0.2–0.7 mm, in every case measured where the cloth can follow (2.8–12.3 mm before). With a pinned edge at 20 mm no triangle stretches more than 20.7 % (cotton poplin, jersey, wool, denim), and on the sample bodice held by its seams and the body 19.9 %. Not met: with two corner pins a pull sideways stretches the triangles at the pins 29.2 % at 20 mm (about 28 % before) and 46.8 % at 10 mm (61.4 % before); pulls in the cloth's plane on a 10 mm mesh are chaotic with every grip (16–49 %; 48.9 % with this patch, 37.2 % before); silk satin 27.6 %.)
- [x] After the release the cloth comes to rest within the same time as today, without oscillation.
- [x] CPU and GPU stay equal operation by operation (the browser comparison with a drag); mouse, touch and pen work as in ticket 17.

**Results (ticket 34):**
- Grip (`toile_sim::drag::Grip`): the unpinned vertices of the grabbed piece within 25 mm of the grabbed point in the pattern (at least the hit triangle), weights `(1 − (d / r)²)²` with a sum of 1, at most 64; the patch moves as a translation. A spring per held vertex with its share of 1000 N/m; the patch pulls with at most 0.05 m × the piece's shear stiffness (cotton poplin 2 N, jersey 0.5 N, denim 6 N): beyond a common reach each spring keeps its force. README: Firmer drag (ticket 34).
- Measured against it: one vertex 50 N/m (ticket 17), 200 and 1000 N/m; the hit triangle and 15 / 25 / 40 mm patches without a limit (38–115 % stretch, swings); limits of 1–6 N; one vertex, the triangle, 15 and 40 mm with the limit; 300 and 3000 N/m.
- Behind the pointer at 0.2 m/s where the cloth follows: 0.2–0.7 mm (ticket 17: 2.8–12.3 mm). A push that folds the cloth: 1.5 mm at 20 mm (20.0), 16.4 mm at 10 mm (42.5).
- Largest stretch, top edge pinned, 20 mm: cotton poplin 3.3–20.7 % (7.2–25.0 %), jersey 2.5–20.7 % (8.0–49.9 %), denim 4.3–17.2 % (5.4–14.5 %).
- After the release (four pulls): at rest after 998 frames in all (ticket 17's drag 1127), each within 60 frames of ticket 17's; back past where it hung 1–35 mm (7–79 mm).
- GPU vs CPU with the drag of a patch (7 vertices, 30 frames, SwiftShader): maximum difference 0 m. The patch is in the drag uniform (binding 16, 32 → 2064 B): no new binding, default limits.
- Found: on a 5 mm mesh, lifting the bottom forward and up with the patch (or one vertex with the 2 N limit) folds the cloth so sharply that the bending of that fold runs away (235 % stretch, the cloth leaves the pointer); not without bending stiffness, not with 0.5 N, not with ticket 17's drag. For the ticket on bending near a fold (README: Firmer drag, Not met).
- Changed in ticket 33's browser check (`browser-test-fit.mjs`): its drag of the narrow bodice made the cloth tight (about 9 %) only because ticket 17's spring had no limit; with the 2 N limit the seams and the body hold the bodice and the cloth there stretches about 1 %. The check now asks that the strain there rises, that the drag gives, and that the map equals the CPU reference during the drag. A drag cannot make a garment tight any more (it would take about 8 N).
- Not done: a patch that turns with the cloth; a patch by 3D distance; a user setting for the stiffness or the limit.
