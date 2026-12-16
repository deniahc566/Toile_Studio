# 11: Mesh a piece

**What to build:** Each piece gets a triangle mesh at the mesh edge length (default 20 mm). The user can show the mesh on the 2D canvas. Meshing does not freeze the UI.

**Blocked by:** 05 Edit points and curves

**Status:** done

- [x] Constrained Delaunay triangulation that follows the outline, curves and internal lines, at the mesh edge length.
- [x] The inspector shows the mesh edge length for the piece, and the user can change it.
- [x] A mesh overlay can be shown on the 2D canvas. The status bar shows the vertex and triangle count.
- [x] Meshing runs in a Web Worker. The UI stays responsive while a large piece is meshed.
- [x] Native tests check mesh quality (minimum angle, no slivers) and edge length.

## Notes

- Mesher: new crate `toile-mesher`. The outline is resampled by arc length (corners exact, edge counts can be forced per segment for seams). A jittered hexagonal lattice (spacing h, anchored at the pattern origin) fills the inside. spade 2.15 makes the constrained Delaunay triangulation, refines it (28° angle limit, area bounds) and long edges are split. Min angle ≥ 24.8° on the test shapes (rectangle 26.8°, circle ≈ 27°, L-shape 24.8°); edges 0.38–1.40 h. A 1 m × 1.5 m piece at 10 mm gives 17 709 vertices in ≈ 45 ms native release.
- Errors never panic: no area, outline crosses itself, internal line crosses (an internal line through another line's vertex is an error too), too large (over 250 000 vertices). The piece shows the message in the inspector and is not drawn.
- `meshEdgeLength` is saved: file version 4 (after 10: seams, 08: marks), a file of version 1 to 3 gets 20 mm. The mesh stroke is `StrokeStyle::Mesh` = 17.
- The worker uses the same `.wasm` (compiled once on the main thread, the Module is posted), so there is one download. The wasm grows from 983 827 to 1 292 144 bytes (+308 KB raw, +31 %; gzip −9 280 078 → 367 558, +87 KB) (spade, robust, the mesher, function names), and the worker chunk duplicates the glue (≈ 43 KB).
- Meshing runs only while Show mesh is on. The 3D tickets must also turn it on (`MeshStore`).
- Key M (Show mesh) may clash with a later Measure tool.
- Internal lines (08) go to the mesher in `MeshInput::from_piece` (exact paths, `Piece::line_path`) and become chains of mesh edges. Seam edge counts (16) have a hook there.
