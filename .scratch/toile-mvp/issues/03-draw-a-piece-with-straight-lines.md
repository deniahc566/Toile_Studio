# 03: Draw a piece with straight lines

**What to build:** The user selects the Draw tool, adds points with a click or a tap, and closes the outline to make a piece. The piece shows in the pieces list and in the inspector. All edits go through commands, so undo and redo work from this ticket on.

**Blocked by:** 02 2D pattern canvas with WebGPU

**Status:** ready-for-agent

- [x] Draw tool in the tool rail, with a shortcut. Click or tap adds a point. Click on the first point or Enter closes the piece. Esc cancels.
- [x] A closed piece shows in the pieces tree list. The user can select it on the canvas or in the list.
- [x] The inspector shows the piece name (editable), width, height, area and perimeter.
- [x] The user can delete a piece.
- [x] Each change is a command. Undo and redo with Cmd/Ctrl+Z, Shift+Cmd/Ctrl+Z and buttons. Engine tests cover undo and redo of each command.
- [x] Points snap to the grid when snap is on.

## Notes

- Shortcut: P (Draw piece), V (Select). The tooltip shows it. The Draw tool stays on after a piece is closed; Esc cancels the outline, Backspace or Delete removes its last point, Enter closes it (3 or more points). A click on the last or the first point (too soon) adds nothing.
- Undo keeps snapshots of the whole project (`Arc<Piece>` copy on write), at most 200 steps. `newProject` is not undoable and clears the history. Undo and redo are also in the Edit menu with the command name ("Undo add piece"). Redo is ⇧⌘Z, or Ctrl+Shift+Z / Ctrl+Y on Windows and Linux.
- The outline is made clockwise on the screen when the piece is added (the first point stays first). A self-intersecting outline is allowed. `Curve::Cubic` stores its control points as offsets from the start and end points, so a later point move (ticket 05) keeps the curve shape.
- Area and perimeter are exact for lines and use Gauss-Legendre quadrature for cubics. Width and height are the bounding box. The inspector shows mm, area in cm², with one decimal.
- Snap to grid (magnet button in the 2D pane header, on by default) snaps to the minor grid step that shows at the current zoom (1, 10, 100 mm …). The hint under the canvas shows the step. A click near the first point closes the outline before snap applies.
- A touch tap is a click; one finger that moves pans (as in ticket 02). Long press or right click opens the context menu (Delete piece, Zoom to fit) for the piece there. Delete asks for no confirmation: undo brings the piece back.
- Selection: a click selects, Ctrl/⌘ toggles, Shift adds; a click on nothing clears. Esc clears the selection when no outline is being drawn. A click inside a piece selects it (no fill is drawn); the nearest outline wins over the inside.
- New pieces are "Piece n", with the smallest free n. A name is trimmed, not empty, at most 200 characters.
- The sample piece of ticket 02 is gone. The browser test draws its reference piece with the Draw tool.
- Not tested on a real iPad or in Safari (Chromium with SwiftShader only). Apple Pencil hover and palm rejection are ticket 06.
