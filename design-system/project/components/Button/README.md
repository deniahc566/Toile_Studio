# Button

Starts one action; the label is an STE verb plus a noun ("Sew edges", "Export pattern").

**Variants**
- `tl-btn--primary`: the main action of the view. Use one per view. Fill `accent-fill`, text `on-accent`.
- default (no modifier): secondary actions. Fill `surface-control`.
- `tl-btn--ghost`: toolbar and low-emphasis actions.
- `tl-btn--danger`: an action that removes data. Fill `status-danger`, text `on-danger`. Always name the object ("Delete piece").
- `tl-btn--icon`: square, icon only. Give it `aria-label` and a tooltip.
- `aria-pressed="true"` on an icon button shows an on/off state with `surface-selected`.

**The consumer provides** the label (or `aria-label` for icon buttons) and the handler.

**Rules**
- Height is `--tl-h`: 28 px compact, 44 px touch. Do not set a fixed height.
- Write labels in sentence case. Do not use "OK", "Yes" or "Submit"; name the result.
- Put the primary button on the right in a dialog footer.
- Do not put two primary buttons in one view.
