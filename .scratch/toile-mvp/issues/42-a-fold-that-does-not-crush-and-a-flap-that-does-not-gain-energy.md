# 42: A fold that does not crush, and a stiff flap that does not gain energy

**What to build:** The cloth stays calm in the two cases where the solver still misbehaves (found by tickets 34 and 38). A stiff flap that swings about a line of hinges (denim at 10 mm, dropped flat) gains energy at the interactive budget of 6 steps of 6 iterations and can blow up. A closing fold can crush a triangle instead of folding further, because the hinge measures q from |s|², which falls when a wing shrinks, and the StVK membrane pushes back less below a stretch of 0.58 (ticket 34's lift on a 5 mm mesh runs away to 235 % stretch; silk at 10 mm, dropped flat, rests in a crushed fold). Ticket 38 made the drape lab lower the cloth over 2 s; the app's garments are held by their seams and the body, but a free flap (a skirt, a sleeve end, a dragged corner) is not.

**Blocked by:** None (can start immediately). Do it before 27 (nonlinear stretch and buckling), which changes the same laws.

**Status:** ready-for-agent

- [ ] The strip release of ticket 38 (a 60 × 60 mm denim strip clamped on one side, released flat) gains no more energy than gravity gives, at 5, 7, 10, 14 and 20 mm edges, at 6 × 6.
- [ ] The Cusick drape at 10 mm dropped flat at full gravity (not lowered) is within 10 points of the lowered 5 mm value for every preset and comes to rest; the lowered lab tests of ticket 38 still pass.
- [ ] Ticket 34's lift on a 5 mm mesh does not run away (no triangle below 0.5 of its area, no stretch above 25 %), and silk at 10 mm dropped flat has no crushed triangle.
- [ ] The cantilever stays at 41.5° ± 3°, the 20 mm drape stays within 10 points of 5 mm, and the sew, body, remesh and drag tests pass.
- [ ] CPU and GPU stay equal operation by operation; the frame time of the sample bodice grows by at most 10 %.
- [ ] The README says what was measured, what was chosen and why, and updates the notes for ticket 27.
