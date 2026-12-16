# TreeList

Lists the pieces of a garment in groups; selecting a row selects the piece in 2D and 3D.

- The selected row uses `selection-wash` with a 1 px `selection-line` ring, the same color as the selection on the canvas.
- A piece with a problem shows a danger Badge that names the seam ("S2"). The tooltip gives the STE sentence.
- The eye icon hides the piece in 3D. It does not delete it.
- Use `role="tree"` and `role="treeitem"`. Arrow keys move and expand.
