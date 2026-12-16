# Select

Picks one option from a list that is too long for a SegmentedControl.

- The closed field looks like a TextField with a chevron.
- The list uses the Menu surface (`surface-raised`, `shadow-pop`). The current option has a check icon.
- Over 12 options: add a search field at the top of the list.
- Groups: options can go under a small heading (`tl-menu__group`: 11 px, `ink-muted`). Options without a group come first. The fabric select groups "My fabrics" (measured by the user) and "Library fabrics".
- In a Dialog, the list shows over the dialog (z-index 50 over 41).
