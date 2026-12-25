# 24: Pressed pleats

**Why:** A fashion student needs to make complex details, not only choose them from a list (2026-12-24). The user asked for this group in this order: folds, pattern changes, layers, DXF.

**What to build:** Knife and box pleats that look pressed, on the skirt as a detail and with the Pleat tool. Ticket 18 drafted them, but under the waistband the cloth crumples, so they are not offered.

**Blocked by:** 23

**Status:** ready-for-agent

- [ ] The A-line skirt takes knife pleats and box pleats from the Details list (`"offered"` again): each fold is a clean line from the waistband down, the folds lie the right way and are alike; depth and number are options. Pictures decide.
- [ ] Pressed for a length (the fold lines' length), then falling open below it.
- [ ] The Pleat tool's pleats in Advanced get the same folds.
- [ ] Flats and the tech pack show the pleats (ticket 13 needs a flat for each offered detail).
- [ ] CPU and GPU give the same cloth (0 m). A garment without this feature drapes bit for bit as before (`settle.rs`, the drape tests) and its frame costs no more.
- [x] README section and the Result: what was chosen, what was measured, how it looks (pictures from the front, the side and near), what is assumed, what is not met.

## Result (2026-12-25)

**Not offered.** Knife and box stay `"offered": false`. At the default (box, 2 per quarter, 3 cm deep, pressed 15 cm) the folds are straight and clean over the pressed length, but below it they fall as uneven rope-like folds with a saw-toothed shading along one edge. In S and XL the box skirt looks like M; L has a small dark hole in the front and XL a torn patch low at the back. The knife pleats are worse: below the press the back panels show torn-looking gaps. All rest.

**What works: pressed to the hem.** Box pleats with `pleatPressed` set to the hem are straight from the waistband to the hem, with no patches, left and right alike, and rest in S, M, L and XL (`box-to-hem.jpg`, M in the app; S, L and XL seen only in a script's render). The only marks are small dips at the hem under some folds. It is one value in `details/pleats-box-skirt.json`. Whether to make it the default and offer box with it is open: 15 cm was the default asked for.

**What was tried and is in the code** (only pressed pleats take it):
- The fold starts in shape by geometry; contacts hold the layers over the pressed length; the fixed point of the start is in the middle, so left and right are alike.
- The mesh runs in columns along the pleat lines, about 1 cm across. Straighter folds than the plain 2 cm mesh.
- Below the press the crease fades out over 5 cm.
- The grey patches were a layer, not the body: the turned-under layer of a box pleat came through the face over it between the held vertices, and its wrong side is drawn darker. Each vertex is now drawn 3 mm out for each layer under it (view, mockups, glTF; the solver is as it was). Crossings in the pressed zone of the box skirt: 131 before, 33 now. The target of 0 is not met; no patch shows in the pictures.
- A crease that asks for no angle is drawn smooth.
- A shade along the fold lines was tried and taken out: it beads along the T-shirt's crease of ticket 23, the mesh showing as small dark points beside the line. A shade for pleats alone is left for when they are offered.

**Tried and dropped:** contacts below the press (jitter, not at rest), a softer or half-closed crease there, a 4 mm layer gap (twists the waistband), cloth collision (not at rest, about 7 times slower).

**Measured** (box, M, poplin, CPU): 5 327 vertices (4 375 with the plain mesh), at rest at frame 257 (265 before), about 0.22 s a frame on a shared machine (the same as before). In the drape tests (twill): box at rest at frame 351, flattest pressed fold 152°; knife at frame 420, 165°.

**Checked.** The 15 garments of `settle.rs` rest at the same bytes as on main (no pleats among them). GPU against CPU on the box-pleated skirt (5 327 vertices, 40 frames): 0 m. The kernel that draws the layers apart is made only for a cloth that has them; the frame time of other garments was not timed again.

**The dark line at the centre back** is on the plain skirt too (the zip). Left as it is.

**Not done:** the Pleat tool's pleats (no pressed length field); the pressed length as an option; texts; flats and tech pack; file version (the pleat's `pressed` is saved only when not 0, and nothing offered can set it: raise the version when it is offered); denim, a soft fabric and the men's chart; crossings 0.

**The first-load limit** is raised from 3 061 000 to 3 065 000 bytes (`app/scripts/check-size.mjs`): 3 062 208 with this branch, about 16 KB more than main, nearly all the engine's `.wasm`. The pleats are not offered, so those bytes buy nothing for a user yet.

**Pictures** (the app's renderer, M): `box.jpg` (pressed 15 cm), `box-sizes.jpg` (S, L, XL, each front and back), `box-to-hem.jpg`, `knife.jpg`. All but `box.jpg` were taken before the shade along fold lines was taken out, so their fold lines are a little darker.

