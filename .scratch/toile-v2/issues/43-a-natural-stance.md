# 43: A natural stance and round shoulders

**Why:** Beside a professional garment tool's model the two worst things at full length are arms held 40° out like a doll and square corners at the shoulders under every garment.

**What to build:**
1. The arms stand 25° from the body, in the collision body, the placing of the sleeves and the person.
2. The collision body loses the flat shelf and the knob at the shoulder point: one slope from the neck that turns down into the arm. Body measurements (shoulder width and the others) stay.

**Blocked by:** 40, 42; the contacts work of ticket 41 (both change drape numbers)

**Status:** parked: no arm angle from 35° to 38° passes every drape test (tried again after ticket 47); the arms stay at 40° (nothing shipped)

## Done when

- [ ] Arms at 25°, the person posed to the same angle, women and men.
- [ ] No shelf at the shoulder point, with and without a garment; measurements unchanged.
- [ ] Every offered template and detail rests on S, M, XL and plus bodies: seams under 1 mm, nothing inside the body.
- [ ] Hands do not enter a garment or the hips on wide-hip bodies.
- [ ] CPU and GPU match (0 m difference).
- [ ] Pictures at 64 samples looked at; README and Result.

## Result (2026-12-28, after ticket 47; not built)

The arms stay at 40°. Ticket 47 removed the block it was about (the bodice with a facing passes at 35°, and the other failures listed before are gone), but no angle from 35° to 38° passes every drape test. The code of the try is in the history of the branch (up to `d527ec9`) and is reverted. The shoulder part stays dropped.

**At 35°** (full release suites of `toile-avatar` and `toile-sim`): everything passes but four tests.

| Test | 35° | 36° | 37° | 38° | Limit |
|---|---|---|---|---|---|
| Yoked T-shirt's back, 95 % of vertices from the drape before the cut | 21.7 mm | **20.8** | 16.2 | 15.4 | 20 mm |
| Women's M shirt, Peter Pan collar, a vertex out of the edge | 6.7 mm | 6.7 | 6.6 | 6.2 | 6 mm |
| A piece meshed again (finer mesh): fastest vertex, or stretch | 0.69 m/s | passes | **stretch 0.855** | passes | 0.6 m/s, 0.9 |
| T-shirt with a turned hem at rest | never | frame 1854 | frame 1257 | **never** | 2000 frames |

With the collar fixed (below), 36°, 37° and 38° still fail one test each (bold). 36° and 37° had only these four tests run. At 38° the whole release suites of `toile-avatar` and `toile-sim` ran: the only failures are the turned hem and, without its fix, the collar. So the closest angle is 38°, one test short.

**(b), the yoke.** The test compares two drapes of the same run, not recorded numbers. It is chance with the mesh, at 40° too: one of 9 meshes (95 to 105 %) fails there (20.4 mm at 95 %; the other eight are 13.9 to 18.2 mm). At 35° two of the 9 are over 20 mm (21.7 and 22.4) and one more leaves a corner seam 1.52 mm open (limit 1.5); the other six are 14.0 to 17.4 mm. No body-wide shift: the pieces move 2 to 5 mm on average, and folds that form differently make the far end of the spread. Not fixed.

**(c), the collar.** Also chance with the mesh, at 40° too: at 102 % a vertex juts 6.3 mm, and at 101 % one place of cloth is over the collar. Cause: the step that lifts the leaf over cloth that comes through it lifted one vertex by itself (with that step off, the edge juts 2.8 mm and the cloth shows through). A fix held on every mesh tried (at most 5.1 mm): the lift tapers along the free edge of a flat collar (on a shirt collar it took men's S 8.3 mm off the cloth, limit 8). It is reverted with the rest; it could ship without the angle (`git diff 735f78c d527ec9 -- crates/sim`).

**Seen at 38°** (64 samples, WebGL2 and the CPU cloth, the person): T-shirt, long-sleeved shirt and dress on women and men, and the men's jacket, look as at 40° ([women](../pictures/43/women-40-38.jpg), [men](../pictures/43/men-40-38.jpg)). **The women's M jacket is worse:** the left sleeve hangs in a pouch under the armpit, which it does not at 40°. Over four sizes ([backs](../pictures/43/jacket-back-sizes-40-38.jpg)) the pouch shows at M, L and XL at 38°, and a smaller one at L and XL at 40°: it is not new, but more frequent. By the rule that no garment may look worse, 38° fails on looks too.

**Checked at 38°:** CPU and GPU 0 m (5 browser checks: the cloth on the body, the bodice with seams, the T-shirt, the facing, cloth collision); the person's 6 browser checks; `svelte-check`, build and size (3 242 597 of 3 309 000 bytes). Forearms stay more than 60 mm from the trunk on hips of 112 cm and more; on XL with hips 10 cm over, cloth below the elbow is 110 mm (T-shirt) and 160 mm (A-line skirt) from the arm.

**Not done:** sizes S, XL and plus at the new angles beyond the tests; the pictures at 35°; a real GPU; README (nothing changed for a user).
