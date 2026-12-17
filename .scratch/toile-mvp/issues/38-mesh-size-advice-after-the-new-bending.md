# 38: Mesh size advice after the new bending

**What to build:** The inspector tells the user the mesh edge a fabric needs, from what the solver does since ticket 32, and every mesh edge from 5 to 20 mm drapes the library fabrics as it should. Since ticket 32 a 20 mm edge drapes each preset within 10 points of its 5 mm value, but the warning still asks for a quarter of the shorter bending length (tickets 18 and 25), so it shows for silk and jersey at the default edge. Also, at 10 mm the stiff fabrics fold over the edge of the drape disc in every bending model that ticket 32 tried: denim gives a Cusick drape of 25–60 % against 90 % at 5 mm, and with the fold cap at 0.99 such a drape does not come to rest (RMS speed about 6 m/s).

**Blocked by:** 32 Bending that holds at the garment mesh size (done)

**Status:** ready-for-agent

- [ ] Find why a stiff fabric at 10 mm folds over the disc edge and does not come to rest, from measurements (the hinge near the disc edge, the fold cap, the contact with the disc, the time step). Fix it so that the drape of every preset at 10 mm is within 10 points of its 5 mm value, as at 20 mm, and comes to rest.
- [ ] A lab test of the drape at 5, 10 and 20 mm for each preset (the median of several starts; the slow cases can stay ignored tests with their numbers in the README).
- [ ] The mesh edge warning in the inspector follows the new numbers: it shows only for a fabric and an edge that the lab tests say do not drape as they should. The FabricPanel unit tests and the README say the new rule.
- [ ] CPU and GPU stay equal operation by operation; the frame time of the sample bodice does not grow by more than 10 %.
- [ ] Optional, say if left out: the cylinder at a warp / weft bending ratio of 10 within 10 % (ticket 32 found that no stiffness per edge can do it on the mesher's mesh, whose edges spread ±10° from the lattice directions; a mesh that follows the grainline more closely may).
