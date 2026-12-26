# 27: Lining and interfacing

**Why:** A fashion student needs to make complex details, not only choose them from a list (2026-12-24). The user asked for this group in this order: folds, pattern changes, layers, DXF.

**What to build:** Two things that give a garment its shape: a stiffer layer fused to a piece or a part of it (keo dựng), and a lining (lót) that hangs inside.

**Blocked by:** 26

**Status:** done but for the template interfacing in the 3D view, on branch `claude/ticket-v2-27` (2026-12-26), not merged

- [ ] **Interfacing:** a piece, or the strip along an edge, gets a light, medium or firm interfacing; the cloth there bends less and keeps its shape; the pattern PDF and the tech pack list it. The shirt's placket, stand and cuffs have it from their templates. Replaces the fusing of MVP ticket 54.
- [x] **Lining:** "Add lining" on the skirt and the dress makes the lining's pieces from the garment's (shorter at the hem by an option), in their own fabric, sewn at the waist or the neck and armholes; it stays inside and does not come through.
- [x] The time of a frame with a lining, on SwiftShader and on the CPU path, is measured; if it is too slow for the iPad, the app says so before it adds one.
- [x] CPU and GPU give the same cloth (0 m). A garment without this feature drapes bit for bit as before (`settle.rs`, the drape tests) and its frame costs no more.
- [x] Saved (the next free file version, a migration and a fixture).
- [x] UI text in both languages (new terms in `design-system/project/01-writing.md`); touch, Pencil, mouse and keyboard; every drag has a number field; each change is one undo step; axe passes.
- [x] README section and the Result: what was chosen, what was measured, how it looks (pictures from the front, the side and near), what is assumed, what is not met.

## Result (2026-12-26)

Pictures (final pictures on the person model, WebGL2 and the CPU path; the views from below are of the 3D view), in `.scratch/toile-v2/pictures/27/`: `skirt-lined-M.jpg`, `dress-lined-M.jpg` (front, side, back, below; the skirt's lining is red, the dress's too), `lined-S-M-XL.jpg`, `shirt-with-and-without-interfacing.jpg` (left pair with, right pair without).

**Chosen.**
- Interfacing: a weight for a piece, and for strips along edges. It adds bending stiffness, weight, stretch and shear stiffness to the triangles and hinges under it. There was no stiffening of stands and cuffs to reuse: they are held or folded. The README section has the values.
- Lining: part of the design's recipe, drafted with the garment, so sizes and design changes need nothing of their own. One-sided contacts over the whole piece from the shared pattern position, darts included (4 mm, three times a pocket's contact stiffness); the narrower flared sides were needed at the dress's side near the hem.

**Measured.**
- Shown in the app at rest, S, M and XL of the skirt and the dress: no lining seen from the front, side, back or below. Rest after 180 to 350 frames.
- Native drape, garment points inside the lining: skirt M none, dress S one point of the back neckband, 0.7 mm (`crates/sim/tests/lining.rs`).
- A CPU frame in the browser, dress M, two runs: 105 and 108 ms without, 224 and 264 ms with (2832 and about 5480 vertices); native: skirt M 54 to 146 ms, dress M 79 to 217 ms. WebGPU on SwiftShader: skirt 7.9 to 10.9 s, dress 7.8 to 12.7 s a frame (a software GPU; it says nothing about an iPad).
- GPU and CPU: 0 m over 10 frames for the lined skirt (again after the last change of the contacts, and with the cloth collision on) and the interfaced shirt; the lined dress before that change.
- With the cloth collision on, the lined skirt rests and no lining is seen (one run).

**Assumed.** The interfacing values (no published per-class bending values found). The lining fabric and its 3 cm and 1 cm. "About 3 times slower" for the iPad: no iPad was tried.

- Checks: engine 537 tests (1 ignored), `toile-sim` all files in release (shirts 37 of 37, skirts 29), web, mesher and render, app 623 tests; `ONLY="v2 ticket 27"` with axe (15 s); clippy and fmt; first load 3 250 593 bytes (limit 3 266 000). `check:all` was not run.
- Keyboard: the controls are the inspector's and the More menu's own buttons, fields and lists; a whole run by keyboard only, touch and Pencil were not tried.

**Not met, and limits.**
- No lining with a pleated skirt (box or knife pleats): the lining had the pleats too, came through the folds, stood out at the hips and the cloth did not come to rest. A real lining there is a plain one; the contacts need the same pattern as the piece, so it was not made. The list of details does not offer box pleats on a lined skirt, and the lining is not offered on a pleated one.
- The seam covers hide the seams' openings; at high zoom single faint pixels of the lining's color can still be seen along a dart or a side seam of the 3D view.
- Slits, hem ruffles and ruffled necklines together with a lining were not looked at.
- A lining rests by the app's "does not go farther than 4 mm" rule; its speeds stay above the calm rule. The native and the app drapes of one garment differ by several cm in places; why was not found. The pictures and the checks in the app are what counts for "stays inside", and they are one run each.
- **The template's placket and cuff interfacing is not draped** (that box stays open): with it, 7 cases of `crates/sim/tests/shirts.rs` failed by small amounts (placket alone 4, cuffs alone 4; the stand alone passed), for example a collar seam 1.3 mm open (limit 1 mm). The pattern, DXF and tech pack list it and the inspector says that the 3D view does not show it. A user's own choice is draped. Why the collars are this sensitive was not found.
- `shirt-with-and-without-interfacing.jpg` was made with all three draped, as when the user sets them; the two look nearly the same.
- A lining needs a design that follows its template: a drawn or detached pattern has no "Add lining". The skirt with an elastic waist has none either.
- The hem of an interfaced piece and a lining's own hem finish are not in the exports beyond the pieces' allowances. A mandarin collar and the collar leaf name no interfacing in their templates.
- A new design's interfacing comes from the template; a design made before this version gets none until the user sets it.
- The Vietnamese terms (keo dựng, lớp lót) need the user's review.

