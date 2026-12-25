# 24: Pressed pleats

**Why:** A fashion student needs to make complex details, not only choose them from a list (2026-12-24). The user asked for this group in this order: folds, pattern changes, layers, DXF.

**What to build:** Knife and box pleats that look pressed, on the skirt as a detail and with the Pleat tool. Ticket 18 drafted them, but under the waistband the cloth crumples, so they are not offered.

**Blocked by:** 23

**Status:** ready-for-agent

- [ ] The A-line skirt takes knife pleats and box pleats from the Details list (`"offered"` again): each fold is a clean line from the waistband down, the folds lie the right way and are alike; depth and number are options. Pictures decide.
- [ ] Pressed for a length (the fold lines' length), then falling open below it.
- [ ] The Pleat tool's pleats in Advanced get the same folds.
- [x] Flats and the tech pack show the pleats (ticket 13 needs a flat for each offered detail).
- [ ] CPU and GPU give the same cloth (0 m). A garment without this feature drapes bit for bit as before (`settle.rs`, the drape tests) and its frame costs no more.
- [x] README section and the Result: what was chosen, what was measured, how it looks (pictures from the front, the side and near), what is assumed, what is not met.

## Result (2026-12-25)

**Box pleats pressed to the hem are offered** on the A-line skirt: 2 a quarter, 2 to 3 cm deep, for a waist with a zip, with or without side slits and inseam pockets. The decision to press to the hem replaces "pressed for a length, then falling open": pressed 15 cm did not look right (the cloth below fell as uneven rope-like folds) and was removed with its code.

**Not met**
- **Knife pleats stay hidden.** Pressed to the hem they still leave a thin slit and a dent at the center front.
- **The number of pleats is not an option:** a detail file cannot repeat a splice.
- **Depths under 2 cm are not offered:** 1 and 1.5 cm gave long dark slits at the sides and holes at the hem.
- **Silk satin and cotton jersey do not hold:** the waistband folds down (satin at the front, jersey at one side) under the weight of the pleats. The plain skirts in them are fine. The list says so at the choice and in the design panel, and asks for a firmer fabric; the choice is not taken away.
- **Not with patch pockets** (5 386 vertices, not at rest after 1 500 frames, a seam 3.3 mm open) **or a hem ruffle** (the folds tear the drape above the ruffle). Each takes the other out of the list.
- **With side slits** a slit can stand a little open near the hem and show the inside of the skirt.
- **The Pleat tool is as it was** (folded at the top only). A pressed pleat's fold lines must cross their whole piece; a pleat on any edge of any piece without the added cloth does not promise that.
- **Thick fabrics (ticket 36):** leather and quilted cloth hold the pleats (looked at in the 3D view and in final pictures, M). A pleated quilt has no puffed outline in final pictures: a puffed layer under would come through the one above; the puff's light and its seams stay. Faux leather and wool coating were not tried with pleats.
- **How it reads:** clear on poplin and khaki; denim and dark crepe show each fold as a thin dark line, quieter than on light cloth.
- **A small notch** can show on one fold near the center back, a few cm above the hem, where a fold line kinks.
- **The waistband's corners** stick out a little at the side seams of the pleated skirt.
- **Thin specks of light** can show along the seams in the 3D view, seen at an angle, at the waist most. The plain skirt has them too (the seam gap is 0.5 mm plain, under 1 mm pleated); final pictures cover the seams.
- **Lumps at the sides below the hip:** the avatar's hands hang against the skirt there and push it. The plain skirt has them too, smaller.
- **A design graded by hand** takes no tech pack (the rule of ticket 33); its PDF and DXF have the fold lines.
- **A horizontal cut through pressed pleats is refused** ("The cut line goes through a dart or a pleat").

**What was changed**
- The grey notches at the hem were the turned-under layer showing: the layers end a little apart at the hem, so a vertex on the outline had no contact and was not drawn under. It now counts a layer that ends within 5 mm.
- `pressed` of a pleat is a flag (file version 25, after tickets 26 and 36; older files open the same).
- `onlyWith` and `notWith` in a detail file, one rule for the lists, the commands and a file that opens: an elastic waist, a hem ruffle or a patch pocket put on a pleated skirt takes the box pleats off in the same undo step.
- The flats close the pressed pleats (waist and hem as sewn) and draw each fold.
- The new rest rule of ticket 19 is in: the pleated skirts rest with it.
- After a review of the code: a pin never doubles a vertex; the mesh columns follow the edge length; a pressed pleat has no length field and a fold line cannot run off its piece; a kept drape is drawn with its layers apart; the GPU kernel of the lifts is made once for a device; dead conditions of the 15 cm press removed.
- A skirt dragged round kept its lifts pointing the old way; they now turn with their vertices.
- Final pictures (ticket 32): the hem lip made tabs at the foot of each fold (the lip of a layer that lies under) and the slots between layers were black (in both shadow maps). Pressed pieces now get no lip on under layers, and the light the cloth beside throws back.
- **Depth at a fold:** the 3D view has a soft narrow shade (7 mm to each side) along the pattern where each visible fold lands on the layer beneath, darker on dark cloth. A shade per vertex was tried first and dropped: a mesh edge is wider than the line, and the triangles showed as beads. Final pictures do not have it: their shadow maps give the folds their depth. The T-shirt's crease of ticket 23 has none.

**Measured** (box, poplin, CPU): 3 279 vertices at 35 cm, 5 327 at the default M, 8 397 at 90 cm; all rest (252 to 504 frames), seams under 1 mm, in M at 2, 2.5 and 3 cm, S and XL at 2 and 3 cm, and in twill, denim and crepe S to XL. In the app (software GPU) M rests at 265 frames. With the Finer cloth of the final pictures (10 mm, 20 608 vertices) every fold edge stays folded (166° or more) in poplin and denim. S and XL graded by hand (ticket 33) rest with their folds closed on the M mannequin.

**Pictures:** `box.jpg` (final pictures, person, WebGL2; rows poplin, khaki, denim: front, back, near), `live.jpg` (the 3D view, khaki: front and turned), `flats.jpg` (the plain and the pleated flat). S, XL and crepe were looked at and are not kept here.

**The first-load limit:** with main up to ticket 36 the first load is 3 223 658 bytes after gzip (3 197 106 before this ticket), most of the difference in the engine's `.wasm`. `LIMIT` in `app/scripts/check-size.mjs` is 3 239 000: the size and about 15 000 more.

**Checks** (on the branch with main and tickets 26 and 32): `cargo fmt --check` and clippy (workspace, all targets, `-D warnings`) clean; `cargo test --release` of engine, mesher, web and render 701 passed; `toile-sim` `fold`, `pressed` and `skirts` pass; `npm run check` 0 errors; `npm test` 618 of 619 on a loaded machine (one `Drafting` test ran past 5 s; its file passes alone, 10 of 10); build, `check:size`; browser checks "Box pleats" and "v2 ticket 32" pass. GPU against CPU on the pleated M skirt: 0 vertices differ at frames 5, 40 and 60. Run before the merges of this round: the whole `toile-sim` suite (all passed but the combination test, which led to `notWith`; `yoke` run on its own) before ticket 30; after ticket 30, `settle.rs` numbers, 15 garments, the same bytes as main. The frame time was not timed again (the 3D view draws a pleated piece once more for its shade), so the CPU/GPU box above stays unticked.
