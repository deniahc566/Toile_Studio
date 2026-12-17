# Menu

A list of commands for the selection; opens from a button, a right-click or a long press.

- On iPad, a long press (500 ms) on the canvas opens the context menu. There is no hover.
- Show the keyboard shortcut at the right in `tl-kbd`.
- Put destructive items last, after a separator, with `tl-menu__item--danger`.
- Items are STE commands: verb first, sentence case, no ending punctuation.
- Every command in a context menu is also in the main menu bar, so it has a keyboard path.
- `MenuSub` puts a group of related commands in a submenu ("Fabric"). Right arrow opens it; Left arrow or Escape closes it. Keep it to one level.
- `MenuItem` can show a small color chip (`swatch`) before its label, for fabric colors.
