# 25: Turned edges and lapels

**Why:** A fashion student needs to make complex details, not only choose them from a list (2026-12-24). The user asked for this group in this order: folds, pattern changes, layers, DXF.

**What to build:** Edges that turn back: a cuffed hem (gấu lật), a turned facing, and a lapel (ve áo) that rolls from the button to the neck.

**Blocked by:** 23

**Status:** ready-for-agent

- [x] **Turned hem** as a detail for the sleeve and the skirt: height as an option; it lies on the garment, outside.
- [x] **A camp collar with a small lapel** on the shirt (the first lapel): the front rolls open along the roll line, the facing shows its right side. It reads as that collar from the front, the side and the back.
- [x] A seam can have a fold angle too (a facing turned to the inside at a neckline).
- [x] Reuse of ticket 21's way (a stiffened piece held round the neck and laid on the garment) where it fits: say what was chosen for the lapel and why.
- [x] Flats for the new details.
- [x] CPU and GPU give the same cloth (0 m). A garment without this feature drapes bit for bit as before (`settle.rs`, the drape tests) and its frame costs no more.
- [ ] UI text in both languages (new terms in `design-system/project/01-writing.md`); touch, Pencil, mouse and keyboard; every drag has a number field; each change is one undo step; axe passes.
- [x] README section and the Result: what was chosen, what was measured, how it looks (pictures from the front, the side and near), what is assumed, what is not met.

## Result (2026-12-26)

**Built:** turned hem for a short sleeve (2 to 4 cm) and for the A-line skirt (3 to 7 cm); a fold angle on a seam (file version 26); the camp collar with lapels on the shirt, with a lapel facing as a pattern piece. README: "Turned edges and lapels".

**The lapel and the collar, and what was taken from ticket 21.** The lapel is the front itself, folded along a straight line from the break point to the neckline, started folded with contacts (ticket 23): cloth of the drape, so it follows the fabric and the body. The collar uses ticket 21's flat piece, laid after the drape, but not its way of laying: a real camp collar is sewn on over the top of the lapel to the notch, and that part cannot be sewn in the drape (the lapel there is folded on the front, and contacts act between a piece and itself only). So the collar is laid on the finished garment: rows walk out from its neck line (the sewn edge, then on along the top of the lapel) over the cloth, the two sides mirrored (`worn.lies`).

**The facing** is cut in the shell fabric, one for each front, and is in the pattern, PDF, DXF and tech pack. It is not placed in 3D (a second layer over the lapel would need contacts between pieces); the lapel is drawn with the right side of the cloth (`Surface::faced`), so a print is not faded there.

**Measured** (release, CPU; `tests/turned.rs`): all at rest; camp collar S, M, XL: 2 328 to 2 632 vertices, seams 0.49 to 0.72 mm, rest at frame 180 to 300. Turned sleeve (T-shirt S and M, dress M) and skirt (M, XL): seams closed, nothing through, rest at frame 186 to 234. GPU against CPU 0 m (camp shirt, turned sleeve, turned skirt; in the browser). Shirt, T-shirt, skirt, dress and a Peter Pan shirt without the new features: the same positions bit for bit as before the ticket after 90 frames (measured before the second round; it changed no solver code). The finer cloth of a final picture: with the soft contacts a turned skirt hem crumpled (1 % of the vertices went more than 260 mm from the drape), with firm ones 22 mm (`the_finer_cloth_keeps_a_turned_hem`). First load: 3 242 981 bytes after gzip.

**Pictures** (`.scratch/toile-v2/pictures/25/`, final quality, WebGL2): `camp-collar-front-back.jpg` (M white, S, XL: front above, back below), `camp-collar-m.jpg` (M: front, side, back), `camp-collar-print.jpg`, `turned-sleeve-skirt.jpg` (front, side, back).

**How it looks, honestly.** The hems read as turned hems. From the front the camp collar reads as one: lapels, a notch, collar ends on the shoulders. Its ends stop at the front of the shoulder and point sideways; a real one often comes further down beside the lapel. From the back, S and XL show a smooth collar; **M does not**: the middle shows and the sides go unevenly into the shoulder (worse with the finer cloth than without). The collar lies flat with no stand.

**Assumed:** every measure of the three details (no pattern book was read for them); the sleeve and skirt hems stand 3 mm out per side so that they go round.

**Not met:**
- The back of the camp collar at size M (above).
- Touch and Apple Pencil were not tried (the box stays unticked). Keyboard: the number fields only.
- The facing is not in 3D and has no drawing on the flats.
- A turned hem does not go with pleats, side slits or inseam pockets. A turned long sleeve, a turned hem on trousers or on the dress hem: not made.
- A facing turned in by its seam was measured on the T-shirt's front neck only.
