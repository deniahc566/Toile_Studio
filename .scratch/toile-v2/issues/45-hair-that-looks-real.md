# 45: Hair that looks like hair

**Why:** The user finds the person ugly beside a professional garment tool's (2026-12-27). At full length only the hair's outline and the face's contrast show; close up the hairline looked drawn on.

**What:** Hair and scalp only. A wound low bun with hair running into it (the women's default). A short cut with a soft fade. No pale slivers. Every view at least as good as before.

**Step 1 (dropped after review).** The data's CC0 card hairs under a made bun. Judged worse in places: on pulled-back hair the card textures read as cropped, mottled fur, the man's crown was worse than before, her hairline was level with square corners, and dark flaps stood behind the ears.

**Step 2 (this result).** The best of both: the strand cap of ticket 42 again, made by code, with a new hairline, step 1's wound bun, no card source.

**Limits:** CC0 or made here, no likeness of a real person. Hair stays out of the first load, no more bytes or triangles than before per style. The face is ticket 44.

**Blocked by:** 42, 44

**Status:** ready for review; not met in full (below)

- [x] The source of the hair is CC0 or made here, and the license file says which.
- [x] Her skull is long combed strands from the hairline to the bun or band: no mottled short hair, no band across the back.
- [x] Her hairline is a rounded arch, lower than step 1's, through the temple without a corner, down to a thin wisp before the ear.
- [x] The bun is low, at the nape, a wound coil with the hair running into it; no loose hook. The ponytail works.
- [x] The ears are skin.
- [x] The man's crown: no star, no seam, no saw teeth.
- [ ] The man's fade has no level edge in any view (from the rear the lower edge of the hair is still a soft level line).
- [ ] Every view at least as good as before (the list below).
- [x] Budgets: each style no more bytes or triangles than before; first load under the limit.
- [ ] Frame time measured on a real GPU.

## Result

Pictures, final pictures at 64 samples. Views from the left: three quarters, front, side, rear, the other three quarters, rear three quarters.

- `pictures/45/women-three-ways.jpg`, `men-three-ways.jpg`, `ponytail-three-ways.jpg`: before, step 1, step 2, from the top, all on the head from before ticket 44 (step 2's man there has a shorter stubble than the final one).
- `new-head.jpg`: on ticket 44's head, in pairs (before above, step 2 below): woman with bun, man, ponytail. A red line parts the pairs.
- `sizes.jpg`: S, XL and a plus body, woman above, man below (on the head from before ticket 44).
- `live.jpg`: the live view, before (top two rows, head from before 44) and step 2 on ticket 44's head (bottom two rows).

**Done.**

- **The cap.** Ticket 42's strand cap, its texture mirrored from tile to tile (no seam). Its strands go to a place under what is gathered (her bun, her tail), for the man to a place under the fade, so nothing meets on a crown.
- **The hairline** is placed from the head's measures: the eyes, the crown's height over them, the middle of the head, the middle of each ear. It follows ticket 44's head without a change. Her middle is about 9 mm lower than in step 1.
- **The bun** is step 1's: two twisted locks wound on a core. Its outer end now lies under the hair that runs in.
- **The short cut.** Brushed back, its strands ending over a stubble painted on the skin, which thins downward over about 4 cm, around the nape too.
- **Ears.** `make-person.py` gives the hair the middle of each ear; the cap and the scalp's paint stay off an oval about it.
- **The crown's tip.** The head's radius was smoothed with the elevations taken round, which drew a small point on top. Fixed.

**Fixed sizes that do not follow the head** (`person_hair.py`): the hairline's heights at the reference crown height of 110 mm (scaled by the head's own crown height) and its angles around the head over the face; the ear's half size (29 by 19 mm); the sideburn's and side lock's points about the ear; the bun's size (41 mm radius) and the ponytail's lengths; the directions to the bun, the tie and the cut's gathering place.

**Sizes** (before is main with ticket 44's head). Hair meshes: bun 121 492 bytes (126 164), ponytail 101 971 (103 971), short cut 45 933 (96 545). Triangles: 9 876 (10 354), 8 047 (8 406), 3 749 (6 886). Texture `hair.webp` 140 386, as before. One body with its default hair: woman 1 053 256 bytes (1 058 066), man 934 579 (1 006 613). First load 3 231 840 of 3 309 000 after gzip.

**Frame time.** Not comparable: software rendering on a shared machine whose load went from 6 to 70. An orbit step, median of 30, one run: before (head from before 44) whole figure 145 ms (woman) and 164 ms (man), at the head 172 and 183 ms; step 2 on ticket 44's head 172 and 183 ms, 196 and 224 ms. The run of main with ticket 44's head timed out under load. The hair has fewer triangles than before in every style. A real GPU: not measured.

**Not as good, or still ugly** (judged from the pictures).

- The man from the rear: the hair's lower edge reads as a level line with stubble under it. Before, the cap's own strands ran into a darker stubble; before also had a star on the crown.
- The man's front and top are smoother and rounder than before: less volume and fewer separate strands. His hairline has a short step before the sideburn.
- Her hairline is even and, in the middle, nearly level: it can read as a short fringe or a cap, mostly with the ponytail. Before, it was higher and more feathery.
- The bun from the side is two lumps, less smooth than before.
- Her sideburn wisp before the ear is a dark, pointed stripe.
- The ponytail's tail is unchanged, with its thin separate ribbons.

**Checks** (on ticket 44's head). `cargo fmt --check` and clippy (`-D warnings`) pass; `cargo test --release -p toile-avatar` 60 of 60; `npm run build:deps` and `npm run build` pass; `npm run check` 0 errors; app tests 645 of 645; the size check passes; the person's browser checks 6 of 6. Looked at: front, three quarters, side, rear and rear three quarters at 64 samples for both sexes, bun and ponytail; half and full length; the live view. S, XL and plus: faces only, on the head from before ticket 44, not repeated on the new one. Not run: the other crates' tests, other browser checks, a real GPU.
