# 42: A person that looks good

**Why:** The user still finds the person ugly beside a professional garment tool's (2026-12-27).

**What to build, in this order:** (1) proportions and stance: a head that does not look small on wide shoulders, relaxed hands; (2) find where the square outer corner of the shoulder under garments comes from; (3) skin: no dark streaks down the legs, less flat and waxy; (4) close the small arch under the crotch of the person's shorts; (5) calmer faces; (6) a gentler light and floor in the final picture.

**Limits:** the collision body does not change, so garments drape as before. The first load stays within its limit. New assets are CC0 or made here. The person is always shown clothed, at least in the base shorts and top, in a neutral pose.

**Blocked by:** 40

**Status:** in progress (1 to 3 done; 4 to 6 open)

- [x] Hands at rest: fingers together and a little curled.
- [x] A head and a neck that fit the shoulders.
- [x] The source of the shoulder's square corner is known, with pictures.
- [x] The source of the streaks down the legs is known.
- [x] A little color variation at knees, elbows and knuckles.
- [ ] No arch under the crotch of the shorts.
- [ ] Faces: lids, gaze, lips, brows.
- [ ] Light and floor of the final picture.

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
