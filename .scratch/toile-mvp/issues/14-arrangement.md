# 14: Arrangement

**What to build:** The avatar has arrangement points around the body. The user puts a piece on a point and the piece shows in 3D, curved around that part of the body. No simulation yet.

**Blocked by:** 11 Mesh a piece, 12 3D viewport with avatar

**Status:** ready-for-agent

- [x] Arrangement points (front torso, back torso, left arm, right arm and more) show in 3D when the arrangement tool is active.
- [x] The user puts a piece on a point with a tap in 3D or in the inspector.
- [x] The piece shows wrapped on a cylinder around the body part, with an offset the user can change.
- [x] Saved with the project and can be undone.

## Notes

- Ten arrangement points ("placement points" in the UI): front and back torso, front and back hips, left and right arm, front and back of each thigh. They and their wrap cylinders are derived from the mannequin's signed distance field in `crates/avatar/src/arrange.rs`.
- The "arrangement tool" is the 3D pane's "Show placement points" button; the points also show while the selected pieces are not on the avatar. A tap on a point puts the selected pieces there; the inspector's Placement section does the same (point, Place on avatar by piece name, offset, rotation, Mirror, Remove from avatar). A drag on a selected placed piece moves it on the avatar (one undo step).
- `Piece.placement` (file version 5); the wrap is the pure function `toile_engine::placed_positions`, which ticket 13 uses as the start of the simulation. See the README section "Arrangement: pieces on the avatar".
- Not done: no shift field in the inspector (the 3D drag sets the shift); the cloth color is one color for all pieces (fabrics are ticket 18).
