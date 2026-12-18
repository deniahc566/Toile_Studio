# Viewport

The chrome of the 3D window: a neutral ground, floating controls and the axis gizmo.

- The ground is always the `viewport-top` to `viewport-bottom` gradient, in every theme. It has no hue, so fabric colors read true.
- Controls float in `tl-overlay` panels (translucent `surface-raised`, blur, 1 px `line`). Keep them at the edges, never over the garment centre.
- The pane header has the pane's commands. The one primary action of the pane has words (Simulate, Pause while it runs). The other buttons are icon buttons with a caption under the icon at touch density, and the view toggles are a group named View. The pane title is short ("3D") and goes where tabs name the pane.
- Cloth that has no fabric color yet (a placed piece, the first simulated cloth) is `viewport-cloth`: unbleached muslin, the cloth a toile is sewn in. It is warmer than the ecru paper, so it reads against the gray avatar in shade.
- Near the fabric, only selection and maps have color. Selection uses `viewport-selection` (bright gilt in every theme) over a `viewport-halo` line. No brand color, no accent fills.
- The Salon backdrop (see Salon) replaces the wall for presentations. Fit work, color work and the maps use the neutral Studio ground.
- The axis gizmo draws warp, weft and bias in the axis colors, each over a `viewport-halo` line so it reads on any fabric.
- A map shows its legend in an overlay at the bottom right (see MapLegend).
- Names of points on the avatar (placement points) never cover each other and stay inside the pane: beside the dot, else moved up or down with a thin leader line (`canvas-outline` over a `viewport-halo` line), else not shown. The selected piece's point comes first, in bold. A narrow pane shows the dots only.
