# 23: A line that folds

**Why:** A fashion student needs to make complex details, not only choose them from a list (2026-12-24). The user asked for this group in this order: folds, pattern changes, layers, DXF.

**What to build:** A tailor presses a fold and it stays. In Advanced, a line inside a piece gets a fold angle (0 to 180° to either side; 0 is flat) and holds it in the 3D view: a crease, a roll line, a turned edge. This is the base of tickets 24 and 25.

**Blocked by:** none. Replaces the fold angle of MVP ticket 52 (read it, and "Not done" under "Darts and pleats" in the README).

**Status:** ready-for-agent

- [ ] Select an inner line, set **Fold angle** and side; the pattern shows it as a fold with its direction; the cloth folds there and stays folded at rest within 10° of the angle for 45°, 90° and 150°, in three fabrics (poplin, denim, silk satin).
- [ ] A flat fold (180°): the two layers lie on each other, the upper one drawn over the lower one from both sides, with no flicker and no crossing that a person sees, also with the cloth collision off.
- [ ] The bending energy today has no sign and grows without bound at 180° (`energy.rs`, `hinge_energy`): say what replaces it on these hinges and why it stays stable (the energy check of MVP ticket 42 holds).
- [ ] CPU and GPU give the same cloth (0 m). A garment without this feature drapes bit for bit as before (`settle.rs`, the drape tests) and its frame costs no more.
- [ ] Saved in the project file (version 20, a migration and a fixture); copied with the piece; mirrored on a folded piece; in the pattern PDF as a fold line with its direction.
- [ ] UI text in both languages (new terms in `design-system/project/01-writing.md`); touch, Pencil, mouse and keyboard; every drag has a number field; each change is one undo step; axe passes.
- [ ] README section and the Result: what was chosen, what was measured, how it looks (pictures from the front, the side and near), what is assumed, what is not met.

## State at the pause (2026-12-24)

Part 1 (the solver) is in work, stopped in the middle; the numbers below are the work's own and were not checked by anybody else.

- `crates/sim/src/fold.rs`: a signed fold angle on the hinges of a line (`½ K (φ − φ0)²`, its force bounded), one-sided contacts between the layers of a flat fold (their pairs known from the pattern), a folded start. The same in `solver.wgsl`.
- `crates/sim/tests/fold.rs` (strips) and `pressed.rs` (the T-shirt with a crease, the skirt with two and six pressed folds). Pictures in `.scratch/toile-v2/pictures/23/`: six folds read as pleats, also pressed for 15 cm and falling open below; a fold tangles or gapes at the waistband in places.
- Said to hold, to be checked: a garment without a fold rests bit for bit as before (15 cases of `settle.rs`).
- Not done: the cost of a frame without folds, part 2 (engine, file version 20, inspector, pattern PDF, texts, README, browser checks).
