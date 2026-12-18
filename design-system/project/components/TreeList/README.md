# TreeList

Lists the pieces of a garment in groups; selecting a row selects the piece in 2D and 3D.

- The selected row uses `selection-wash` with a 1 px `selection-line` ring, the same color as the selection on the canvas.
- A piece with a problem shows a danger Badge that names the seam ("S2"). The tooltip gives the STE sentence.
- The eye icon hides the piece in 3D. It does not delete it.
- Use `role="tree"` and `role="treeitem"`. Arrow keys move and expand.
- A row can show a small color chip (`swatch`) after its name, 12 px with a `line-strong` ring, and the name of its fabric after the chip in `ink-muted` (a chip alone, in a light fabric, looks like an empty check box). The row's accessible name has both ("Front, Denim").
- A list without children (the pieces) has no twisty column.
- `menu` gives the rows a context menu (right click, long press, Shift + F10). It acts on all selected rows; a right click on an unselected row selects that row first.
