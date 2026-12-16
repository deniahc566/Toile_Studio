# PatternCanvas

The drawing rules of the 2D pattern window; the app draws them with wgpu, this preview shows them in SVG.

| Element | Rule |
|---|---|
| Ground | `canvas-bg` with a 10 mm grid in `canvas-grid` and a 100 mm grid in `canvas-grid-major` |
| Piece outline | `canvas-outline`, `stroke-outline` (1.5 px), solid |
| Seam allowance | `canvas-outline` at 60 %, `stroke-detail`, dash 4 3 |
| Internal line, dart | `canvas-internal`, `stroke-detail`, solid |
| Fold line | `canvas-internal`, dash 8 3 2 3, with the angle in `data` |
| Notch | `canvas-notch`, a T perpendicular to the edge |
| Grainline | double arrow in `axis-warp`, short cross mark in `axis-weft` |
| Seam pair | `seam-1` … `seam-8`: a 6 px band at 35 % inside the edge, and a tag "S1" (outline in the seam color, text `ink`) |
| Selection | `selection-line`, `stroke-selection`; square handles filled with `canvas-bg` |
| Error | `status-danger` on the edge, and the tag shows the problem ("S2 Δ 3.4 mm") |

- The two edges of one seam use the same seam color and the same tag. Read the tag, not only the color.
- Measurements on the canvas use `data` in `ink`.
- Do not fill pieces with a tint. Fabric textures, when shown, are real fabric data.
- Draw nothing in `accent-fill` except selection. Lime on the canvas always means "selected".
