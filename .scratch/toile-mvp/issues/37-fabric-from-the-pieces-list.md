# 37: Fabric from the pieces list

**What to build:** The pieces list shows each piece's fabric, and the user puts a fabric on pieces from the list, as ticket 18 asked ("from the inspector or the pieces list"); today only the inspector does it.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] Each row of the pieces list shows a small swatch of its fabric color; its accessible name says the fabric.
- [ ] The row's context menu (right click, long press) has a Fabric submenu: the project's fabrics, the default fabric, and the library presets; it acts on all selected pieces (one undo step).
- [ ] Keyboard: the submenu works with the arrow keys; touch: long press opens it.
- [ ] Unit tests and a browser check (two pieces selected, Denim from the list, both show it in 3D).
