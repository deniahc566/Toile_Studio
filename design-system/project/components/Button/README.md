# Button

Starts one action; the label is an STE verb plus a noun ("Sew edges", "Export pattern").

**Variants**
- `tl-btn--primary`: the main action of the view. Use one per view. Fill `accent-fill`, text `on-accent`.
- default (no modifier): secondary actions. Fill `surface-control`.
- `tl-btn--ghost`: toolbar and low-emphasis actions.
- `tl-btn--quiet-danger`: a command that deletes, in a panel (the inspector): `status-danger` text and icon, no fill, a 1 px `line` around it, at the end of its section. Always name the object ("Delete piece"). After it, a message says what went, with Undo (prefer undo over a dialog).
- `tl-btn--danger`: the confirm button of a dialog that removes data that undo cannot bring back ("Delete project"). Fill `status-danger`, text `on-danger`. It is never the loudest thing in a panel.
- `tl-btn--icon`: square, icon only. Give it `aria-label` and a tooltip. Disabled, it is the muted icon at half strength without hatching (see States).
- `tl-btn--captioned` (`IconButton` `caption`): at touch density one or two short words under the icon, in the same 44 px height. The caption is a part of the name ("Points" for "Show placement points"), so the visible words are in the accessible name. A narrow pane header (`tl-pane-header`) hides the captions; a text button's second label in it (`tl-btn__label`) goes in a narrower header, where the icon and the tooltip stay.
- `aria-pressed="true"` on an icon button shows an on/off state with `surface-selected`.
- `tl-btn--dense`: 8 px at the sides and 4 px between the icon and the text, the same height. For a row of text buttons in a narrow place, such as the draft buttons in the 2D pane header (three buttons and Snap in a 420 px pane at touch density).

**The consumer provides** the label (or `aria-label` for icon buttons) and the handler. A button with a shortcut gets a tooltip with the command name and the key (`Button` `tooltip` and `shortcut`, as `IconButton`).

**Rules**
- Height is `--tl-h`: 28 px compact, 44 px touch. Do not set a fixed height.
- Write labels in sentence case. Do not use "OK", "Yes" or "Submit"; name the result.
- Put the primary button on the right in a dialog footer.
- Do not put two primary buttons in one view.
