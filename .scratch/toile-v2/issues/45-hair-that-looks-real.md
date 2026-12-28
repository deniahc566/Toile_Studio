# 45: Hair that looks like hair

**Why:** The user finds the person ugly beside a professional garment tool's (2026-12-27). At full length only the hair's outline and the face's contrast show; close up the hairline looked drawn on.

**What:** Hair and scalp only. A wound low bun with hair running into it (the women's default). A short cut with a soft fade. No pale slivers. Every view at least as good as before.

**Step 1 (dropped after review).** The data's CC0 card hairs under a made bun. Judged worse in places: on pulled-back hair the card textures read as cropped, mottled fur, the man's crown was worse than before, her hairline was level with square corners, and dark flaps stood behind the ears.

**Step 2.** The strand cap of ticket 42 again, made by code, with a new hairline and step 1's wound bun. Not shipped: from the front it read as a cap.

**Step 3 (this result).** A higher, feathered hairline for her; volume and brushed-back locks for him; a ragged, curved lower edge at the back of his cut; one rounded bun.

**Limits:** CC0 or made here, no likeness of a real person. Hair stays out of the first load, no more bytes or triangles than before per style. The face is ticket 44.

**Blocked by:** 42, 44

**Status:** ready for review; not met in full (below)

- [x] The source of the hair is CC0 or made here, and the license file says which.
- [x] Her hairline is a rounded arch near the height of before, down the temple without a corner, its edge single strands with skin between.
- [x] Her temples are covered; no dark wisp before the ear; the ears are skin.
- [x] The bun is low, at the nape, one rounded volume with the hair running into it. The ponytail works.
- [x] The man's crown: no star, no seam, no saw teeth. He has a sideburn.
- [x] The man's hair ends at the back in strands of different lengths on a curve, lower at the middle, in pictures and in the live view.
- [ ] Every view at least as good as before (the list below).
- [x] Budgets: each style no more bytes or triangles than before; first load under the limit.
- [ ] Frame time measured on a real GPU.

## Result

Pictures at 64 samples, on ticket 44's head. Views from the left: three quarters, front, side, rear, the other three quarters, rear three quarters.

- `pictures/45/step3-bun.jpg`, `step3-man.jpg`, `step3-ponytail.jpg`: rows before, step 2, step 3.
- `step3-sizes.jpg`: faces at S, XL and a plus body (woman above, man below), step 3.
- `step3-live.jpg`: the live view, step 3.

**Done.**

- **Her hairline** is about 15 mm higher in the middle than in step 2 (67.5 mm over the eyes on a 110 mm crown; before: 64 mm), an arch that comes down the temple. The cap thins toward it, unevenly, and 170 single hairs begin in the skin and run back.
- **The bun** is the bun of before at about 85 % of its size (the step 2 bun was two lumps from the side).
- **The side wisp** is gone; the temple hair ends higher.
- **The short cut.** Locks brushed back over the front and the top; 44 fine hairs at the hairline, a more uneven line, a softer temple corner; the lower edge of the long hair goes up and down and is about 25 mm lower at the middle of the back than at 45 degrees from it, with single strands of different lengths over a stubble that fades down.
- **The hairline** is placed from the head's measures (eyes, crown height, middle of the head, middle of the ears), so it follows the head.

**Fixed sizes that do not follow the head** (`person_hair.py`): only the heights of `FRONTS` scale with the head (with its crown's height over the eyes). `SIDE_LOCK`, `OVER_EAR` and `BACK` are fixed metres from the ear or the eyes; also fixed are the angles of `FRONTS`, the ear's half size (29 by 19 mm), the bun's size and the ponytail's lengths, the directions to the bun, the tie and the cut's gathering place, and the lengths of the single strands.

**Sizes** (before is main). Hair meshes: bun 109 802 bytes (126 164), ponytail 96 396 (103 971), short cut 85 494 (96 545). Triangles: 8 430 (10 354), 7 204 (8 406), 5 629 (6 886). Texture `hair.webp` 140 386, as before. One body with its default hair: woman 1 042 120 bytes (1 058 066), man 940 812 (1 006 613). First load 3 231 865 of 3 309 000 after gzip.

**Frame time.** Not comparable: software rendering on a shared machine under changing load. An orbit step, median, one run of step 3: whole figure 181 ms (woman) and 214 ms (man), at the head 234 and 284 ms. The hair has fewer triangles than before in every style. A real GPU: not measured.

**Not as good as before, or still ugly** (judged from the pictures).

- The man's temple, in the three-quarter and side views: the hair's front edge is nearly upright and the sideburn ends in a small notch; before, a soft slanting line ran to above the ear. Before had no sideburn, so it was not taken back.
- The man's front: close to before, but with fewer standing strands; the single hairs at his hairline can read as a comb's teeth close up. From the side, a faint kink in the shading at the upper front.
- The man from behind: the stubble under the ends is lighter and shorter than the fade of before.
- Her single hairs at the hairline are a little bristly close up; before they were finer at the middle.
- The ponytail's tail is unchanged, with its thin separate ribbons.

**Checks.** `cargo fmt --check` and clippy (`-D warnings`) pass; `cargo test --release -p toile-avatar` 60 of 60; `npm run build:deps` and `npm run build` pass; `npm run check` 0 errors; the size check passes; the person's browser checks 6 of 6. App tests: 643 of 645 in the full run; the two in `Drafting.test.ts` passed the 5 s time limit on the loaded machine, and the file alone passes (12 of 12). Looked at: front, three quarters, side, rear and rear three quarters for bun, short cut and ponytail; the live view; front and side faces at S, XL and plus (at XL the man's crown is outside the frame of those two views). Not looked at again in step 3: half and full length. Not run: the other crates' tests, other browser checks, a real GPU.
