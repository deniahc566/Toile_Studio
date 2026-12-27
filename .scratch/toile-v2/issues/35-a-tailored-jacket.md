# 35: A tailored jacket

**Why:** The user wants Toile to come near Clo3D here too (2026-12-24: "still to be done"), for a fashion student and for pictures that sell.

**What to build:** The test of everything before it: a lined blazer (áo vest) with a notched lapel, a two-piece sleeve, welt or patch pockets, interfacing, one or two buttons; and a waistcoat (gi-lê) from the same block.

**Blocked by:** 23, 25, 26, 27, 30

**Status:** in progress: step 1 (the waistcoat) and step 2, stage A (a collarless jacket) are built; stage B (the lapel and the collar) is built

- [ ] Drafted from a named method for women and men, S to XL, with sources and assumed values listed; a person who has sewn a jacket should check it.
- [ ] The lapel rolls, the collar lies on the neck, the shoulder keeps its form with a pad or interfacing, the sleeve hangs without a twist: pictures from four sides.
- [ ] Pattern PDF, flats, tech pack, lining and interfacing pieces.
- [ ] The first version may leave out what does not read well; it says so and is offered only if it reads as a jacket.
- [ ] CPU and GPU give the same cloth (0 m). Garments that do not use this drape bit for bit as before.
- [ ] README section and the Result: what was chosen, what was measured, how it looks (pictures from the front, the side and near), what is assumed, what is not met.

## Result, step 1: the waistcoat (2026-12-26, after the first review)

Pictures in `.scratch/toile-v2/pictures/35/`: `women-S-M-XL.jpg`, `men-S-M-XL.jpg` (front, side, back; final pictures of the app without WebGPU), `person-M.jpg` (women and men M on the person model), `outfit-over-shirt.jpg` (women M), `flats-M.jpg`, `shirt-crease.jpg` (from the native drape: M, without the yoke, without sleeves, loose). No box above is ticked: each one is about the jacket too.

**Chosen.**
- A template `waistcoat`: V neck, deep armholes, five buttons, a point on each front, two welts, a back with a center seam in the lining fabric (polyester taffeta, the library's blue). Princess seams (bust dart turned into the seam) on women's charts, a plain front on men's; an option changes it.
- Drafted from the dress block of the other templates (Vietnamese drafting pages, read in a search summary only). **No published waistcoat method was found** (two searches in Vietnamese, one in English): every waistcoat value is assumed and marked so.
- The side seam at the hem goes only a fifth of the way from the waist out to the hip. The first build went almost all the way, and the cloth stood out as two wings below the waist.
- **A waistcoat takes no lining.** "Add lining" is off in the More menu and says why. With one, men's XL had 9 points of the garment outside the lining (mostly where the fronts lap; the limit is 3), one seam at women's S rested 1.04 mm open (limit 1 mm), and a blue corner showed at the lowest button at M.
- New, for any template: `maleDefault` on a choice, `ownFabric` on a piece, `remakeFromPlacement` on a template (with the drape carried over from M, a man's XL never came to rest: the deep armhole stayed caught under the shoulder).
- Under another garment (any outfit): the inner garment's buttons and zippers are not drawn where the outer one covers them, and its cloth stays drawn where the outer cloth stands more than 12 mm off. In the live view the trims go once the cloth is at rest.
- The A-line skirt's flat drew its patch pocket 3 cm above its own dimension line when the flat moves points of the piece; fixed (this changes four skirt flats and their tech packs, no pattern and no drape).

**Measured.**
- Native drape, S, M and XL, women and men: seam gap 0.25 to 0.50 mm, nothing inside the body, all at rest.
- At the side, from 8 cm above the waist to 4.5 cm below it, the cloth stands 0.7 to 2.3 cm off the body in all six drapes (first build, women's S: up to 4.2 cm, 2 cm below the waist).
- Seams match within 4 mm at S to XL, women and men.
- GPU and CPU: 0 m over 30 frames (M).
- Browser, without WebGPU: M, men M and XL at rest with seams under 1 mm open and nothing inside the body; tech pack and pattern PDF are made.

**The pinch in the men's back** (center back, between the shoulder blades): the draft has no corner there (the center back is straight to the armhole depth and leaves it on a tangent), so it was a fold of that drape. With the new side seam the drape does not have it (S, M, XL and the person model looked at). The draft's center back was not changed.

**Checks** (after the review): clippy and fmt; engine 568 tests (1 ignored), web 68; `toile-sim` unit, `waistcoat`, `outfit` and `lining` in release (its other files were run before the review and their code did not change); app svelte-check and 641 tests (with a 60 s test timeout: the machine was loaded); build; first load within 3 309 000 bytes (4 426 left after the second review); browser checks `ticket 03`, `12`, `13`, `27`, `34`, `35`, `39` pass. `v2 ticket 07` passes but for `Seam allowance (ticket 07)` ("at 100 %, top: the line covers 100 %"), and `v2 ticket 17` but for its WebGPU pixel check of the placed buttons ("webgpu placed: 0 buttons"); both fail the same way on a build of the base commit on this machine, so they are not from this work and not from its load alone. After the second review: engine 568, web 68, app 642, `ticket 06`, `34` and `35` pass. `check:all` was not run.

**How it looks.** It reads as a waistcoat from front, side and back at S, M and XL on both bodies, also on the person model, and the outline goes on smoothly below the waist. Over the shirt it is wearable: no shirt button shows through, and the armhole no longer shows the skin. Beside a professional 3D garment tool it is not yet as good: the edges are thin paper edges (no facing, no roll), the welts are small flat strips that are hard to see, the armhole stands off the shoulder (from the side one sees the inside of the cloth), the back has soft wrinkles, and under the waistcoat the shirt stands out at the hips just below the hem.

**Assumed.** Every waistcoat value (armhole drop, shoulder, neck, waist and hem, the side seam's fifth, welts, points, buttons); light interfacing on fronts and back, medium on welts; 12 mm as the distance from which covered inner cloth stays drawn.

**Not met, and limits.**
- No lapel, no collar, no jacket: step 2.
- No lining (see above); the ticket asks for one.
- The welts have no pocket bag; the fronts have no facing; no adjuster strap on the back.
- The tech pack and the pattern give no facing piece and no order of work.
- Outfit: looked at for women M only.
- A person who has sewn a waistcoat has not checked the draft. Not tried on an iPad, in Safari, by Pencil or by keyboard only. The Vietnamese words need the user's review.

**The shirt's crease at the upper back (looked at here, fixed in ticket 39).** It is in the plain shirt itself and shows in the native drape: at M a fold across one shoulder blade to the armhole. Without sleeves it is not there, so it comes with the sleeve. Which side gets it differs from size to size (S has a strong one on the other side), so it is a buckle whose side is chance, not a wrong piece. A looser fit is much worse. The likely cause is back cloth pressed together between the armholes when the sleeves are sewn; this is not proven. No small fix was found, and nothing of the shirt was changed.

## Result, step 2, stage A: the collarless jacket (2026-12-26)

Pictures in `.scratch/toile-v2/pictures/35/`: `jacket-women-S-M-XL.jpg`, `jacket-men-S-M-XL.jpg` (front, one side, back; final pictures of the app without WebGPU), `jacket-person-M.jpg`, `jacket-flats-M.jpg`. No box above is ticked: each one is about the lapel too.

**Chosen.**
- A template `jacket`, named **Collarless jacket**: V neck, two buttons, two welts, center back seam, princess seams (women) or a plain front (men), a two-piece sleeve, hip length (18 cm below the waist), wool suiting, light interfacing.
- The sleeve: the armhole's one-piece sleeve cut into a top and an under sleeve at 0.6 of the half width, front and back. No published jacket or two-piece sleeve method was found (two searches): the values are assumed and marked so; the cap's diagonal and the waist, hip and back lengths keep their sources.
- The finer cloth of a final picture starts again with soft seams if it blows up (women's XL did). The built-in JSON loses its white space at build time (about 4 kB of first load).

**Measured.**
- Native drape, S, M and XL, women and men: all at rest (frames 174 to 229), seams 0.41 to 0.48 mm open, nothing inside the body.
- Seams: the straight ones match within 4 mm; each part of the cap is 7 mm shorter to 25 mm longer than its part of the armhole, S to XL.
- GPU and CPU: 0 m over 30 frames (women M). The solvers did not change, and no other template's numbers changed.
- First load after the merge with ticket 38: 3 199 219 bytes after gzip (limit 3 309 000, 109 781 left). The merge had put it 1 901 over; the Cyrillic fonts, which no text of Toile needs, left the first load (about 112 500 bytes). The panel "How it is drafted" and its notes are a chunk of their own now, which the service worker still keeps, so that does not change the count.

**How it looks.** It reads as a collarless jacket from the front, one side and the back at S, M and XL, on the mannequin and on the person model. The sleeves hang straight without a twist, and the other side (native drape) is the same. The shoulder is clean, but on men it ends in a small square corner, as a padded shoulder, and no pad is there. The back has soft diagonal folds from the armpits toward the middle of the waist, more than a tailored jacket on a form would have (see below). The women's XL has small folds at the armpit. The welts are thin and hard to see. The edges are thin (no facing), and at the neck one sees that the cloth has no thickness.

**The back (second round).** The first build had cross folds pooling at the back waist on women and a line across the back at the chest on men.
- Girths of the first build (draped, front or back half, women M, cm): the back's cloth is 48.0 at the bust on a body of 44.8, 42.8 at the waist on 36.0, 49.2 at the hem on 45.3. Men M: 50.2 on 47.6, 47.1 on 40.4, 50.5 on 47.2. The cloth keeps its length along the thread (0.999 to 1.000). So it is not tight at the waist or over the seat.
- The same body pieces without the sleeves drape calm, with the soft woven of a sleeved garment too; with the sleeves and the fabric's own stiffness it is much worse. The sleeves on the raised arms drag the back.
- A shorter sleeve (40 cm), a lower cap, a shallower armhole, a longer back above the waist and a turned sleeve placement did not take the folds away. A raised underarm and a straight center back did not either. The drape is sensitive to where it starts, so small differences between tries mean little. A vent was not tried (it needs new seams).
- Kept: the back 1.2 cm wider across, 1.5 cm wider down its side seam, the center back flared 1.5 cm at the hem (assumed). On the native drape, the mean angle between the back's cloth and the body from the waist to the bust went from 21 to 25 degrees to 19 on women, and at the waist from 25 to 27 to 24; on men it fell at the waist (22 to 26 degrees to 21 to 23) but rose from the waist to the bust (12 to 15), though the line across the chest is gone. The pictures show the change; this number only partly does.
- The front pieces are the same to 0.0001 mm in width, height and area (S, M, XL, women and men); the sleeve's pieces are 1 to 3 mm wider.
- **Still there:** the two diagonal folds from the armpits.

**Review fixes (same round).** The restart of a blown finer cloth never worked without WebGPU (the old cloth's end cleared the new one: the pictures showed the coarse cloth); fixed, and the browser check now sees it. A short body below the waist with a deep neck failed to draft (the second button went below zero); fixed, with a test of every slider's ends for the jacket and the waistcoat. The buttons are 8.5 cm apart, as the note now says.

**The blow-up itself (not fixed).** A closed seam spring at its full stiffness (4 600 N/m) on vertices of about 10 mg diverges in the CPU solver at the finer mesh's armpit. A fix to try in the solver: carry the seam's softening ramp over with the drape, or limit a seam spring's stiffness by its lighter vertex's mass over the substep squared. It would change other drapes, so it needs its own ticket.

**Not met (stage B and later).** No lapel, no collar, no facing, no lining, no shoulder pad, no vent, no elbow shaping, no sleeve buttons, no pocket bags, no patch pockets. Outfit (over a shirt) was not looked at. Not checked by a person who sews jackets; the Vietnamese words need the user's review. Not tried on an iPad or in Safari.


## Result, step 2, stage B: the lapel and the collar (2026-12-27)

The jacket is now a blazer: a notched lapel and a tailored collar, on a new option **Neckline** (Notched lapel, the default, or V neck without collar). The card says Blazer / Áo blazer. Pictures: `.scratch/toile-v2/pictures/35/jacket-lapel-M.jpg`.

**Chosen.**
- **Saved projects open unchanged.** File version 30: a jacket saved before the option gets `neckline: collarless`, so a change of its size or of an option does not give it a lapel. It keeps its stored pieces. If it is drafted again, it has the new side seam (less flare) and its light interfacing.
- The front folds along a straight roll line, from the first button to the neck (180 degrees, 4 mm between the layers). Contacts hold the lapel off the front.
- The fronts of the lapel jacket have **firm** interfacing (a tailored front has canvas). With light or medium the turned lapel chattered and some sizes did not come to rest. The collarless fronts stay light.
- A neckline with a lapel is at most 8 cm higher than the back waist depth. Higher, the lapel turned inside the jacket.
- **The collar's shape is set, not simulated.** It is one piece with a 2.8 cm stand and a 4.2 cm fall, held at the neck in the drape and then laid as a smooth surface from smoothed curves, on a mesh of its own (about 5 mm). It does not sag and the fabric does not change its fall. The card of the garment says this.
- The gorge is a seam of the pattern but is not sewn in the drape: sewn, it pulled the lapels up to the held collar and the jacket did not come to rest.
- Pattern pieces: top collar, under collar (two halves, bias), facing, lapel fronts. The facing and the under collar are not draped; the back of the lapel is drawn as a right side.
- The side seam takes 0.3 of the flare from the waist to the hip (before, all of it stood out as two triangles).
- The solvers did not change. The new mesh, the free gorge and the smooth lay act only on a tailored collar.
- The flat of the lapel jacket shows the lapels, the collar and the inside of the neck (a flat line can now have the fill "inside").
- A change of size can bring other pieces (a man's body takes the plain front): `setDesignSize` now takes their names, as `setDesignOption` does. Before, such pieces were named by their keys.

**Measured.**
- Native drape: women and men S, M, L and XL, three own bodies, both ends of the sliders, both front shapes: all at rest (frames 143 to 602), seams under 1 mm, nothing inside the body.
- The laid collar moves 1 to 4 mm between two lays while the cloth is nearly still; the app takes a quarter of each step, and no flicker showed in frames of the live view.

- GPU and CPU: 0 m over 30 frames (the blazer and the waistcoat). First load 3 226 631 of 3 309 000 bytes.

**How it looks.** On the person model at women M, men S and men M it reads as a blazer from the front, the side and the back.

**Checks.** fmt and clippy; Rust tests in release: engine 575 (1 ignored), web 68, mesher 28, and every `toile-sim` file (jacket 7, waistcoat 6, shirts 38, fold, pressed, outfit and the rest). The `toile-sim` files ran before the last changes to the flat, to the names of new pieces and to the cut count of the top collar; the engine, app and browser checks ran after them (the last engine test was added and run alone). App: svelte-check, 644 tests, build. Browser checks `ticket 35`, `21`, `25`, `13`, `03` pass. `check:all` was not run.

**Not met.**
- The edges of lapel and collar have no thickness and no topstitch.
- The collar's edge stands up to 6 mm off the shoulder; in the women's back view one end has a small notch at the shoulder seam. At men's M the edge has a small jog where one roll line meets the collar (men's S is clean).
- On a very small woman (bust 78) a fold of the shoulder comes through the collar on one side.
- No shoulder pad, no lining, no vent, a straight sleeve, pockets without a bag.
- The tech pack lists the seams that the drape knows: the seams of the facing and the under collar are not in its construction table.
- No published jacket method was read: all lapel and collar values are assumed. A person who sews has not checked the draft.

**Review fixes of stage B.**
- **The hem goes round the hips.** Before, women S, M and XL (fitted) had a hem 1.5 to 1.7 cm narrower than the hips, and a pear-shaped body 70/122 had 101 cm for 122. The jacket is now at least the hip girth plus 3 cm (fitted), 5 cm (regular) or 8 cm (loose), assumed, at hip level, or at its hem if it ends above the hips. Past hip level it keeps that line. The side seam still takes only 0.3 of the flare where that is wide enough. Tested for both charts S to XL, five own bodies, three fits, both front shapes and three lengths. On the pear body the hem does not ride or flare back; above the waist the cloth has folds, as the jacket's waist there is about 18 cm wider than the body's.
- **One proud vertex broke one side of the collar.** With the new hem, the drape of women M left a vertex 9 mm proud at one shoulder point, and the collar on that side lay 64 mm from its mirror image. The fall now steers by the body under it, and a face of the cloth that turns more than 60 degrees from the body takes the body's direction. All six chart drapes and the pear body: left and right within 8.4 mm, the fold line turns at most 15 degrees from one centimetre to the next, the edge stands at most 10.4 mm off the garment (tests, with limits 15 mm, 22 degrees, 15 mm).
- **One lay of the collar** (without WebGPU, median in the browser; the lay runs on the main thread every 20 steps): before 18.3 ms, and 85 ms with the CPU slowed 4 times; after 13.9 ms, and 38 ms slowed (11 and 32 ms in an earlier run without the last change; the machine was loaded, and single lays reached 37 ms, 70 ms slowed). Native: 10.4 ms before, 6.0 ms after. A lay now asks only the cloth near each point, in clusters.
- The tech pack's front neck drop goes to the break point of the lapels (before, 6 cm in every size). The collar's neck and gorge edges have the 1.2 cm allowance of the edges they are sewn to. Notches: the shoulder point on the collar, the break point on the lapel fronts and the facing. Every note of every template has its Vietnamese text (a test).
- Checks after the review fixes: fmt and clippy; Rust in release: engine lib 577 (1 ignored), web 68, mesher 28, sim unit 63, `jacket` 9, `shirts` 38; app svelte-check, 645 tests (with a 60 s test timeout: two timed out at 5 s on the loaded machine), build; first load 3 232 009 of 3 309 000 bytes; browser check `ticket 35` (5 passed). The other `toile-sim` files and browser checks were not run again.

**The shirt's collars** did not change. This way of laying (smooth sections along the sewn edge, on a finer mesh) could give the shirt collar a clean leaf too; it would need its own sections for a stand with a separate leaf, and it was not tried.
