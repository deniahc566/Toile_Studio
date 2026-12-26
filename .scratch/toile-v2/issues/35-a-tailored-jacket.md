# 35: A tailored jacket

**Why:** The user wants Toile to come near Clo3D here too (2026-12-24: "still to be done"), for a fashion student and for pictures that sell.

**What to build:** The test of everything before it: a lined blazer (áo vest) with a notched lapel, a two-piece sleeve, welt or patch pockets, interfacing, one or two buttons; and a waistcoat (gi-lê) from the same block.

**Blocked by:** 23, 25, 26, 27, 30

**Status:** in progress: step 1 (the waistcoat) is built; step 2 (the jacket body and the lapel) is not started

- [ ] Drafted from a named method for women and men, S to XL, with sources and assumed values listed; a person who has sewn a jacket should check it.
- [ ] The lapel rolls, the collar lies on the neck, the shoulder keeps its form with a pad or interfacing, the sleeve hangs without a twist: pictures from four sides.
- [ ] Pattern PDF, flats, tech pack, lining and interfacing pieces.
- [ ] The first version may leave out what does not read well; it says so and is offered only if it reads as a jacket.
- [ ] CPU and GPU give the same cloth (0 m). Garments that do not use this drape bit for bit as before.
- [ ] README section and the Result: what was chosen, what was measured, how it looks (pictures from the front, the side and near), what is assumed, what is not met.

## Result, step 1: the waistcoat (2026-12-26)

Pictures in `.scratch/toile-v2/pictures/35/`: `women-S-M-XL.jpg`, `men-S-M-XL.jpg` (front, side, back; final pictures of the app without WebGPU), `outfit-over-shirt.jpg`, `lined-M.jpg`, `person-M.jpg` (women and men M on the person model), `flats-M.jpg`, `shirt-crease.jpg` (from the native drape: M, without the yoke, without sleeves, loose). No box above is ticked: each one is about the jacket too.

**Chosen.**
- A template `waistcoat`: V neck, deep armholes, five buttons, a point on each front, two welts, a back with a center seam in the lining fabric (polyester taffeta, the library's blue). Princess seams (bust dart turned into the seam) on women's charts, a plain front on men's; an option changes it.
- Drafted from the dress block of the other templates (Vietnamese drafting pages, read in a search summary only). **No published waistcoat method was found** (two searches in Vietnamese, one in English): every waistcoat value is assumed and marked so.
- New, for any template: `maleDefault` on a choice, `ownFabric` on a piece, `remakeFromPlacement` on a template (with the drape carried over from M, a man's XL never came to rest: the deep armhole stayed caught under the shoulder).
- Lining: a lining whose pattern fit fails is fitted again without the seams that disagree (`crates/sim/src/lie.rs`). Without this the two princess center fronts had no contacts and the lining came through most of the fronts. Only a lining that had no contacts before is changed; the skirt's and the dress's native drapes print the same numbers.
- The A-line skirt's flat drew its patch pocket 3 cm above its own dimension line when the flat moves points of the piece; fixed (this changes four skirt flats and their tech packs, no pattern and no drape).

**Measured.**
- Native drape, S, M and XL, women and men: at rest after 175 to 550 frames, seam gap 0.29 to 0.49 mm, nothing inside the body (nearest 1.72 to 1.91 mm).
- Seams match within 4 mm at S to XL, women and men.
- GPU and CPU: 0 m over 30 frames (unlined M).
- Browser, without WebGPU: M, men M and XL, and lined M at rest with seams under 1 mm open and nothing inside the body; tech pack and pattern PDF are made.
- Lined, points of the garment outside the lining, native: M 1 (on the back), S 4, XL 5 (the test of M allows 3). At S one lining seam is 1.02 mm open (limit 1 mm).

**Checks** (after merging ticket 25 as it is on main): `toile-sim` all files in release (before the merge, which changes one browser check only); engine 567 tests (1 ignored), web; app 641 tests and svelte-check; clippy and fmt; first load 3 301 529 bytes (limit 3 309 000); browser checks `ticket 03`, `39`, `12`, `34`, `06`, `07`, `13`, `27`, `35`. Two did not pass the first time: the touch layout check of ticket 03 passed on a second run (the first ran under load), and `Seam allowance (ticket 07)` fails here with and without this work (a build of the base commit fails the same way). `check:all` was not run.

**How it looks.** It reads as a waistcoat from front, side and back at S, M and XL on both bodies, also on the person model. Over the shirt it is wearable and reads well from front and back. Beside a professional 3D garment tool it is not yet as good: the edges are thin paper edges (no facing, no roll), the welts are small flat strips that are hard to see, the armhole stands off the body with a dark gap in the side view, the back has soft wrinkles at the waist and the hem flares a little at the sides, one button of the shirt shows through between the waistcoat's buttons, and the lined front pulls in small folds at the buttons.

**Assumed.** Every waistcoat value (armhole drop, shoulder, neck, waist and hem, welts, points, buttons); light interfacing on fronts and back, medium on welts.

**Not met, and limits.**
- No lapel, no collar, no jacket: step 2.
- The welts have no pocket bag; the fronts have no facing; no adjuster strap on the back.
- The tech pack and the pattern give no facing piece and no order of work.
- Lining at S and XL was measured natively only and is over the limits above; not looked at in the app. Lined men's sizes were not tried.
- The lined waistcoat was not compared GPU against CPU.
- Outfit: looked at for women M only.
- A person who has sewn a waistcoat has not checked the draft. Not tried on an iPad, in Safari, by Pencil or by keyboard only. The Vietnamese words need the user's review.

**The shirt's crease at the upper back (looked at, not fixed).** It is in the plain shirt itself and shows in the native drape: at M a fold across one shoulder blade to the armhole. Without sleeves it is not there, so it comes with the sleeve. Which side gets it differs from size to size (S has a strong one on the other side), so it is a buckle whose side is chance, not a wrong piece. A looser fit is much worse. The likely cause is back cloth pressed together between the armholes when the sleeves are sewn; this is not proven. No small fix was found, and nothing of the shirt was changed.
