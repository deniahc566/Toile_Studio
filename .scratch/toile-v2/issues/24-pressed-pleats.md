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
- **Silk satin does not hold:** the waistband folds down at the front under the weight of the pleats. The plain satin skirt is fine.
- **Not with patch pockets** (5 386 vertices, not at rest after 1 500 frames, a seam 3.3 mm open) **or a hem ruffle** (the folds tear the drape above the ruffle). Each takes the other out of the list.
- **An elastic waist chosen after the pleats:** the list still shows Box pleats as chosen, but the skirt is made without them (it rests; no creases). It should say so or clear the choice.
- **With side slits** a slit can stand a little open near the hem and show the inside of the skirt.
- **The Pleat tool is as it was** (folded at the top only). A pressed pleat's fold lines must cross their whole piece; a pleat on any edge of any piece without the added cloth does not promise that.
- **How it reads:** the folds are thin lines. Clear on a light fabric, faint on denim and crepe in dark colors. There is no shade along them (it beaded the T-shirt's crease of ticket 23).
- **A small notch** can show on one fold near the center back, a few cm above the hem, where a fold line kinks.
- **Lumps at the sides below the hip:** the avatar's hands hang against the skirt there and push it. The plain skirt has them too, smaller.

**What was changed**
- The grey notches at the hem were the turned-under layer showing: the layers end a little apart at the hem, so a vertex on the outline had no contact and was not drawn under. It now counts a layer that ends within 5 mm.
- `pressed` of a pleat is a flag (file version 25, after tickets 26 and 36; older files open the same).
- `onlyWith` in a detail file: the list has the box pleats only with a zip (an elastic waist takes none).
- `notWith` in a detail file: the two details above.
- The flats close the pressed pleats (waist and hem as sewn, the same values as the pattern of the closed skirt) and draw each fold.
- The new rest rule of ticket 19 is in: the pleated skirts rest with it.

**Measured** (box, poplin, CPU): 3 279 vertices at 35 cm, 5 327 at the default M, 8 397 at 90 cm; all rest (252 to 504 frames), seams under 1 mm, in M at 2, 2.5 and 3 cm, S and XL at 2 and 3 cm, and in twill, denim and crepe S to XL. In the app (software GPU) M rests at 265 frames.

**Pictures** (the app's renderer): `box.jpg` (poplin M: front, side, back, near), `box-fabrics.jpg` (rows: khaki twill, denim, crepe), `box-sizes.jpg` (rows: S, XL), `satin.jpg`. `flats.jpg`: the plain and the pleated flat.

**The first-load limit:** the first load is 3 157 258 bytes after gzip, about 27 KB more than main (3 130 532), most of it the engine's `.wasm`. `LIMIT` in `app/scripts/check-size.mjs` is 3 172 000: the size and about 15 000 more.

**Checks** (on the branch with main up to ticket 33): `cargo fmt --check` and clippy (workspace, all targets, `-D warnings`) clean; `cargo test --release` of engine, mesher, web and render 671 passed; the pleat and combination tests of `toile-sim` `skirts` pass; `npm run check` 0 errors, `npm test` 617 passed, build, `check:size`; browser checks "Box pleats" and "Skirt template (v2 ticket 06) in Vietnamese" pass. Run before the last merges, with no change to the solver or the mesher since: the whole `toile-sim` suite (all passed but the combination test, which led to `notWith`; `yoke` run on its own) before ticket 30; after ticket 30, `settle.rs` numbers, 15 garments, the same bytes as main. GPU against CPU on the pleated M skirt, before ticket 30: 0 vertices differ at frames 5 and 40. The frame time was not timed again, so the CPU/GPU box above stays unticked.
