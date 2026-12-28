# 47: A facing that stays where it is laid

**Why:** The sample bodice with a facing on layer 1 passes its test at 40° arms and fails at every whole degree from 39° to 30° (ticket 43). Any change of body, size or mesh can hit it.

**Status:** built (2026-12-28). One limit is missed at 30° arms, and the strict rest rule is not always reached; see Left.

## Done when

- [x] Cause measured.
- [ ] Fixed at the cause in general code: the test's limits hold on the 95, 100 and 105 % meshes, sizes S, M, XL and arms at 40, 39, 35, 30°.
- [x] A test over several meshes, seen failing before the fix.
- [x] Garments with facings or linings checked with pictures; full sim suite; CPU and GPU 0 m.

## Result

### Built

- **The flip** (`crates/engine/src/laid.rs`). The test's facing was sewn turned over (below). The command that lays a piece of another layer over the piece it is sewn to, with the sewn points crossed, now flips it in the same undo step. A loaded file, a template's piece, a pair crossed before the command and a flip set by hand are left alone. An automatic flip is taken back when the piece's layer is no longer above the pieces it is sewn to; after a reload it stays. The fixture and the limits of the existing test are not changed.
- **The stage** (`crates/sim/src/stage.rs`, `lay` in `cpu.rs`, `lay_stage` in `solver.wgsl`). 150 frames without contacts between the two pieces, then the upper one is put on the lower one by the pattern. The layers decide the side of vertex–face contacts of these pairs only (for every pair it broke ticket 46's facing test without the stage: 4.35 mm inside).
- **The app.** No drape is kept during the stage; a pair that is new or placed again drapes from the start, so the user sees the cloth begin again, and at frame 150 the upper piece moves onto the lower one in one frame.
- **Tests.** `the_facing_stays_outside_on_other_meshes_and_sizes`: meshes 95, 98, 100, 102, 105 % and sizes S, M, XL (the chart's bodies, the sample scaled by bust and height), the existing test's limits, rest by the app's rule (`RestWatch`). Without the fix 3 of the 8 fail (meshes 98, 102, 105 %; on 102 % a vertex 16 mm under the front). With the arms at 39 and 35° (armpit folds as at 40°, a local change not committed) it and the existing test pass; at 30° the new test passes and the existing one does not (Left).
- **CPU and GPU:** 0 m after 170 to 200 frames of the bodice with the facing, through the stage (browser check "facing (ticket 47)").
- **Unchanged garments:** the jacket (collision off and on), the waistcoat and the lined shift dress give the same position hash after 220 frames with main's crates and with these. The full release tests of `toile-sim`, `toile-engine` and `toile-web` pass.
- **Seen in the browser** (the cloth worker): at frame 140 the front shows through the facing in places, at frame 152 the facing lies on the front; nothing looks torn or thrown. [facing](../pictures/47/facing.jpg), [jacket, waistcoat, lined shift](../pictures/47/jacket-waistcoat-shift.jpg).

### After the review

- **No stage across the body.** The sample bodice or T-shirt with the front or the back on layer 1 got a stage (they fit in the pattern), which put one through the body at frame 150. A stage now needs one arrangement point and every point starting within 10 cm of its place.
- **Layer first, then into place:** the flip does not ask how near the two pieces are, so the order of the two commands does not matter.
- **Kept drapes** say what their cloth laid, so switching designs goes on from them again.
- **Three layers:** laid in layer order, one lay pass for each layer (cheap on the GPU: a snapshot and a lay more).
- **A line sheet** waits for a cloth paused in its first stage.
- The staging `find_contacts` is compiled for the first cloth with a stage only. The new multi-case test stops at rest.
- **In the browser** (the cloth worker), the bodice with the facing: a point of the front edited and the bust changed, during the stage (the cloth starts again) and at rest (it goes on from its state); Final pictures asked for during the stage and at rest, with the finer cloth. The facing lies on the front in each.
- **Rerun on the final code:** `toile-engine`, `toile-web` and the app tests pass, and every `toile-sim` test run passes; 14 of the 39 `shirts` tests were not run again (the shared machine). The browser checks of ticket 46 (4), of the facing and of the two neck facings pass, CPU and GPU 0 m. The hashes of the jacket, the waistcoat and the lined shift dress are the same as with main.

### Left

- **Arms at 30°, the existing test:** one facing vertex rests 1.68 mm from the front; the limit is 1.70 mm (contact distance 2.20 mm less 0.5 mm). Every other limit holds, and it rests by the strict rule at frame 747. Not tuned.
- **The strict rest rule** (calm for 30 frames, the existing test's) is not reached within 1200 frames on the 95 and 98 % meshes at 40°: one or two vertices twitch with period 2 just over its limit. The app's rule rests them. In the run looked at, the two vertices are the two sides of one cloth contact; more damping between contact partners (a quarter of the share) made 7 of 8 strictly calm and no cloth friction all 8. Either changes every garment with cloth collision, so neither is in.

### Staged drape, tried on the CPU (throwaway harness, 15 cases: the nine below and meshes of 97, 98, 99, 101, 102, 103 %)

**Third cause, and the largest: the test's facing is sewn turned over.** `AddSeam` pairs the front's neck point at x = −100 mm with the facing's point at x = +100 mm (read from the seam springs), and the facing is placed not flipped. So sewing turns the band over through the front. Turning the seam (`FlipSeam`) or placing the facing flipped (`placement.flip`, the engine's own pairing kept) takes the twist away. Flipped alone does not fix it: 9 of 15 pass with the layer rule below and no stage, 5 with the seam turned and nothing else.

**The stage.** (1) Drape with the facing-to-front contacts off until calm (30 frames, at most 600). The front does not cross itself, the bodice ends wide (193 to 195 mm at 40°), seams under 0.5 mm. (2) Put each facing vertex on the front point that the pattern pairs it with, plus 1.1 × the contact distance along the normal away from the body, blending to 0 within 12 mm of the seam; velocities zero. (3) Contacts on, drape to rest.

**Layer rule for face contacts only** (not for edge or corner contacts, not for edge-edge): needed with the stage. Without it, 7 of 15 pass; the front and the facing tangle again after step 3.

| Harness run (limits: the test's) | Pass | Not at rest |
|---|---|---|
| No stage, today's rule (first round: 3 of nine, 2 of six more) | 5 | - |
| Stage + layer rule, the test's facing as it is (twisted) | 11 | 0 |
| Stage + layer rule, facing placed flipped | 15 | 0 |
| The same, blend 20 mm | 13 | 2 |
| The same, gap 1.3 × | 12 | 3 |

- In the last three rows (45 runs) every other limit holds: 10 or more facing vertices over the front, none under the contact distance, seams at most 0.49 mm.
- **So rest is still partly chance, and this is not finished.** What is left is a period-2 twitch of single vertices just over the calm limit (0.018 to 0.1 m/s against 0.015). In one such run two vertices take turns, one with a full contact list (16) and one with 5 or 6; 32 contacts a slot does not remove it. The app's rest rule (`RestWatch`, which also looks at how far the cloth goes) says at rest in all 15 of the one run measured with it (stage + layer rule, seam turned: 14 of 15 by the test's rule).
- The four failures with the twisted facing are 1 to 3 facing vertices under the contact distance (to −18 mm).

**Open choice:** the test's facing. Placing it flipped is what makes the sewn points meet where they lie; it changes what the test sets up, not its limits. A user who draws and sews such a facing without flipping it gets the same twist.

**Left to build:** the stage in toile-sim (which pairs: a piece on a higher layer and the pieces it is sewn to; the map from the seam pairs, a rotation or a reflection; no stage where the pattern does not fit, as a ruffle), in `cpu.rs` and `solver.wgsl`, the app and the workers, resizing and live edits; the layer-rule change in both solvers; the multi-mesh test; ticket 46's tests (not run with either change); pictures.

Not measured: the jacket, waistcoat and lined shift. Their linings and facings use `lie.rs` contacts, not layers, except the jacket's one piece on layer 2.

### First round (without a stage)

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

**Not tried:** contacts that cannot be passed through (continuous detection) or an untangling step; twice the detection rate (stopped before it finished).
