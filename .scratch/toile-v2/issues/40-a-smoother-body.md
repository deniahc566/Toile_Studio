# 40: A smoother body

**Why:** The user finds the 3D model ugly beside a professional garment tool's (2026-12-24). Ticket 38 gave the legs real girths; the shape between them is still made of visible steps.

**What to build:** The mannequin's surface, and the person's with it, looks like one modelled body from the front, the side, the back and three quarters, at S to XL and on plus bodies, women and men.

**Blocked by:** 38

**Status:** in progress

- [ ] The thigh tapers evenly from the crotch to the knee, also on a plus body (thigh 72 and 80 cm); no straight column, no sudden turn above the knee.
- [ ] No ledge under the seat from behind, no ripple at the crotch, no band across the hips.
- [ ] Elbow, wrist, shoulder and neck run into each other without knobs or rings.
- [ ] The body's sampled distance field is mirrored as exactly as the body (it differs by up to 0.9 mm left to right), so a symmetric garment has no cause to hang unevenly.
- [ ] Every measured girth stays within the limits of today's tests. No drape limit is raised.
- [ ] The first load stays within its limit; assets are not larger.
- [ ] README and the Result with pictures before and after.

## Result

**Done.** The torso, legs and arms are natural cubic splines through their cross-sections, with no ball at the elbow or wrist and no band across the hips. The seat is rounder. A man's hip has more of its girth in depth and his waist is a little wider, so the side line runs almost straight. Two soft folds run from the chest and the back onto the arm. The sampled distance field's grid is mirrored. The person is fitted again. The leggings' knee and calf follow a very full thigh. Pictures: `pictures/40/mannequin-before-after.jpg`.

**Not met.**

- Shoulder: the slimmer shoulder first drawn (the arm running out of the shoulder in one curve) left the upper back of a woven shirt in sharp folds, opened the turned hem and stretched a re-meshed piece. The trapezius and the deltoid are as before the ticket; only the folds are new. The outer corner still reads a little as a ball.
- The dark band under the bust on a plus body, the jagged armpit and the hands.
- A typed under-bust far smaller than the bust (under-bust 76 cm with bust 116 cm; no chart body) still gives a wedge-shaped bust, back included. The extra girth of the bust should go to the front.
- Four drape tests fail (`cargo test --release -p toile-sim`, with ticket 35b merged); no limit is changed. The jacket's and the waistcoat's tests pass.

| Test | Measured | Limit |
|---|---|---|
| skirts, box pleats, M | a seam 1.012 mm open | < 1.0 mm |
| shirts, Peter Pan on the T-shirt, men XL | free edge 3.06 mm above the neck line | 3.0 mm |
| shirts, shirt collar, women XL | a vertex juts 7.07 mm out of the edge | < 6 mm |
| collide, facing on layer 1 | not at rest in 1200 frames (nor in 4800) | at rest |

Pictures beside the old body: `pictures/40/three-over-a-limit.jpg` and `pictures/40/facing-at-the-neck.jpg`.

**The first three are near their limits by chance.** On the body before the ticket, the mirrored grid alone takes the box pleats to 1.0003 mm and the Peter Pan collar to 3.006 mm; with the old grid both pass there. With the new body the old grid does not help. The shirt collar XL passed with these curves before the neck radii were made 0.8 % larger.

**The facing.** Not a slow jitter of a few vertices: short bursts at the neckline (shoulder beside the neck, about 1.50 m up), on the facing, the front and the back. Between bursts no vertex or a few move faster than 15 mm/s; in a burst 20 to 160 do, up to 0.3 m/s. The cause is not found. The old grid and the folds do not change it.

**The dress over a T-shirt (found and mended).** The T-shirt's turned hem, pressed to the body, lay just outside the outer face. Its triangles face the body, so the field of the dress's body read the space outside the T-shirt as inside it, up to 8 cm down into the body, and the dress caught there. `under::over` now turns such a triangle away from the body (test in `crates/sim/src/under/tests.rs`).

**The torso's outline.** A guard test (`crates/avatar/tests/outline.rs`): from the hip to under the armpit the side and the back turn by at most 10 /m on seven bodies (before the ticket up to 14, now up to 8.3).

**Other checks.** Avatar, engine and web tests 700 passed; app 644 passed; clippy and svelte-check clean; first load 3 197 077 of 3 309 000 bytes. Browser checks passed: the person (6), the avatar's measurements (3), leggings (2), the collarless jacket (2), the outfit (2), the shirt (4; the first run of its WebGPU check ended with a browser storage error, the second passed).

**The dressed person** (`pictures/40/dressed-before-after.jpg`, women and men M: T-shirt and skirt, T-shirt, jacket). Better: a rounder seat with no flat or edge, smoother knees. Not better:

- Shoulders: with a garment on, the outer corner is still square, as before the ticket.
- The inner thighs now part a little higher than before: a small arch shows under the crotch.
- Hands: fingers spread and stiff. The ticket did not touch them.
- Skin: thin darker streaks run down the legs, before and after alike (the drawing, not the shape).
- A T-shirt tucked in a skirt puffs out at the sides over the waist, before and after alike.
