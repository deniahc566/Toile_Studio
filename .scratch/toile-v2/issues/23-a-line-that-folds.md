# 23: A line that folds

**Why:** A fashion student needs to make complex details, not only choose them from a list (2026-12-24). The user asked for this group in this order: folds, pattern changes, layers, DXF.

**What to build:** A tailor presses a fold and it stays. In Advanced, a line inside a piece gets a fold angle (0 to 180° to either side; 0 is flat) and holds it in the 3D view: a crease, a roll line, a turned edge. This is the base of tickets 24 and 25.

**Blocked by:** none. Replaces the fold angle of MVP ticket 52 (read it, and "Not done" under "Darts and pleats" in the README).

**Status:** done, but for the flat fold (its box says what is left)

- [x] Select an inner line, set **Fold angle** and side; the pattern shows it as a fold with its direction; the cloth folds there and stays folded at rest within 10° of the angle for 45°, 90° and 150°, in three fabrics (poplin, denim, silk satin).
- [ ] A flat fold (180°): the two layers lie on each other, the upper one drawn over the lower one from both sides, with no flicker and no crossing that a person sees, also with the cloth collision off.
- [x] The bending energy today has no sign and grows without bound at 180° (`energy.rs`, `hinge_energy`): say what replaces it on these hinges and why it stays stable (the energy check of MVP ticket 42 holds).
- [x] CPU and GPU give the same cloth (0 m). A garment without this feature drapes bit for bit as before (`settle.rs`, the drape tests) and its frame costs no more.
- [x] Saved in the project file (version 20, a migration and a fixture); copied with the piece; mirrored on a folded piece; in the pattern PDF as a fold line with its direction.
- [ ] UI text in both languages (new terms in `design-system/project/01-writing.md`); touch, Pencil, mouse and keyboard; every drag has a number field; each change is one undo step; axe passes.
- [x] README section and the Result: what was chosen, what was measured, how it looks (pictures from the front, the side and near), what is assumed, what is not met.

## Result (2026-12-24)

**What was chosen.** A signed angle per inner line (positive toward the right side). Its edges get `½ K (φ − φ0)²` in place of the bending energy, the force bounded beyond 0.5 rad, so it is finite at 180°; the energy check of ticket 42 counts it like any other element. A flat fold on a straight line across its piece starts folded by geometry and has contacts between its layers; other lines start flat and fold by force. The rest is in the README, "A line that folds".

**Measured** (10 mm mesh).
- Strips in poplin, denim, silk satin, hanging and lying, both sides: at the line 45°, 90° and 150° rest within 1.5°, at rest, moving under 2 mm in 3 s more. The 30 mm flap also bends under its own weight: hanging poplin at 45° rests with the flap at 24°, at 90° at 51°.
- Flat folds on the strips: 160–162° at the line, layers 2.4–6.1 mm apart, never through each other.
- T-shirt with a turned hem: 166°, rest in 575 frames, 0 of 189 layer contacts through; 3 s more moves 13.5 mm (6.5 mm for the plain T-shirt).
- Skirt with six pressed folds: 168° in poplin, 166° in denim, rest in 357 and 226 frames, 3 and 0 of 3 025 contacts through. With two folds: 168°, 12 of 1 344.
- GPU against CPU with a fold (437 vertices, 40 frames): 0 m.
- Without a fold: the 15 garments of `settle.rs` rest at the same bytes as before. CPU time of the darted bodice to rest, three runs each: 25.0, 30.2, 25.4 s before and 24.1, 23.9, 26.1 s after (a shared machine). The GPU fold kernels are not compiled without folds.

**Changed limit.** `tests/pressed.rs` allows 12° for flat folds (10° for the others): layers held 1.2 mm or more apart at a 10 mm mesh cannot close to 180°.

**The waistband.** The tangle of the first try is gone: the start shape puts the layers in order, and the contacts are stable.

**The look** (a second round, on the four faults of the first pictures).
- Dark and bright nicks along every crease, and torn spikes on folded edges: shading. One vertex normal was the average of both sides of the fold. With a normal for each side of a fold both are gone, in the app (WebGPU, WebGL2 and the CPU cloth), the mockup pictures, the drape pictures and glTF. The rest shapes did not change.
- The crease itself: its vertices leave a smooth line by 0.9 mm (rms) on the two-fold skirt at a 10 mm mesh, and by 1.4 mm on the T-shirt at 90° at 20 mm, the same as the unfolded shirt along those lines. Close up, a faint sawtooth of about 1 mm stays on some inner creases of pleats (geometry). On the turned hem it is 2.8 mm (plain shirt: 1.3 mm).
- Tried and dropped: a layer gap that grows with the distance from the line (no better at 10 mm, worse at 20 mm: more triangles cross at the folds), and no contacts next to seams (the inner layer came through).
- Pinched corners of the turned hem: still there, where the side seams cross it.
- The slit at the hip is the fit: with 80 mm more round the hip the front pleat stays closed, another stays open and narrower (`skirt-hip-ease.jpg`), and 2 of 1 344 contacts are through instead of 12.

**Known double rule.** Which side of a fold line a triangle is on is decided twice: by `mark_side` (`sim/src/setup.rs`, left or right of the line in the pattern) for the app's 3D view and mockup pictures, and by `split_normals` (`avatar/src/scene.rs`, which triangles at a vertex share an edge that is no fold) for glTF and the drape pictures. Where a line ends inside its piece the two can differ. One rule for both is not done.

**Assumed.** The crease strength (0.05 N) is chosen, not measured on real fabric; it does not depend on the fabric. The layer room (4 mm and 2 mm) and the pull that keeps pressed layers together were chosen on the skirt and the T-shirt: with 2 mm a turned hem showed through at the hips, with 4 mm six pleats opened by 11°.

**Not met.**
- The flat fold box: the layers rest 2.4–6 mm apart at 160–168°, a few layer contacts are through on the skirt, a tight skirt's pleat opens into a slit and a turned hem's corners are pinched. No flicker was looked for in the running 3D view.
- A curved or partial line with a flat fold starts flat and can cross through itself.
- No contacts between the layers of two sewn pieces; ticket 25 needs them for a lapel sewn of two pieces.
- Not tried on a real GPU, an iPad or with a real Pencil (the browser check sends pen events).

Pictures: `../pictures/23/` (skirt folds front, side, 3/4 and near; a T-shirt with creases; a turned hem near; the skirt with more ease at the hip; the pattern with the fold). The cloth pictures are drawn from the solver's positions by a script with split normals, not by the app.
