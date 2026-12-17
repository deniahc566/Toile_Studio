# Select

Picks one option from a list that is too long for a SegmentedControl.

- The closed field looks like a TextField with a chevron.
- The list uses the Menu surface (`surface-raised`, `shadow-pop`). The current option has a check icon.
- Over 12 options: add a search field at the top of the list (`Select` does it: `search`, default on above 12 items). The field shows a search icon and "Search". Typing keeps the options whose name or group heading has the text; letter case and Vietnamese marks do not count ("lanh" finds "Vải lanh"). If no option has the text, the list says so ("No option has "xyz"."). The field takes the focus when the list opens from a mouse or the keyboard, not from a touch. In the field, the arrows, Home, End, Page Up and Page Down move in the list, Enter chooses and Escape closes.
- Groups: options can go under a small heading (`tl-menu__group`: 11 px, `ink-muted`). Options without a group come first. The fabric library select has "My fabrics" first, then one group for each family of the library: "Light wovens", "Shirt wovens", "Heavy wovens", "Wool", "Knits" (ticket 45).
- In a Dialog, the list shows over the dialog (z-index 50 over 41).
