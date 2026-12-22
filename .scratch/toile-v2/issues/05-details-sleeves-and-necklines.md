# 05: Details: sleeves and necklines that fit any template

**What to build:** The user adds details to a design from the Details list: necklines (round, V, boat, square) and sleeves (sleeveless, cap, short, three-quarter, long, puff). A detail fits where it goes:
- a sleeve is drafted from the armhole it goes into;
- a neckline cuts the front and back pieces and gets its own facing or band;
- the seams sew themselves.

The T-shirt's sleeves and neckline become details. Details are data in the template format (ticket 01), with attach points (neckline, armhole, hem, waist). A detail that does not fit a template is not offered for it. Drag-and-drop onto the 3D garment comes in ticket 08; here a tap in the list applies it.

**Blocked by:** 01

**Status:** done, to review (see Result)

- [x] The detail format (attach points, what the detail needs from the template, its options and formulas) is documented in the README and tested.
- [x] Each neckline and sleeve gives closed outlines and matching seams on the T-shirt at S–XL (native tests); the sleeve cap ease stays within the method's range.
- [x] Applying, changing and removing a detail is one undo step each; the 3D garment sews and rests (browser check for one neckline and one sleeve).
- [x] The recipe in the file keeps the details; fixture tests.
## Result

Branch of the agent worktree (2026-12-22), with the integration branch merged (it has tickets 02 and 16).

**What is built**
- The detail format (`"toile-detail"`, `crates/engine/details/*.json`, `crates/engine/src/template/detail.rs`): attach points in the template file, what a detail adds, `set` and `splice`, seams with planned ease. README: "Details: necklines and sleeves (v2 ticket 05)".
- Ten details: necklines round, V, boat, square; sleeves sleeveless, cap, short, three-quarter, long, puff. The T-shirt's sleeves and neckline are details (template version 2): the round neck has a rib band, the boat and square necks have facings.
- Recipe: `details`; commands `setDesignDetail`, `setDetailOption`, one undo step each. File version **17** (16 is ticket 02's): `ease` on a seam, `details` in a recipe; a T-shirt design of an older file opens detached, with its sleeve recorded as a detail.
- App: the Details tab of the library, the detail options in the toolbar's **More** menu (the toolbar wraps to a second row instead of scrolling sideways), the Design panel of the advanced editor.
- Seams list: a seam with planned ease shows "Eased" or "Stretched" and is flagged only outside the template's range.
- A remake gives a piece that the user did not move the template's new placement (before, it kept the old one): a neckband stays at the neck when the length changes, and a long sleeve goes down the arm. With the short sleeve's placement, a long sleeve never came to rest.
- A number field that only took the focus no longer writes its rounded value back (`ui/.../NumberField.svelte`).

**Numbers**
- Sleeve cap minus armhole, per seam (two seams a sleeve), women's and men's S–XL, all fits: 3.2–4.9 mm (range 0–7.5 mm); puff at 4 cm of ease: 19.6–20.9 mm.
- Native (`sized_bodies`, CPU reference): boat neck and long sleeves on women's M, V neck and long sleeves on men's M: at rest with the seams closed (under 0.5 mm), no vertex inside the body.
- Browser (SwiftShader), `ONLY="v2 ticket 05"`: boat neck at rest after 235 frames, seam gap max 0.48 mm; long sleeves after 235 frames, 0.49 mm; V neck after 205 frames, 0.47 mm; no vertex inside the body; GPU vs CPU reference after 40 frames: 0 m. The detail options and the design's options show in two toolbar rows at 1366 × 1024, 1180 × 820 and 1280 × 800.
- Also run and passed after the merge: the checks "ticket 03" (home, both languages and layouts), "Male body", "v2 ticket 01", "v2 ticket 02", "v2 ticket 09" (their counts now expect the T-shirt's six pieces). `npm run check:all` was not run.

**Not done / to know**
- The cloth after a change of detail is built again from the pieces' placement. It does not go on from the drape: that is ticket 04's. With ticket 04's `carry_state`, a long sleeve that follows the drape of a short one did not come to rest (seam gap 4 mm); 04 rebuilds when a placement changed, which these changes now do (also a change of the body length, with a neckband or facing).
- A long sleeve 70 cm on women's M (the arm is 59 cm) rests with a seam 4 mm open (native). The sleeve's placement is a cylinder around the upper arm; it does not follow the forearm.
- Rib bands are two pieces (front and back, sewn at both shoulders), one layer, with a free-edge allowance of the band width + 1 cm. The sleeveless armhole has no binding or facing. No notches.
- No detail for `hem` or `waist`: the format takes them, the T-shirt has no such attach point.
- The puff sleeve is a simple approximation (a wider cap and hem); no cuff or elastic.
- The Design panel shows the number options of details only. In the toolbar, detail options are only in More.
- No Vietnamese source was checked for the new terms (`design-system/project/01-writing.md`).

### Sources and assumed values

The pages on necklines, bands, facings and sleeve variants were not reached. Of the 24 values that the details set or compute, 23 are **assumed**; all new points, option ranges, option defaults, seam ease ranges and placements are assumed. A pattern maker should check them. The sleeve's cap height and diagonal stay in the T-shirt template with their ticket-01 sources.

- **neckline-round**: options (ranges and defaults assumed): `neckDepth` 5 to 14, default neck / 5 + 1.5; `bandWidth` 1 to 4, default 2. `frontNeckDepth` = `neckDepth` [thuvientrithuc (hạ cổ trước = 2/10 Vc + 0,5; here an option (assumed range))]; `bandRatio` = `0.85` [assumed (a rib band is cut 80 to 90 % of the neckline so that it lies flat)]; `bandFrontLength` = `bandRatio * front.neckline` [assumed (the band's half length: the front neckline, cut shorter)]; `bandBackLength` = `bandRatio * back.neckline` [assumed (the band's half length: the back neckline, cut shorter)]. 8 points, 8 assumed. Seam ease -0.25 * front.neckline to -0.05 * front.neckline cm [assumed (the band is stretched on: 5 to 25 % shorter than the neckline)].
- **neckline-v**: options (ranges and defaults assumed): `neckDepth` 6 to 25, default 13; `bandWidth` 1 to 4, default 2. `frontNeckDepth` = `neckDepth` [assumed (a V neck goes lower than a round one: 13 cm is a common depth)]; `bandRatio` = `0.85` [assumed (a rib band is cut 80 to 90 % of the neckline so that it lies flat)]; `bandFrontLength` = `bandRatio * front.neckline` [assumed (the band's half length: the front neckline, cut shorter)]; `bandBackLength` = `bandRatio * back.neckline` [assumed (the band's half length: the back neckline, cut shorter)]. 8 points, 8 assumed. Seam ease -0.25 * front.neckline to -0.05 * front.neckline cm [assumed (the band is stretched on: 5 to 25 % shorter than the neckline)].
- **neckline-boat**: options (ranges and defaults assumed): `neckHalfWidth` 9 to shoulder / 2 - 4, default shoulder / 2 * 0.62; `neckDepth` 1.5 to 7, default 3.5; `facingWidth` 3 to 7, default 4.5. `neckWidth` = `neckHalfWidth` [assumed (a boat neck is wider than the book's round neck (Vc/5 + 1.5))]; `frontNeckDepth` = `neckDepth` [assumed (an option)]; `backNeckDepth` = `neckDepth / 2` [assumed (the back neck is shallow)]; `facingShoulder` = `min(facingWidth, 0.7 * hypot(S.x - N.x, S.y - N.y))` [assumed (the facing runs along the shoulder, never more than 70 % of it)]. 3 points, 3 assumed.
- **neckline-square**: options (ranges and defaults assumed): `neckHalfWidth` neck / 5 + 0.5 to shoulder / 2 - 4, default neck / 5 + 2.5; `neckDepth` 4 to 18, default 9; `facingWidth` 3 to 7, default 4.5. `neckWidth` = `neckHalfWidth` [assumed (a square neck is wider than the book's round neck (Vc/5 + 1.5))]; `frontNeckDepth` = `neckDepth` [assumed (an option)]; `backNeckDepth` = `2` [assumed (the back neck is shallow)]; `facingShoulder` = `min(facingWidth, 0.7 * hypot(S.x - N.x, S.y - N.y))` [assumed (the facing runs along the shoulder, never more than 70 % of it)]. 5 points, 5 assumed.
- **sleeve-sleeveless**: options (ranges and defaults assumed): none. `shoulderHalf` = `shoulder / 2 - 2` [assumed (the shoulder is 2 cm narrower, so the armhole sits on the shoulder)]; `armholeScoop` = `1.5` [assumed (the armhole curves 1.5 cm in (a sleeve's armhole: 0.5 cm))]. 
- **sleeve-cap**: options (ranges and defaults assumed): `sleeveLength` capHeight + 1 to capHeight + 6, default capHeight + 3. `sleeveHemHalf` = `sleeveHalfWidth - 1` [assumed (a cap sleeve hugs the upper arm)]. 2 points, 2 assumed. Seam ease 0 to 0.75 cm [assumed (the cap is eased into the armhole: 0 to 7.5 mm a seam (0 to 15 mm a sleeve), as the ticket-01 method says)].
- **sleeve-short**: options (ranges and defaults assumed): `sleeveLength` bust / 10 + 6 to 30, default 18. `sleeveHemHalf` = `sleeveHalfWidth - 1.5` [assumed (a short sleeve narrows 1.5 cm at the hem)]. 2 points, 2 assumed. Seam ease 0 to 0.75 cm [assumed (the cap is eased into the armhole: 0 to 7.5 mm a seam (0 to 15 mm a sleeve), as the ticket-01 method says)].
- **sleeve-three-quarter**: options (ranges and defaults assumed): `sleeveLength` armLength * 0.55 to armLength * 0.85, default armLength * 0.7. `sleeveHemHalf` = `bust / 10 + 2` [assumed (between a short and a long sleeve)]. 2 points, 2 assumed. Seam ease 0 to 0.75 cm [assumed (the cap is eased into the armhole: 0 to 7.5 mm a seam (0 to 15 mm a sleeve), as the ticket-01 method says)].
- **sleeve-long**: options (ranges and defaults assumed): `sleeveLength` 40 to 70, default armLength. `sleeveHemHalf` = `bust / 10 + 1` [assumed (the cuff opening: Vn/10 + 1)]. 2 points, 2 assumed. Seam ease 0 to 0.75 cm [assumed (the cap is eased into the armhole: 0 to 7.5 mm a seam (0 to 15 mm a sleeve), as the ticket-01 method says)].
- **sleeve-puff**: options (ranges and defaults assumed): `sleeveLength` bust / 10 + 8 to 40, default 22; `puffEase` 2 to 8, default 4. `puffWidth` = `sleeveHalfWidth + puffEase * 0.5` [assumed (the cap is wider by about the ease; it is gathered into the armhole)]; `sleeveHemHalf` = `sleeveHalfWidth - 1.5 + puffEase * 0.5` [assumed (the hem is wider too: gathered into a cuff or an elastic)]. 4 points, 4 assumed. Seam ease puffEase * 0.35 to puffEase * 0.65 cm [assumed (a puff sleeve is gathered: about the ease the option asks for)].
