# SegmentedControl

Picks one option from two to five short options that change a view or a unit.

- Use it for map mode, units, 2D/3D view and similar exclusive choices.
- The selected item uses `surface-selected` with `ink`; other items use `ink-muted` on `surface-control`.
- Labels are one word when possible. Do not use icons without text, except for view modes with tooltips.
- Use `role="radiogroup"` and `role="radio"` with `aria-checked`. Arrow keys move the selection.
- More than five options: use Select.
