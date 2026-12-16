# 09: Symmetric piece (fold line)

**What to build:** The user draws half a piece and marks one segment as a fold line. The app shows the full piece. An edit on one half changes the other half.

**Blocked by:** 05 Edit points and curves

**Status:** ready-for-agent

- [x] Mark a straight segment as a fold line. The mirrored half shows on the canvas.
- [x] An edit on one half shows on the other half immediately.
- [x] "Unfold" makes a normal full piece.
- [x] Notches and internal lines on one half also show on the mirrored half.
- [x] Saved with the project and can be undone.

## Notes

- `Piece.fold` names one straight outline segment; the stored outline is the half and the full piece is derived (`Piece::geometry`, `full_path`, the `*_images` helpers). Everything that needs the shape uses it: snapshot sizes, hit tests, the 2D canvas, the mesher (so 3D, arrangement and cloth). Commands `setFold`, `clearFold`, `unfold` (one undo step each); file version 6 (`no_change` step).
- A curve, a new point on the fold segment or a deleted fold point clears the fold in the same step, with a message. The half must stay on one side of the fold line; notches and seams cannot be on the fold segment.
- Not mirrored: the grainline (stays on the half) and the Internal line tool (draws on the half). Seams stay on real points. Rules for 07, 16 and 20 are in the README.
- Style 22 (`FoldLine`); 23 to 25 stay free for this feature.
