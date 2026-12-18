# Popover

A small panel that opens from a button and stays open while the person works in it: Settings.

- It uses the Menu surface (`surface-raised`, `shadow-pop`, `radius-md`), 320 px wide, 16 px inside.
- It is not modal: Escape, a tap outside or its button closes it; the focus goes back to the button.
- Put labelled rows in it: a label in `tl-label`, then a SegmentedControl or a Toggle. A state with an action (the storage warning with Export project) goes last, in a calm banner (a 1 px status line around it, no fill).
- The button is an icon button with a name and a tooltip ("Settings"). If the panel has something new for the person, the button gets a small status dot until the panel opens, and the button's description gives the words.
- It opens from its button (`transform-origin` at the button) and does not animate with reduced motion (see Motion).
