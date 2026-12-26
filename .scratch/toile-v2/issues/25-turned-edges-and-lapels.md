# 25: Turned edges and lapels

**Why:** A fashion student needs to make complex details, not only choose them from a list (2026-12-24). The user asked for this group in this order: folds, pattern changes, layers, DXF.

**What to build:** Edges that turn back: a cuffed hem (gấu lật), a turned facing, and a lapel (ve áo) that rolls from the button to the neck.

**Blocked by:** 23

**Status:** ready-for-agent

- [x] **Turned hem** as a detail for the sleeve and the skirt: height as an option; it lies on the garment, outside.
- [ ] **A camp collar with a small lapel** on the shirt (the first lapel): the front rolls open along the roll line, the facing shows its right side. It reads as that collar from the front, the side and the back.
- [x] A seam can have a fold angle too (a facing turned to the inside at a neckline).
- [x] Reuse of ticket 21's way (a stiffened piece held round the neck and laid on the garment) where it fits: say what was chosen for the lapel and why.
- [x] Flats for the new details.
- [x] CPU and GPU give the same cloth (0 m). A garment without this feature drapes bit for bit as before (`settle.rs`, the drape tests) and its frame costs no more.
- [ ] UI text in both languages (new terms in `design-system/project/01-writing.md`); touch, Pencil, mouse and keyboard; every drag has a number field; each change is one undo step; axe passes.
- [x] README section and the Result: what was chosen, what was measured, how it looks (pictures from the front, the side and near), what is assumed, what is not met.

## Result (2026-12-26)

**Built:** a turned hem for a short sleeve (2 to 4 cm) and for the A-line skirt (3 to 7 cm), and a fold angle on a seam (file version 29 after the merge with ticket 34). README: "Turned edges".

**Not built: the lapel.** A camp collar with lapels and a facing piece was built (commits c0437b7 and 84082be) and taken out after a third round. From the front it read as a camp collar, and at S and XL also from behind. At M, the default size, the back did not: the collar's outer edge had a point at the center back and the cloth under it was crumpled on the right, and two hours of work did not make it as good as S. The cause of the crumpling is the shirt's own drape (the plain shirt creases there too, less), not the collar's laying, which was mended (no point of the fall under the cloth, left and right within 8 mm, at S to XL on both bodies). A student should not be offered a collar that looks wrong at the default size.

**What was learned for a later try.** The lapel itself works as cloth: the front folded along a straight roll line, started folded with contacts. The collar cannot be sewn over the top of the lapel in the drape (contacts act between a piece and itself only), so it was laid on the finished garment by rows from that line (not ticket 21's columns). A next try needs contacts between two pieces, or a smoother drape of the shirt's upper back first.

**Measured** (release, CPU; `tests/turned.rs`): turned sleeve (T-shirt S and M, dress M) and skirt (M, XL): at rest at frame 186 to 234, seams closed, nothing through. GPU against CPU 0 m (turned sleeve on the shirt and the T-shirt, turned skirt; in the browser). Shirt, T-shirt, skirt, dress and a Peter Pan shirt without the new features: the same positions bit for bit as before the ticket. The finer cloth of a final picture keeps a turned skirt hem and a turned sleeve where they are (`the_finer_cloth_keeps_a_turned_hem`).

**After the merge** with ticket 34: 1 056 Rust tests (10 ignored) and 641 app tests pass; browser checks of tickets 25 and 34 and "Export mockup" pass; a T-shirt and a skirt rest bit for bit as on main after 90 frames; first load 3 293 979 bytes after gzip (limit 3 309 000).

**Faults found after release, fixed** (release, CPU).
- The finer cloth of a final picture could crumple a turned skirt (size M on ticket 38's legs: 1 % of the vertices went more than 206 mm). Cause: the front is cut on the fold, so its fold line comes in two halves 1 mm apart at the center front, and the mesh edge between them was an ordinary bending edge folded flat, far stiffer than the cloth round it. It is creased now (it is no line of its own in the drawing, so the two sides keep their own normals). The firm contacts that the finer cloth had for a turned hem did not mend this, they only moved it; they are taken out, and it has the drape's soft contacts.
- With the cloth collision on (off by default), a turned sleeve left its underarm seam open: 20 mm on S, 34 mm on M, 75 mm on XL (T-shirt, 200 frames). Cause: the collision judged neighbours by the flat pattern, so the turned part and what it lies on pushed each other apart where the seam closes. It judges by the folded place now (`ClothSetup::lies`), with the seams' own lines where they are in the pattern.

Measured after the fixes on the turned skirt and the turned sleeve (T-shirt, dress), sizes S, M, XL and a made-to-measure plus body, the drape and then 120 frames of the finer cloth. Seams after the drape at most 2.5 mm open.

| Cloth collision | Largest step in the first 5 frames (skirt / T-shirt / dress) | 99 % of vertices within (skirt / T-shirt / dress) |
|---|---|---|
| off | 4 / 10 / 11 mm | 14 / 23 / 24 mm |
| on | 7 / 14 / 11 mm | 11 / 24 / 75 mm |

The 75 mm is the dress of size M alone (S 15, XL 35, plus 14): its whole skirt, which has no turned part, swings forward when the finer cloth takes over, without crumpling (the same with the finer cloth's collision off). With the sleeve collided as before this fix it moved 12 mm; why the sleeve changes where the skirt comes to rest is not known.

A T-shirt, a skirt and a dress without a turned hem are bit for bit as before (drape and finer cloth, collision on and off). Final picture of the M skirt (on ticket 38's branch): it keeps its shape, the hem is even.

**Pictures** (`.scratch/toile-v2/pictures/25/`, final quality, WebGL2): `turned-sleeve-skirt.jpg` (front, side, back).

**How it looks.** The hems read as turned hems. An earlier picture of the skirt had a small step at the side seam at hip height (a catch of the seam). The pictures of the current build do not have it, with a turned hem or without.

**Assumed:** every measure of the two details (no pattern book was read for them); the hems stand 3 mm out per side so that they go round.

**Not met:**
- The lapel (above).
- Touch and Apple Pencil were not tried (the box stays unticked). Keyboard: the number fields only.
- A turned hem does not go with a lining, pleats, side slits or inseam pockets. A turned long sleeve, a turned hem on trousers or on the dress hem: not made.
- A facing turned in by its seam was measured on the T-shirt's front neck only.
