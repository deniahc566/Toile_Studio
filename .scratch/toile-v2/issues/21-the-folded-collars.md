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
- [ ] No other garment's drape changes (say how it was measured); the time of a frame does not grow for garments without a folded collar.
