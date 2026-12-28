# 47: A facing that stays where it is laid

**Why:** The sample bodice with a facing on layer 1 passes its test at 40° arms and fails at every whole degree from 39° to 30° (ticket 43). Any change of body, size or mesh can hit it.

**Status:** cause measured; no fix found (stopped 2026-12-28). No product code changed.

## Done when

- [x] Cause measured.
- [ ] Fixed at the cause in general code: the test's limits hold on the 95, 100 and 105 % meshes, sizes S, M, XL and arms at 40, 39, 35, 30°.
- [ ] A test over several meshes, seen failing before the fix.
- [ ] Garments with facings or linings checked with pictures; full sim suite; CPU and GPU 0 m.

## Result

**It holds at 40° only by chance, at 100 % mesh too.** On meshes of 97, 98, 99, 101, 102 and 103 % at 40°, two pass. On the nine cases below, three pass.

| Case | Outcome (limits: at rest, 10 or more facing vertices over the front, none under the contact distance, seams under 1 mm) |
|---|---|
| 40°, mesh 95 / 100 / 105 % | pass / pass / seam 1.50 mm, one vertex under |
| 40°, size S / M / XL | pass / not at rest / a vertex 5.8 mm inside |
| 39 / 35 / 30° | seam 1.00 mm / 8 over / 9 over, seam 1.10 mm |

Sizes: the chart's women's S, M, XL bodies, the sample pattern scaled by bust (x) and height (y). Angles: armpit folds kept as at 40°.

**Cause, in two parts.**

1. *Sewing flips the middle of the front neckline.* The pieces start about 8 cm in front of the neck; the shoulder seams pull the neckline back in some 30 frames, and its middle and the facing crumple and cross (section pictures; the front crumples with cloth collision off too).
2. *The collision between facing and bodice then keeps the crumple as a tangle.* It has no untangling. In failing runs the facing passes through itself (up to 111 edge crossings) and through the front, and at rest up to 51 of 187 facing-to-front edge contacts push against the side the cloth is on, up to 6.7 mm deep. That force leaves seams open, holds the bodice narrow or keeps it moving. Which tangle forms, if any, depends on small differences.

With no collision between the facing and the bodice (nine cases, then six more meshes) every run rests, seams are at most 0.49 mm and the bodice ends wide. The facing then lies partly inside the front, which is what the collision is for.

**The widths (197 mm at 40°, 172 mm at 30°, ticket 43)** are not the arm and not the start placement: they are whether the tangle formed. 40° ends narrow on some meshes; 35° and 39° end wide with other settings.

**Tried, one at a time, none holds (of the nine cases):**

| Change | Result |
|---|---|
| 12 steps of 12 iterations | all narrow; 1 passes |
| No friction | none rests |
| Contact stiffness × 10 | unstable, seams 3.6 to 20 mm; none passes |
| Contact radius × 2 | seams 1.2 to 2.2 mm; none passes |
| Bending × 3 on the bodice | 3 pass |
| Air drag × 5; seam closing speed ÷ 3 | 2 pass each |
| Layers keep the side they are on (no layer rule) | seams all under 1 mm, all rest; facing ends inside the front in most |
| The same, with drag × 5 and speed ÷ 3 | 7 pass, but 2 of 6 other meshes: chance again |
| Layer rule only for face contacts | 3 pass; seams under 1 mm, facing inside or not at rest |
| Side from the triangle's winding instead of the body | none passes |
| Facing held on the front (no contact between them) for 240 frames | 3 pass |
| Without front-to-back or self contacts | still fails (so the facing-to-bodice contacts) |

**Not tried:** draping the lower layer to rest and then putting the upper layer on it (a staged drape, in the CPU and GPU solvers and the app); contacts that cannot be passed through (continuous detection) or an untangling step; twice the detection rate (stopped before it finished).
