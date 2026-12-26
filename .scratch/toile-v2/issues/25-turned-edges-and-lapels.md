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

**Built:** turned hem for a short sleeve (2 to 4 cm) and for the A-line skirt (3 to 7 cm); a fold angle on a seam (file version 26); the camp collar with a small lapel on the shirt. README: "Turned edges and lapels".

**The lapel, and what was taken from ticket 21.** The collar is ticket 21's way: one flat piece (cut two, on the fold), held round the neck and laid on the draped garment. It needed one change: a collar that does not close at the front (`worn.open`, 0.35 of the neckline). The lapel is not held or laid by geometry: it is the front itself, folded along a straight line from the break point to the neckline, started folded with contacts (ticket 23). That is cloth in the drape, so it follows the fabric and the body, and it needed no new solver code.

**Measured** (release, CPU; `tests/turned.rs`): all at rest; seams 0.48 to 0.76 mm; creases 169 to 172°; no contact through its layer. Camp collar S, M, XL: 2 271 to 2 588 vertices, rest at frame 198 to 240. Turned sleeve (T-shirt S and M, dress M) and skirt (M, XL): rest at frame 186 to 234. Facing turned in by its seam: rest at frame 193, creases 152° on average, nothing through. GPU against CPU 0 m (camp shirt, turned sleeve, turned skirt; in the browser). Shirt, T-shirt, skirt, dress and a Peter Pan shirt without the new features: the same positions bit for bit as before the ticket after 90 frames. First load: 3 230 175 bytes after gzip.

**Pictures** (`.scratch/toile-v2/pictures/25/`, M, WebGL2, on the person): `camp-collar-shirt-m.jpg` (front, side, back), `camp-collar-shirt-m-near.jpg`, `turned-sleeve-m.jpg` and `turned-skirt-m.jpg` (front, side, near).

**How it looks, honestly.** The hems read as turned hems. The camp collar reads as an open collar with lapels from the front, and as a flat collar from the back and side. But: the collar is small, its front ends stop near the shoulders where a real one comes further down beside the lapel, so the notch is weak; on white cloth the lapel's edge is faint; small jags show on the lapel near the break point. S and XL were looked at only in plain software renders.

**Assumed:** every measure of the three details (no pattern book was read for them); the sleeve hem stands 3 mm and the skirt hem 3 mm out per side so that it goes round.

**Not met:**
- There is no facing pattern piece for the lapel: PDF, DXF and the tech pack have the front, the roll line and the collar, but no facing. The lapel shows the front's other face; on a print that face is drawn as the inside (faded), and final pictures shade it a little darker. So the camp collar box stays unticked.
- Touch and Apple Pencil were not tried (the box stays unticked). Keyboard: the number fields only.
- A turned long sleeve, a turned hem on trousers or on the dress hem: not made.
- A facing turned in by its seam was measured on the T-shirt's front neck only.
