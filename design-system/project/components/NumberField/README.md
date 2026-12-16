# NumberField

Shows and edits one measured value with its unit; drag the label to change the value.

- The label at the left is the scrub handle: drag left or right to change the value, hold Shift for steps of 10. On touch, drag with one finger.
- Values are set in `data` (IBM Plex Mono, tabular figures). Units use `ink-muted`.
- For a warp, weft or bias value, put the axis dot (`tl-axis-dot--warp|weft|bias`) in the label. Do not color the number.
- Every drag on the canvas has a NumberField in the inspector for the same value. This is the keyboard path.
- Invalid value: add `tl-field--invalid`, set `aria-invalid`, and show one STE sentence that gives the valid range ("Use a value from 2 to 40 mm.").
- **The consumer provides** value, unit, min, max, step and the axis (if any).
