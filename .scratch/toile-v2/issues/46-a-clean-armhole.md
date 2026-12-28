# 46: A clean armhole

**Why:** The woven shirt has crushed folds beside the back armholes, unlike left and right, and the drape changes with a few percent of the mesh size or 2 degrees of arm angle. The lower arms of ticket 43 wait behind this.

**What to build:** A visibly cleaner back armhole on today's body (arms 40 degrees), from a fix at the cause, so the drape no longer depends on luck.

**Blocked by:** none

**Status:** in review

- [x] The cause is shown by a measurement on three mesh sizes and more than one shirt size.
- [x] Women S and M, men M: visibly cleaner back armhole (pictures).
- [ ] No crushed folds left (soft diagonal folds and some creases at the armhole stay).
- [x] A check that judges several meshes, red before the change.
- [x] No test raised, skipped or rewritten; solvers unchanged (CPU = GPU).
- [x] Looked at in the app's own renderer (women's M, without WebGPU).

## Result

**Cause (native CPU drapes, women S and M at 95, 100 and 105 % of the mesh size).** The cloth is too floppy in bending for its mesh: the surplus beside the armholes buckles narrower than 2 cm triangles can hold, and which buckle forms is chance. Measured as the length of edges folded over 30 degrees within 6 cm of the armhole seams, both sides: 134 to 192 cm (mean 171).

Changed one at a time:

| Change | Armhole folds, mean cm |
|---|---|
| as before | 171 |
| no friction | 170 |
| 4 times the iterations | 172 (the folds are the cloth's rest, not an unconverged solve) |
| shear x 0.3 / stretch x 0.3 / gravity x 0.1 | 154 to 156 |
| both sleeves at one start offset | 171 |
| bending x 3 / x 6 / x 10 | 130 / 100 / 79 |

(Six drapes each. The stretch row also softened the seams. This first measure also counts edges on the seams between body pieces, so its numbers are higher than those of the test and of the table below, which count the edges inside each piece.) Bending is the one lever that moves it, steadily, and it narrows the spread between meshes. The cloth's collision with itself is off in these drapes, so self-contact is not the cause. The body's distance field mirrors exactly (0.000 mm); the meshes of mirrored pieces are not mirror images vertex for vertex, and the two sleeves start at 20 and 15 mm from the arm: with chance buckles these give unlike sides. Sewing frames show the folds forming while the seams close (frames 10 to 30). The patterns' ease was not examined.

**Remedy** (README, "The shirt's upper back"). No solver code; only the numbers of the drape. In a garment with a sleeve sewn in and no pressed fold: sleeves and back at least 4.0e-4 / 2.6e-4 N·m of bending, the fronts 1.5e-4 / 9.6e-5 (before 5.0e-5 / 3.2e-5 everywhere).

**Measured** with the final numbers: see the table below. Pictures (a script's smooth-shaded renderer, not the app's; above before, below after): `../pictures/46/back-S.jpg`, `back-M.jpg`, `back-men-M.jpg`. Seen: the sharp creases beside the back armholes are gone; on women's S a soft pinch at one armhole and on all three long soft diagonal folds stay.

Each cell: mesh size 95 / 100 / 105 %. `*`: that drape did not come to rest.

| shirt | armhole folds, cm: before | after | upper back, cm: before | after | left and right, mm: before | after |
|---|---|---|---|---|---|---|
| women S | 119 / 102 / 149 | 61 / 70 / 67 | 16 / 29 / 42 | 4 / 6 / 9 | 3.2 / 2.9 / 2.1 | 1.9 / 0.9 / 1.3 |
| women M | 166 / 169 / 168 | 79 / 89 / 81 | 37 / 40 / 51 | 4 / 12 / 12 | 7.2 / 3.2 / 2.2 | 1.7 / 1.1 / 1.5 |
| women L | 216 / 214 / 216 | 71 / 89 / 93 | 28 / 23 / 37 | 0 / 0 / 0 | 7.4 / 5.2 / 9.5 | 0.9 / 3.7 / 0.4 |
| women XL | 230 / 257 / 275 | 97 / 101 / 129 | 8 / 20 / 28 | 0 / 2 / 0 | 5.3 / 4.3 / 5.6 | 2.0 / 4.0 / 2.5 |
| men S | 81 / 78 / 73 | 36 / 40 / 41 | 6 / 4 / 2 | 0 / 0 / 0 | 2.1 / 1.2 / 2.6 | 0.5 / 0.4 / 1.2 |
| men M | 96 / 88 / 83 | 37 / 42 / 37 | 2 / 6 / 5 | 6 / 6 / 0 | 1.8 / 2.5 / 0.5 | 0.4 / 0.6 / 1.7 |
| men L | 117 / 134 / 122 | 38 / 49 / 42 | 2 / 4 / 7 | 12 / 14 / 12 | 0.5 / 2.5 / 2.1 | 1.2 / 1.2 / 2.6 |
| men XL | 128 / 148 / 129 | 58 / 62 / 59 | 2 / 0 / 8 | 16 / 16 / 20 | 1.8 / 1.6 / 2.5 | 0.9 / 0.4 / 1.3 |
| women, arms 30 degrees S | 185 / 183 / 220* | 84 / 86 / 117* | 38 / 56 / 51* | 21 / 26 / 31* | 2.4 / 4.0 / 2.7* | 1.1 / 1.2 / 2.3* |
| women, arms 30 degrees M | 234 / 248 / 233 | 119 / 118 / 119 | 36 / 44 / 38 | 24 / 33 / 25 | 3.3 / 2.0 / 4.0 | 0.7 / 0.8 / 2.6 |
| women, arms 35 degrees S | 130 / 117 / 174 | 65 / 70 / 79 | 28 / 33 / 47 | 10 / 8 / 13 | 1.8 / 7.1 / 3.5 | 0.8 / 2.1 / 1.1 |
| women, arms 35 degrees M | 186 / 196 / 217 | 72 / 86 / 84 | 34 / 38 / 45 | 16 / 18 / 23 | 5.1 / 4.4 / 5.7 | 0.7 / 2.2 / 0.9 |
| women, arms 38 degrees S | 114 / 129 / 169 | 60 / 57 / 75 | 24 / 29 / 48 | 4 / 6 / 7 | 1.3 / 2.7 / 0.8 | 1.7 / 0.7 / 1.4 |
| women, arms 38 degrees M | 165 / 188 / 191 | 75 / 90 / 79 | 37 / 47 / 56 | 8 / 14 / 14 | 6.8 / 8.6 / 4.9 | 1.3 / 1.0 / 1.0 |

The armhole folds fall by about half or more in every row. The upper back of the men's L and XL reads more than before (12 to 20 cm against 0 to 8; the limit is 45).

**The numbers sit between tests, which judge one mesh each.** On all pieces alike, no value passed all of them: at 5 times, women's L shirt is 7.2 mm unlike left and right (limit 6); at 6 times and more, a Peter Pan collar is covered at XL or differs left and right. Women's L as it was before is over 6 mm on 3 of 5 mesh sizes (it passed on the default one). So the existing one-mesh checks of left and right are on a knife edge. **Proposed, not done:** judge `upper_back_is_smooth` by the middle of three meshes.

**Not done or not met.**
- A jacket, a shirt with a turned hem and a lone piece on an arm drape as before: the stiffer cloth opened the jacket's lapel (147 and -20 degrees, limit 150; the wide-hips jacket passes by 3 degrees today).
- Fabrics lose their differences in bending in these garments (denim bends as poplin). Ticket 39 began this.
- The bodice with facing and the pushed-out piece that stop settling with lower arms (ticket 43) have no sleeves; this change does not touch them and they were not looked at.
- Arms at 30 to 38 degrees were measured only with a trial build, not the tests. At 30 degrees the folds are halved but still more than at 40 (women's M: 119 cm), and women's S at 105 % did not come to rest (it did not before either).
- In the app's renderer only women's M was looked at (back, without WebGPU: `../pictures/46/app-M-back.jpg`). The collarless jacket, other sleeved wovens of one's own, and the finer cloth of a final picture were not looked at.
- The GPU view's screenshots are blank in the headless browser, as before; the GPU gives the CPU's cloth (0 m) in the shirt's browser check.

**Time.** No solver code changed, so the time of a frame is the same. Frames to rest, over the 41 drapes of the table that rest both before and after: mean 215 before, 197 after. Longer by more than a tenth: women's M at the default mesh (198 to 218) and women's M at 30 degrees, 95 % (254 to 734).

**Checks.** `toile-sim` in release: 320 passed, 0 failed, 9 ignored, no limit changed. `cargo fmt`, clippy clean. App build, `check`, `check:size` (77 040 bytes left), app tests 645 passed. Browser checks: the shirt template's three and the shirt without WebGPU pass. Not run: the other browser checks and the other crates' tests (their code did not change).
