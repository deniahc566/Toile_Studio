# 11: Mesh a piece

**What to build:** Each piece gets a triangle mesh at the mesh edge length (default 20 mm). The user can show the mesh on the 2D canvas. Meshing does not freeze the UI.

**Blocked by:** 05 Edit points and curves

**Status:** ready-for-agent

- [ ] Constrained Delaunay triangulation that follows the outline, curves and internal lines, at the mesh edge length.
- [ ] The inspector shows the mesh edge length for the piece, and the user can change it.
- [ ] A mesh overlay can be shown on the 2D canvas. The status bar shows the vertex and triangle count.
- [ ] Meshing runs in a Web Worker. The UI stays responsive while a large piece is meshed.
- [ ] Native tests check mesh quality (minimum angle, no slivers) and edge length.
