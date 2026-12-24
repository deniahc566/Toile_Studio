# 21: The folded collars: the shirt collar and the Peter Pan collar

**What to build:** Ticket 07 drafted both collars and their numbers are right (closed outlines, seams under 1 mm at rest, no vertex inside the body), but on the avatar they look broken, so they are not in the Details list (`"offered": false` in `crates/engine/details/collar-shirt.json` and `collar-peter-pan.json`) and the shirt starts with the mandarin collar. Seen on 2026-12-22:
- The shirt collar stands up around the jaw instead of folding down over the stand; one end sticks out, and there is a hole between the stand and the shirt at the front.
- One half of the Peter Pan collar goes under the shirt; the other ends stand up.

Make them look like collars, then offer them again.

Where to look (the notes of ticket 07 and of the review; check them):
- A sewn edge has no bending of its own, so a leaf that starts outside the stand with its outer edge down should hang down. See where the leaf starts (its placement on the neck, which side is out, which way is down) before you add physics.
- The engine has no fold line in 3D (a rest angle along an internal line: MVP ticket 52, parked) and the cloth collision is off by default; with it off a layer rests only 2 mm farther out (`LAYER_LIFT`).
- The ends of the stand are not sewn to each other at the front.

**Blocked by:** 07

**Status:** ready-for-agent

- [ ] The shirt collar on the shirt, women's and men's S to XL: it folds over the stand all around, its points lie on the shirt at the front, left and right alike, with no hole at the neck. Pictures from the front, the side and the back, near, in the Result.
- [ ] The Peter Pan collar on the shirt, the T-shirt and the dress: it lies flat on the garment all around, left and right alike.
- [ ] A test that sees what a person sees, not only the seams: for example every vertex of the leaf's outer edge is below the seam to the stand and outside the shirt.
- [ ] Both are in the Details list again; the shirt starts with the shirt collar; the texts and the card say so.
- [x] No other garment's drape changes (say how it was measured); the time of a frame does not grow for garments without a folded collar.

## State at the pause (2026-12-24)

**The Result below is of the try before and is out of date.** Since then the hanging part of a collar is laid on the draped garment by geometry (`crates/sim/src/collar.rs`, called from the 3D view while the cloth drapes and at rest), both collars read as their collar (`.scratch/toile-v2/pictures/21/`) and are offered, and the shirt starts with the shirt collar. The last changes (the bounds of the test, how far each side follows its own cloth) were not checked. Write the Result anew.

## Result (2026-12-23): neither collar is offered

Both collars now start round the neck and stay in place, but **neither reads as its collar on the avatar**, so both keep `"offered": false` and the shirt still starts with the mandarin collar.

**The fault that was found.** The collar pieces started as flat strips on the torso's wrap cylinder (45 cm in radius), behind the head. The seams dragged them to the neckline: they stood around the jaw, the ends crumpled, one half went under the shirt. A free leaf that started strained (pushed out of the body) was also flung in the first frames.

**What is built now** (`crates/engine/src/worn.rs`, README "Folded collars").
- A piece says `"worn": { "slope": degrees, "interfaced": true }`. Its neck edge goes round a ring (a stand: the section of the neck; a flat collar: the neckline on the body), and the piece goes from it at the slope, out over the shoulders.
- The drape holds an interfaced piece where it starts and sews the garment to it. So the collar is designed, not simulated. The solver did not change.
- The Peter Pan collar's seams and mirrored half were turned so that its right side is out.

**Numbers.** Native drapes, S, M and XL: at rest with seams under 1 mm (the shirt with each collar; the T-shirt and the dress with the Peter Pan collar), left and right within 7 mm. GPU against CPU on the shirt M with the shirt collar: 0 m after 40 frames. The shirt M with the shirt collar rests after 348 frames, with the mandarin collar after 288 (`settle.rs`).

**How each collar looks** in the app (camera level with the neck, white poplin):
- Shirt collar, front: the stand and its button show; the two halves of the leaf stick out sideways like wings. No two points lie on the shirt. Side and back: the leaf floats over the shoulders with a gap under it.
- Peter Pan collar, front: a soft ring; the round front ends hardly show, and on the shirt the front crosses it. Side: a floating ring with a gap. Back: a thin band. Seen from above it looks much better than from the front, and the pictures from above misled the first judgement. The T-shirt and the dress were judged on native pictures with a level camera only.

**Why.** The shirt stands high by the neck. A collar 2.4 to 3.4 cm clear of the body is over it, and floats. At 1.2 to 1.8 cm it lies down, but the shirt covers it and the neck reads as a funnel collar. The values in `worn.rs` are assumed.

**What it would take.** The garment must lie under the collar: a one-sided contact of the garment against the held collar in both solvers, or a collar that is built on the garment after it is draped. The test `collar_is_seen` (in `shirts.rs`) catches a collar that is flung, covered or one-sided, but it passes on these two, so it is not yet the test that the third box asks for.

**Known too:** with cloth collision on (not the default) the seams by a held collar stayed 2 to 3.5 mm open (measured with an earlier clearance).

**No other garment changes.** Rest positions of the 14 other cases of `settle.rs` (T-shirt, skirt, dress, sample bodice) and of the shirt are the same as on the integration branch (0.00 mm). No shader or solver change; only worn pieces take the new path, so the time of a frame of other garments is the same.

