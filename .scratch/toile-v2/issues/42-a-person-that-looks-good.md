# 42: A person that looks good

**Why:** The user still finds the person ugly beside a professional garment tool's (2026-12-27).

**What to build, in this order:** (1) proportions and stance: a head that does not look small on wide shoulders, relaxed hands; (2) find where the square outer corner of the shoulder under garments comes from; (3) skin: no dark streaks down the legs, less flat and waxy; (4) close the small arch under the crotch of the person's shorts; (5) calmer faces; (6) a gentler light and floor in the final picture.

**Limits:** the collision body does not change, so garments drape as before. The first load stays within its limit. New assets are CC0 or made here. The person is always shown clothed, at least in the base shorts and top, in a neutral pose.

**Blocked by:** 40

**Status:** done, except the arch under the crotch of the shorts (tried and taken back, see below)

- [x] Hands at rest: fingers together and a little curled.
- [x] A head and a neck that fit the shoulders.
- [x] The source of the shoulder's square corner is known, with pictures.
- [x] The source of the streaks down the legs is known.
- [x] A little color variation at knees, elbows and knuckles.
- [ ] No arch under the crotch of the shorts.
- [x] Faces: lids, gaze, lips, brows.
- [x] Light and floor of the final picture: kept as they are.

## Result (items 1 to 3)

**Done.**

- **Hands.** `make-person.py` poses the hand: it hangs from the wrist toward straight down (35 % of the way), the fingers close 80 % of their spread and bend a little more from the index to the little finger, the thumb comes toward the index finger. The same for every size, both sexes.
- **Head and neck.** The head is scaled by 0.985 (women) and 0.975 (men), before 0.942 and 0.923; a man's face is narrowed less; both necks are wider. Measured on the fitted person: the head from the chin is 21.5 cm (before 20.6) for her, 8.1 heads in her height (before 8.5), and 22.5 cm (before 21.0) for him, 7.8 heads (before 8.3); the neck is 10.7 cm wide (10.0) and 11.3 cm (10.7).
- **Limb outlines.** `round_limbs` in `make-person` (the shin's rounding of before, now on the whole leg and arm) takes the sharp turns out of the outlines at the thigh, calf, elbow and deltoid. It only moves skin inward.
- **Skin.** The color that the script's evening takes out is painted back where skin is thin over a joint: knees, elbows, knuckles, finger tips, ankles; the hollow of the knee a little darker, the shin's ridge a little lighter; a faint mottle.

**Found.**

- **The square shoulder corner comes from the collision body and the drape over it, not from the person's deltoid or skin.** On the plain mannequin the outline of the T-shirt and of both jackets at the shoulder is the same as on the person, corner included. With no garment the plain mannequin itself has a small knob at the shoulder point (ticket 40 noted it), and the cloth lies over it; the person's own skin there is rounder. Changing it means changing the collision body or the patterns. Picture: `pictures/42/shoulder.jpg` (made with the assets of before).
- **The dark streaks and the leg-length floor shadows came from the setting of the pictures, not from the person.** The pictures of ticket 40 were taken with the browser checks' 4 samples (`__toileFinalSamples = 4`); each sample is one direction of the shadow maps, so four of them show as four faint shadows: lines down the legs and streaks on the floor. With the app's 64 samples there are none, before this ticket and after. The mannequin showed them too. The live view has no shadow maps. No code changed for this. At the video's 24 samples the legs are clean too; the floor shadow has faint bands.

**A calmer arm pose: measured, not started.** The arms stand 40° from the body (`ARM_ANGLE`, one constant for the collision body, the placing of the sleeves and the person). At 20° the wrist moves 18.5 cm; the upper arm then comes about 1 to 2 cm inside the sides of the draped T-shirt and jackets at the armpit (their half width there is about 20 to 21 cm), so it cannot be done on the drawing only. It needs the arm's angle as a value of the collision body, a solver step that lowers the arms slowly after the drape (CPU and GPU alike), and the person posed to the same angle when the app runs.

**Sizes.** The first load: 3 198 177 bytes before, 3 198 190 after (limit 3 309 000); the person's files are not in it. The files of one body, not compressed: woman 1 020 842 bytes before, 1 026 659 after; man 973 473 before, 976 305 after. No new assets: all from the same CC0 data.

**Still ugly** (judged from `pictures/42/`; the change is small at full length).

- The faces: a wide, flat stare; thin brows that look drawn on; flat cheeks. The man's face is blotchy and his hairline a straight edge.
- The arms stand far out, stiff (above).
- Under garments the shoulders are square (above), and a tucked T-shirt puffs at the waist (the cloth).
- Arms and legs are thin, and their outlines still bend at the knee and elbow: that is the collision body's form.
- The arch under the crotch of the shorts.
- The skin has no depth of its own: no normal map, little shine.

**Checks.** `cargo fmt --check` and clippy pass; `cargo test --release -p toile-avatar` passes (the person's 148 bodies included: no covered skin outside the field, no folded triangle); app tests 644 of 644 (one test timed out once in each of two earlier runs, with other work on the machine); `npm run check` 0 errors; the person's browser checks 6 of 6. Not run: the other crates' tests (their code did not change), other browser checks, a real GPU, XL and plus bodies by eye.

## Result (items 4 to 6)

Pictures (final pictures at 64 samples; "before" is the state after items 1 to 3): `pictures/42/faces-before-after.jpg`, `full-before-after.jpg`, `sizes-face-hand.jpg` (S, XL and a plus body of each sex, live view).

**Done.**

- **Eyes.** Calmer shapes, the upper lid a little over the iris, no dark ring, a soft edge of color at the lower lid, a repainted iris and white, the eyeballs 0.7 mm deeper. The lids' rims keep their shade and are painted a little darker: without that the lower rim was a pale line.
- **Brows.** For her another brow card of the same CC0 data, fuller and straighter; his card is the same, shaped to a slight arch. Soft ends; nearer the skin.
- **Lashes and brows past the outline.** A thin dark card against a light background was a pale wisp. The cards are now blended by the alpha of what is drawn already (`ON_TOP` in `render/src/person.rs`), and a final picture's floor shade is drawn last, behind the figure. So in a final picture, and in a still without a background, nothing of them shows past the outline. It does **not** hold in the live view or in a quick picture with a background color: the background there is opaque, so they are blended as before. On the live view's grey they read as dark lashes; in a quick picture on white the tips are still pale. A fix there needs a mask of the figure.
- **Hairline.** Fine hairs and a gradual scalp color in place of the hard edge. The short cut's locks end inside the hairline, so the saw teeth are gone.
- **Skin and light on the person.** His nose and cheeks are even, with an even, soft stubble. A finer shine on forehead, nose and lips (in the texture). The person's shader wraps the light further and warms the edge of the shadow (`skin_light` in `person.wgsl`): a few more sums per pixel; the frame time was not measured.
- **Knees and knuckles.** The warm color is about half.

**Shorts: not done.** Two ways to close the arch between the thighs were built in `make-person` and both looked worse than the arch: ragged edges, a notch, dark creases or a slit, on one sex or the other, at some view. The shorts are as they were before these items. A narrow dark slit shows above his arch from the front, as before. A clean gusset probably needs its own triangles (a short piece built from the two inner edges), not a moved copy of the skin's.

**Light and floor: unchanged** (decided 2026-12-27). Two other key lights were tried in scratch builds only; nothing of them is in the code.

**Sizes.** The first load: 3 198 177 bytes before the ticket, 3 198 570 after (limit 3 309 000; the person's files are not in it). The files of one body, not compressed (with the default hair): woman 1 020 842 bytes before, 1 026 759 after; man 973 473 before, 984 373 after. No new assets: all from the same CC0 data.

**Still ugly** (judged from the pictures).

- The faces are calmer, but they still read as a mannequin: the two sexes share much of one face; the skin has little depth up close. A better head is a ticket of its own.
- A pale fleck of one or two pixels at the outer corner of her eyes, seen close.
- In a quick picture (not a final one), thin lash and brow tips past the outline of the face are pale.
- Seen close, the inner end of her brows has a straight, hard edge below it.
- The jaw, the ears and the hands show their triangles in outline, more in the live view (it draws fewer). Her chin is a narrow V and the jaw's corners are wide.
- The hairline is better but still drawn: a row of short strokes on him, a small fan of light strokes at her parting.
- The arch under the crotch of the shorts, and the slit above his.
- At full length the arms stand far out and look thin, and the shoulders under garments are square (another ticket; the collision body).

**Checks.** `cargo fmt --check` and clippy (`-D warnings`) pass; `cargo test --release -p toile-avatar -p toile-render` passes; `npm run check` 0 errors; app tests 644 of 644 (in the run before, two tests of `Drafting.test.ts` went over the 5 s limit; that file alone passes, 11 of 11; the app's code did not change); the person's browser checks 6 of 6; the size check passes. Not run: the other crates' tests (their code did not change), other browser checks, a real GPU.
