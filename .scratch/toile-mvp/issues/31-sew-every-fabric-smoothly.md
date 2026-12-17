# 31: Sew every fabric smoothly

**What to build:** The sample bodice sews and comes to rest calmly in every library fabric. Today the seam ramp of ticket 16 was tuned with the test fabric `COTTON`. With the default cotton poplin (stiffer in stretch, softer in bending) a vertex of the sample reaches 8.3 m/s while the seams close, and the eased seam closes only to 1.07 mm. The sew tests are pinned to `COTTON` for that reason.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] The sew tests run with every library preset (silk satin, cotton poplin, cotton jersey, wool suiting, denim), not only `COTTON`.
- [ ] With each preset the seams close (largest gap under 1 mm), the fastest vertex stays at or below what `COTTON` gives today (about 3 m/s), nothing ends inside the body, and the garment comes to rest.
- [ ] The ramp's rule is in terms of the fabric (for example its stretch stiffness and mass) where that helps; the constants and the reason are in the README.
- [ ] GPU and CPU stay equal operation by operation (the browser comparison with seams, in the default fabric).
- [ ] The edit-while-simulating tests of ticket 19 still pass.
