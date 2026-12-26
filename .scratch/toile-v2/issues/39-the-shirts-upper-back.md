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

## Fit judging with the eased cloth (2026-12-26)

The fit map reads strain from the positions only (not from the fabric's or the setup's stiffness); Toile shows no pressure or tension value and has no fit warning. Measured on native CPU drapes, before (the fabric's own stiffness) and after. "Chest": the body pieces within 3 cm of the chest's height, mean strain and the share over 3 % ("tight"). "Arm": the sleeve round the upper arm. Poplin, women, unless said:

| shirt on body | chest before / after | arm before / after | widest open seam before / after |
|---|---|---|---|
| M on M | 0.1 % / 0.2 % | 0.2 % / 0.3 % | 0.6 / 0.5 mm |
| M on XL | 0.3 % / 0.4 % | 0.3 % / 0.6 % | 0.8 / 0.5 mm |
| S on L, regular | 0.4 % / 0.4 % | 0.3 % / 0.6 % | 1.3 / 0.5 mm |
| S on L, fitted | 1.9 % (14 % tight) / 1.7 % (14 %) | 1.4 % / 1.5 % | 2.8 / 0.5 mm |
| S on XL, regular | **2.5 % (37 % tight) / 1.9 % (9 %)** | 0.4 % / 0.7 % | 2.2 / 0.5 mm |
| S on XL, regular, denim | 2.3 % (25 %) / 2.2 % (25 %) | 0.4 % / 1.0 % | 1.6 / 0.5 mm |
| S on XL, fitted | 5.3 % (93 %) / 5.7 % (98 %) | 5.7 % / 6.1 % | 3.7 / 0.7 mm |
| M on XL, men | 0.3 % / 0.6 % | 3.4 % / 2.9 % | 11.4 / 0.5 mm |
| S on XL, men, regular | 1.2 % / 1.6 % | 7.7 % / 7.9 % | 3.5 / 0.6 mm |
| S on XL, men, fitted | 5.1 % (100 %) / 5.3 % (99 %) | 15.0 % / 16.3 % | 21.1 / 1.1 mm |

The front closure gapes 0.4 to 0.8 mm before and after in every case (buttons are a sewn seam, so the map and the view cannot show a button that would pull open).

- A too-small shirt does not read as fitting. The one weaker reading is a regular women's S on an XL at the chest (bold): the mean sits at the 3 % "tight" limit, so the share over it falls from 37 % to 9 %. The same shirt still shows 19 % of its cloth tight and 6 % too tight (before 25 % and 1 %).
- What is lost: the open sleeve seams that a shirt far too small showed. They came from the seam springs losing against the stiff cloth, not from the fit.
- **Tried and not used:** a hardening of the eased cloth past 2 to 5 % strain (the knit's hardening, the same on CPU and GPU). At 3 to 4 % it gave the chest reading back (32 to 38 % tight) and reopened the seams in part, but the women's L collar test failed (the free edge 0.9 mm over the cloth, limit 1 mm) at 3, 4 and 5 %, and the upper-back limits failed at 3 % and 5 %. A higher cap (700 N/m) did not give the chest reading back (9 %).
- **Test:** `a_shirt_two_sizes_too_small_reads_as_too_small`.
- **Final picture** (the app, WebGPU SwiftShader, finer cloth, 16 samples, women's M): `../pictures/39/final-M.jpg`, front and back; the back stays smooth. The finer cloth is built by the same setup.
- **Ticket 07's shirt-card browser check**, run again alone: passed (GPU against CPU 0 m over 40 frames). The storage error of the first run did not come back.
