# 03: Draw a piece with straight lines

**What to build:** The user selects the Draw tool, adds points with a click or a tap, and closes the outline to make a piece. The piece shows in the pieces list and in the inspector. All edits go through commands, so undo and redo work from this ticket on.

**Blocked by:** 02 2D pattern canvas with WebGPU

**Status:** ready-for-agent

- [ ] Draw tool in the tool rail, with a shortcut. Click or tap adds a point. Click on the first point or Enter closes the piece. Esc cancels.
- [ ] A closed piece shows in the pieces tree list. The user can select it on the canvas or in the list.
- [ ] The inspector shows the piece name (editable), width, height, area and perimeter.
- [ ] The user can delete a piece.
- [ ] Each change is a command. Undo and redo with Cmd/Ctrl+Z, Shift+Cmd/Ctrl+Z and buttons. Engine tests cover undo and redo of each command.
- [ ] Points snap to the grid when snap is on.
