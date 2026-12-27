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

## Result (in work)

**Done.** The torso, legs and arms are natural cubic splines through their cross-sections, with no ball at the elbow or wrist and no band across the hips. The seat is rounder. A man's hip has more of its girth in depth and his waist is a little wider, so the side line runs almost straight. Two soft folds run from the chest and the back onto the arm. The sampled distance field's grid is mirrored. The person is fitted again. The leggings' knee and calf follow a very full thigh. Pictures: `pictures/40/mannequin-before-after.jpg`.

**Not met.**

- Shoulder: the slimmer shoulder first drawn (the arm running out of the shoulder in one curve) left the upper back of a woven shirt in sharp folds, opened the turned hem and stretched a re-meshed piece. The trapezius and the deltoid are as before the ticket; only the folds are new. The outer corner still reads a little as a ball.
- The dark band under the bust on a plus body, the jagged armpit and the hands.
- A typed under-bust far smaller than the bust (under-bust 76 cm with bust 116 cm; no chart body) still gives a wedge-shaped bust, back included. The extra girth of the bust should go to the front.
- Browser checks and pictures of the dressed person: not run yet.
- Five drape tests fail (`cargo test --release -p toile-sim`); no limit is changed. All of them pass on the body before the ticket.

| Test | Measured | Limit |
|---|---|---|
| skirts, box pleats, M | a seam 1.012 mm open | < 1.0 mm |
| shirts, Peter Pan on the T-shirt, men XL | free edge 3.06 mm above the neck line | 3.0 mm |
| shirts, shirt collar, women XL | a vertex juts 7.07 mm out of the edge | < 6 mm |
| outfit, shift dress over a T-shirt, M | never at rest, a seam 90 mm open | at rest |
| collide, facing on layer 1 | not at rest in 1200 frames (nor in 4800) | at rest (picture `pictures/40/facing-at-the-neck.jpg`) |

**Causes found.** With the body before the ticket all pass. With the smooth curves alone (before the shoulder round) the turned hem, the re-meshed piece and the women's shirt collars S to XL already failed: the shoulder's smaller mass. With the old trapezius and deltoid they pass. The two shirt collars passed with the same body before the neck radii were made 0.8 % larger and the shipped mannequin was made again, so they and the box pleats are near their limits by chance, unlike the dress over the T-shirt, whose open seam is a broken drape and whose cause is not found.

**Other checks.** Avatar, engine and web tests 696 passed; app 642 passed; clippy and svelte-check clean; first load 3 305 955 of 3 309 000 bytes.
