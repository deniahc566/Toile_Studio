# 28: Cut and join pieces

**Why:** A fashion student needs to make complex details, not only choose them from a list (2026-12-24). The user asked for this group in this order: folds, pattern changes, layers, DXF.

**What to build:** The first pattern change that a student learns: cut a piece along a line, and join two pieces into one.

**Blocked by:** none. From MVP tickets 50 and 56 (read them).

**Status:** ready-for-agent

- [x] **Cut** along an inner line that crosses the piece, or along a line drawn for it: two pieces, with a new seam between them, seam allowance on both sides, and notches that match. The seams, notches, grain, fabric, print and 3D place of the old piece go to the right part.
- [x] **Join** two pieces along a seam into one (the seam goes); refused with a clear reason where it cannot lie flat.
- [x] **Duplicate, rotate, mirror** a piece with its marks (MVP ticket 50 without the linked copy).
- [x] Cut then join gives the first piece back (points within 0.01 mm). A live design asks before it leaves its template, as other pattern edits do.
- [x] The garment drapes as before the cut, with the new seam closed (a yoke cut into the T-shirt's back).
- [ ] UI text in both languages (new terms in `design-system/project/01-writing.md`); touch, Pencil, mouse and keyboard; every drag has a number field; each change is one undo step; axe passes.
- [x] README section and the Result: what was chosen, what was measured, how it looks (pictures from the front, the side and near), what is assumed, what is not met.

## Result (2026-12-25)

**What was built.** Engine commands `cutPiece`, `cutAlongLine`, `joinSeam`, `duplicatePieces`, `rotatePieces`, `mirrorPieces` (`reshape.rs`, `piece/{cut,join,motion}.rs`). In the advanced editor: the Cut piece tool (C), "Cut along this line", "Join the two pieces" on a seam, and duplicate, mirror and rotate in the Edit menu, pieces list, canvas menu and inspector. No new project file version: nothing new is saved.

**Choices.** The larger part keeps the piece; a dart or pleat that the line crosses refuses the cut; a logo goes whole with its middle; button rows and zippers are split; join limit 1 mm (a pencil line and scissors); the larger piece's fabric, print, grain and layer stay; a copy is unplaced and not linked.

**Measured.**
- Cut then join gives the pieces back: outline points and notches within 0.01 mm, seams equal, buttons and topstitch within 0.1 mm, on 11 straight and curved cuts of pieces of the four templates.
- Yoke in the T-shirt's back (M, CPU solver, `crates/sim/tests/yoke.rs`): the back and yoke rest 4.4 mm from where the back rested before (mean; 95 % under 12.1 mm, at most 21.5 mm); the other pieces 2.9 mm (mean). The new seam closes to 0.53 mm. Where the yoke seam meets an armhole (three corners sewn together) the widest gap is 1.34 mm; all other seams are under 1 mm.
- The same in the app without WebGPU: at rest with a widest gap of 0.50 mm.
- First load: 2 991 878 bytes after gzip; the limit in `check-size.mjs` went from 2 960 000 to 3 010 000 (the engine's .wasm).

**How it looks** (left before the cut, right with the yoke; `pictures/28/`): `yoke-front.jpg`, `yoke-side.jpg`, `yoke-back.jpg`, `yoke-near.jpg`. The garment hangs as before; the folds in the lower back move a little. The yoke seam shows as a clean line across the back, with a change of shade along it.

**Assumed.** The Vietnamese terms (not checked against a source). Apple Pencil: it uses the same pointer path as the mouse, but it was not tried on a device, so the box for input stays open.

**Not met, or limits.**
- A piece on the fold can be cut only with a line that ends on the fold, drawn on its own half: a line between two edges that does not reach the fold is refused, and clicks on the mirrored half do not work. Unfold first to cut across.
- A cut that meets the fold at an angle makes a corner on the unfolded piece; the tool does not square it.
- Join removes the notches on the joined edges, also ones that the person put there.
- No move by typed distance for a whole piece and no linked copy (MVP ticket 50).
- The design editor has no Cut tool (advanced editor only).

