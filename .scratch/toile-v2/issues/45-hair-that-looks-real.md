# 45: Hair that looks like hair

**Why:** The user finds the person ugly beside a professional garment tool's (2026-12-27). At full length only the hair's outline and the face's contrast show; close up the hairline looked drawn on. The generated cap had been tried in six rounds: a helmet with a lumpy crown, dark painted zones at the temples, a fan of strokes at the parting, pale slivers, a bun joined to nothing, a saw-tooth hairline on the man.

**What:** Replace the cap. The data's CC0 card hairs (`short04` for her, `short01` for him; chosen by picture) under the made bun, ponytail and fine hairs. A wound low bun with hair running into it (the women's default). A short cut with a soft fade. No pale slivers. Hair and scalp only; the face is another ticket.

**Limits:** CC0 or made here, no likeness of a real person. Hair stays out of the first load, about 250 KB a style at most, live triangles within twice of before. No other limit moves.

**Blocked by:** 42

**Status:** ready for review; not met in full (below)

- [x] The source of the hair is CC0 or made here, and the license file says which.
- [x] The women's hairline is drawn by strands: no fan at the parting, no painted zone at the temples.
- [x] The bun is low, at the nape, a wound coil with the hair running into it. The ponytail works.
- [x] The man's short cut: no saw teeth, a fade at sides and nape.
- [ ] No pale slivers at all (the large ones are gone; small ones are left, below).
- [ ] The man's crown looks like hair close up.
- [x] Budgets: hair out of the first load, each style under 250 KB, live triangles about as before.
- [ ] Frame time measured on a real GPU.

## Result

Pictures (final pictures at 64 samples, before on top): `pictures/45/women-face.jpg`, `women-rear.jpg`, `men-face.jpg`, `men-rear.jpg`; `ponytail.jpg`; `live.jpg` (the live view on its grey, woman above, man below).

**Done.**

- **The cap is gone.** `scripts/person_hair.py` is new. It takes the largest piece of the data's card hair (`short04` for her, pulled back; `short01` for him), welds its seam, turns hers 4.5° forward, cuts each triangle in four, lays it close to the head at the sides and the nape, recolors its texture and keeps only the texels in use. The scalp's color is read from what the cards cover.
- **The bun** is two locks twisted and wound on a core, at the nape, with one sheet of strands from the cap into it. **The ponytail** uses the same sheet, a band and a tail of ribbons and locks. The fine hairs at the hairline are made.
- **The short cut.** Beside the temples the cards fade out and are cut away, and the skin's paint carries the fade to the nape.
- **The head without the ears.** `make-person.py` now leaves the ears out of the head's shape by an oval about each. Before, the head was as wide as their rims.
- **No occlusion from hair on the skin.** `make-person` baked the card triangles as solid walls, which darkened the cheeks in the final picture.
- **Texture per kind:** `female-hair.webp`, `male-hair.webp` (before: one `hair.webp`).

**Found (pale slivers).** Two causes. The head's triangles kept the ears' rims, so cards beside the temples were laid 8 to 10 mm out from the skull, and where they were half faded they stood over the background. And the sheet into the bun was still half clear where it leaves the head.

**Sizes.** Hair meshes: bun 99 087 bytes (before 125 575), ponytail 109 243 (103 491), short cut 101 593 (96 591). Textures: 58 988 and 40 180 (one of 140 386). Triangles, drawn in the live view as in stills: bun 7 724 (10 309), ponytail 8 236 (8 370), short cut 7 951 (6 890). One body with its default hair: woman 932 105 bytes (1 026 759), man 855 151 (984 373). The first load is 3 231 696 bytes of 3 309 000 after gzip; the hair files are not in it, and this ticket's app change is two asset imports (the base of before this ticket was not built again).

**Frame time.** Software rendering (headless Chromium, no GPU), an orbit step, median of 30, two runs each on a machine that had other work: whole figure 115 to 157 ms before and 128 to 144 ms after; at the head 149 to 168 ms before and 145 to 188 ms after. No difference that the noise would not explain. A real GPU: not measured.

**Still ugly** (judged from the pictures).

- The man's crown, close up: soft, smeared strands from the source texture, a lighter seam down the middle of the back, a lumpy outline. From the back it is worse than the smooth hair before.
- The man's temples: a flat grain below the edge of the cards, and the edge shows from the side as a faint level line.
- Small pale specks remain: at his temple, under her bun at the nape, and a thin white line on the ponytail near the band, seen close.
- Her hairline is a clean line with a sharp corner at each temple, and the forehead reads high.
- Small dark points stick out behind her ears, seen from the front and the back.
- A diagonal band of light across the back of her head at three quarters (the shine on the card's turn).
- The bun's locks are smooth tubes; up close they read more as rope than as hair.

**Checks.** `cargo fmt --check` and clippy (`-D warnings`) pass; `cargo test --release -p toile-avatar` 59 of 59; `npm run build:deps` and `npm run build` pass; `npm run check` 0 errors; app tests 643 of 645, the two that failed ran over their 5 s with other work on the machine and `Drafting.test.ts` alone passes 12 of 12; the size check passes; the person's browser checks 6 of 6. Looked at: front, three quarters, side and back at 64 samples (face), half and full length, the live view, and faces of S, XL and a plus body of each sex. Not run: the other crates' tests (their code did not change), other browser checks, a real GPU.
