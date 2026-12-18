# Density

Two densities for the same components: compact for precise pointers, touch for fingers.

- `(pointer: coarse)` selects touch. `data-density="compact|touch"` on any ancestor overrides it, and the person can set it in Settings.
- Compact: controls 28 px (`size-control-compact`), icons 16 px, body 13 px.
- Touch: controls 44 px (`size-control-touch`), icons 24 px, body 15 px, tool rail with labels, and icon buttons in pane headers with a caption under the icon (a finger has no hover for the tooltip; a long press shows it).
- Apple Pencil is precise like a mouse, but the other hand taps the toolbar. On iPad, toolbars stay at touch size while the canvas follows the Pencil.
- At touch density every control is 44 × 44 px or larger and 8 px from the next control, in the header, the pane toolbars, the tool rail, the inspector rows, the lists and the menus (`--tl-gap-target`: 4 px compact, 8 px touch, between controls in a row; `--tl-gap-row`: none compact, 8 px touch, between the rows of a list or a menu). The options of a SegmentedControl are one control (2 px apart). A small control in the 24 px status bar gets a 44 px target around it.
- Components read `--tl-h`, `--tl-icon`, `--tl-font`, `--tl-label`, `--tl-gap`, `--tl-gap-target`, `--tl-gap-row` and `--tl-pad-x`. Do not hard-code heights.
