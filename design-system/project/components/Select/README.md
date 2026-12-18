# Select

Picks one option from a list that is too long for a SegmentedControl.

- The closed field looks like a TextField with a chevron.
- The list uses the Menu surface (`surface-raised`, `shadow-pop`). The current option has a check icon.
- Over 12 options: a search field at the top of the list (`Select` does it for any list of more than 12 items: Bits UI's Popover and Command behind the same closed field, which keeps the role of a combobox). The field is a `TextField` with a search icon and "Search". Typing keeps the options whose name or group heading has every word; letter case and Vietnamese marks do not count ("lanh" finds "Vải lanh"). If no option has the text, the list says so ("No option has "xyz"."). The field takes the focus when a mouse or the keyboard opens the list, not a touch (no screen keyboard on the iPad until the person taps the field). In the field the arrows move in the list, Enter chooses and Escape closes; the list (the listbox that the field controls) scrolls to the highlighted option.
- Groups: options can go under a small heading (`tl-menu__group`: 11 px, `ink-muted`). Options without a group come first. The Add fabric picker has "My fabrics" first, then one group for each fabric type: "Light wovens", "Medium wovens", "Knits", "Suiting and wool", "Heavy wovens" (ticket 45).
- An action that picks from a list ("Add fabric") is a button with an icon, not a second field: two look-alike fields next to each other read as two settings. `Select` `action` opens the same grouped list (with its search field over 12 options) from a `Button`; a choice runs the action and the button stays as it is. Keep one select per value.
- In a Dialog, the list shows over the dialog (z-index 50 over 41).
