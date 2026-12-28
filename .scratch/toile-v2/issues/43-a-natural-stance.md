# 43: A natural stance and round shoulders

**Why:** Beside a professional garment tool's model the two worst things at full length are arms held 40° out like a doll and square corners at the shoulders under every garment.

**What to build:**
1. The arms stand 25° from the body, in the collision body, the placing of the sleeves and the person.
2. The collision body loses the flat shelf and the knob at the shoulder point: one slope from the neck that turns down into the arm. Body measurements (shoulder width and the others) stay.

**Blocked by:** 40, 42; the contacts work of ticket 41 (both change drape numbers)

**Status:** parked: no arm angle under 40° passes the existing drape tests; the arms stay at 40° (nothing shipped)

## Done when

- [ ] Arms at 25°, the person posed to the same angle, women and men.
- [ ] No shelf at the shoulder point, with and without a garment; measurements unchanged.
- [ ] Every offered template and detail rests on S, M, XL and plus bodies: seams under 1 mm, nothing inside the body.
- [ ] Hands do not enter a garment or the hips on wide-hip bodies.
- [ ] CPU and GPU match (0 m difference).
- [ ] Pictures at 64 samples looked at; README and Result.

## Result (2026-12-28, after ticket 46; not built)

**The shoulder part is dropped.** A roof line over the trapezius and the armpit's top fold, with a 20 mm arm fillet, was tried: both made the back of a shirt much worse, so neither is to be built.

**Arms.** The goal was 30°, else the lowest angle under 40° at which every existing test passes with no limit moved. There is none: the bodice with a facing (`the_sample_bodice_with_a_facing_on_layer_1_rests_with_the_facing_outside`; 40° passes, 12 vertices, nearest 14.6 mm, seams 0.82 mm) fails at every whole degree from 39° to 30°. Limits: at least 10 facing vertices over the front, none too near it, seams under 1 mm.

| Angle | As merged | Armpit folds kept at 40° |
|---|---|---|
| 39° | 5 vertices over | seam 1.00 mm |
| 38° | seam 1.13 mm | seam 1.03 mm |
| 37° | nearest 2.15 mm, seam 1.05 | 9 vertices over |
| 36° | nearest 4.50 mm | nearest 1.59 mm |
| 35° | nearest 1.35 mm | seam 1.85 mm |
| 34° | nearest 1.67 mm, seam 1.69 | not at rest |
| 33° | nearest 8.89 mm, seam 1.11 | seam 1.71 mm |
| 32° | not run | not at rest |
| 31° | not run | seam 1.16 mm |
| 30° | nearest 1.42 mm | nearest 0.49 mm |

"Armpit folds kept at 40°": the two folds of the trunk pointed along the arm, so the trunk changed with the arm's angle. Pointing them as at 40° made the pushed-out piece and the lapel jacket pass again.

At **35°**, folds kept (body, yoke, collide, jacket, skirts, shirts run whole), three fail: the bodice; the yoked T-shirt's back (95 % of vertices within 21.7 mm of the drape before, limit 20; it passed without the folds change); the women's M shirt with a Peter Pan collar (a collar vertex juts 6.7 mm out of the edge).

At **30°**:

- Folds kept: the bodice; men's XL jacket (a pressed fold opens to 19°, over 150° asked); shirts: women's S at 105 % mesh not at rest, women's M with a turned hem not at rest, women's L Peter Pan collar (cloth over the collar), the too-small shirt's test (fit strain 0.73 and 0.92).
- As merged: the pushed-out piece (0.26 mm inside), the bodice, the jacket (21°), the boat-neck long-sleeved dress M not at rest, the ruffled shift dress M (seam 1.25 mm). Skirts not run again with the folds kept.
- The mesh measurement test fails on one extreme body (bust 125.2 cm for 124); it passes from 32° up.

**Not established:** why the arm's angle reaches the bodice. With the folds kept it still does, although no bodice vertex ends within 6 mm of the arm at 30° or 40°; at rest the pieces are 197 mm wide each side at 40° and 172 mm at 30°. The results jump from one degree to the next, close to the limits.

**Kept for later.** The commit before the last revert on this branch ("Ticket 43 (not accepted)") holds the 35° change: `ARM_ANGLE`, the shoulder joint and the taped arm length still found at 40° (measurements unchanged), the folds at 40°, and a test that the forearms clear hips of 112 cm and more (bare body; garments not checked). At 35° the old width bound of the sample test holds (1.18 m); at 30° it would need 0.95 to 1.15 m.

**Not done:** pockets, outfit, lining, waistcoat and the other drape tests at the new angles; S, M, XL, plus pictures; the person; GPU; first-load size; README.

Step 1's picture of three arm angles: `pictures/43/arms-three-ways.jpg` (40°, 30°, 25°, before ticket 46).
