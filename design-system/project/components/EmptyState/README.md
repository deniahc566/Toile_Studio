# EmptyState

What a pane shows before it has content: "No pieces", "No fabric", "No avatar", "No projects".

- A plate (`.tl-plate`, a double engraved rule on `surface-panel`) on the toile repeat (`ornament-tint`). Text never sits on the repeat, so it keeps 4.5:1.
- Inside the plate: one motif that names the subject (dress form for pieces, spool for fabric, shears for cutting), a `display` title in Fraunces, one or two STE sentences in `ink-muted` that say how to start, and at most two buttons. The first is the primary action.
- The title is a noun phrase: "No pieces". The text gives the tool and its shortcut: "Draw a piece with the Draw piece tool (P)."
- Turn the repeat off (`toile={false}`) in panes narrower than 320 px. The plate stays.
- `<EmptyState title="No pieces" motif="dress-form">` with the text as children and the buttons in the `actions` snippet. It is a region named by its title.
