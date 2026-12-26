# 39: The shirt's upper back

**Why:** The shirt creases at the upper back, mostly on one side, and the side differs from size to size. It looks wrong from behind, it made the camp collar fail at size M (ticket 25), it leaves the left and right collar unlike (ticket 38), and a jacket sleeve will meet the same fault (ticket 35).

**What to build:** A shirt that lies smooth over the shoulder blades, alike left and right, as a pressed shirt does on a dress form.

**Known (ticket 35):** it is in the native drape of the plain shirt. It goes away without sleeves; a loose fit is much worse. It looks like a buckle whose side is chance: likely the back cloth is pressed together between the armholes while the sleeves are sewn, and stays so.

**Blocked by:** none

**Status:** ready-for-agent

- [x] The cause is shown by a measurement, not assumed.
- [x] Plain shirt, women and men, S to XL: no sharp fold across the upper back; left and right alike within a stated limit. A test that fails before the change.
- [x] The collars of ticket 21 pass their tests at all sizes, with no limit raised.
- [x] CPU and GPU give the same cloth (0 m). Garments without sleeves drape bit for bit as before; the others look as good as before or better (pictures).
- [ ] The time to rest does not grow by more than a tenth.
- [x] README and the Result.

## Result (2026-12-26)

**Cause (measured on native CPU drapes).** A stiff woven on a 2 cm mesh cannot take the round of the upper back, so it stays in sharp folds, in whichever shape chance gives. The guess of the ticket (the back pressed together while the sleeves are sewn) is only part of it: with the sleeves' seams cut, and on the sleeveless shirt, sharp folds stay. The fault is there by frame 50 and does not change after (not a rest taken too early). Without friction, without gravity at first, with 4 times the iterations or substeps, or with softer seams it stays. A finer (12 mm) or coarser (30 mm) mesh and other sleeve placements did not remove it either. With a tenth of the stretch stiffness and 8 times the bending it is gone at every size. Smoothing only while sewing (soft first, the fabric's own numbers after) brought about half of the gain back and took up to twice as long to rest, so it was not used.

**Remedy** (README, "The shirt's upper back"). In a garment with sleeves, a woven drapes with at most 300 N/m of stretch and at least 5.0e-5 / 3.2e-5 N·m of bending. It is a change of the cloth in the drape, not of how the shirt is put on. Both numbers are chosen, not measured. No solver code changed.

**Measured** on the upper back between the armholes (length of edges folded over 30 degrees; left and right as RMS of the depth at mirrored places), eight sizes:
- before: 75 to 300 cm, 4 to 10 mm;
- after: 0 to 39 cm, 0.8 to 4.8 mm. The test limits are 45 cm and 6 mm.

**Time to rest**, frames by the calm rule, before and after: women S 200/187, M 225/257, L 244/230, XL 201/164; men S 200/252, M 317/234, L 252/230, XL 207/188. The sum is 6 % less, but **women's M is 14 % and men's S 26 % longer**, over the tenth of the ticket (box not ticked). The number moves both ways with small changes of the two constants.

**Pictures** (`../pictures/39/`, a script's flat-shaded renderer, not the app's; back, side, front; regular and loose, before and after): `shirt-S.jpg`, `shirt-M.jpg`, `shirt-XL.jpg`. The app's renderer (without WebGPU, women's M: front, back, side, after): `app-M.jpg`, where the back is smooth.

**How it looks.** The sharp folds are gone. What is left and can read as a fault: long soft diagonal folds from the shoulder blades to the hip (clearer than before in regular S and M), a soft ridge round the front below the collar, the back hem standing a little farther out, and on loose shirts the left and right still differ (RMS 9 to 13 mm; not bounded by a test).

**Unchanged, checked bit for bit:** the sleeveless shirt, the sleeveless shift dress, the A-line skirt, and the T-shirt and shift dress (knits), women's M. So the T-shirt's own folds at the back are not remedied.

**Not met or not checked:** the time to rest at two sizes (above); the app's renderer was looked at for women's M regular only; on the GPU the shirt matched the CPU (0 m, 40 frames, in the browser check of ticket 07, which then failed on a browser storage write error; its screenshots of the GPU view came out blank); the camp collar of ticket 25 and the collar asymmetry of ticket 38 were not tried again.
