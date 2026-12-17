# 43: Cancel, undo a point and close a draft without a keyboard

**What to build:** On an iPad without a keyboard the user cannot cancel the outline that they draw, remove its last point or close it with a key: the hints say "Press Esc to cancel", and Undo does nothing to a draft (only the finished outline is a command). The user asked for it with a photo of a half-drawn piece (2026-12-17). While a draft has points (Draw piece; the internal line, notch and grainline drafts; the Sew tool's side A: every tool whose hint names Esc, Enter or Backspace), the 2D pane shows buttons for what the keys do, and Undo acts on the draft first.

**Blocked by:** None.

**Status:** ready-for-agent

- [ ] While a draft has points, the 2D pane shows an overlay (the design system's floating controls, `tl-overlay`; at the top of the pane, away from the hand, never over the draft's middle) with: **Remove last point** (Backspace), **Cancel** (Esc), and **Close piece** (Enter) when the outline can close. The same for the other tools' drafts, with the actions that tool has. Touch density: 44 px targets. The buttons have the shortcut in their tooltip. Nothing shows when there is no draft.
- [ ] Undo (the header button, Edit > Undo, ⌘Z / Ctrl+Z) removes the draft's last point while the draft has points (one point a press; the undo label says so, e.g. "Undo point"); with no draft it undoes the last command as today. Redo after it puts the point back if nothing else changed (or say plainly that it does not, and why).
- [ ] The hints do not tell a touch user to press a key: at touch density (or with no keyboard seen) they name the buttons ("Select Cancel to stop."); with a keyboard they keep the keys. Both languages (ticket 39: keys in `en.ts` and `vi.ts`, the glossary and rules of ticket 39; a new term goes into the glossary's "Terms added" table).
- [ ] Switching tools still cancels a draft (as today); a long press and palm rejection still work (ticket 06); the overlay does not take pointer events away from the canvas around it.
- [ ] Unit tests (the tool state, the undo order) and browser checks with synthetic touch and pen input: draw 3 points, Remove last point, Undo, Close piece; Cancel; the sew tool's side A cancelled by its button; axe on the overlay; screenshots in both themes and both densities.

## Notes

- `app/src/pattern/tools.svelte.ts` has the keys (`keydown`: Escape, Enter, Backspace/Delete) and `draftBack()`, `draftClear()`, `close()`.
- The undo path is `editor.undo()` (`HistoryButtons.svelte`, `EditMenu.svelte`, the shortcut in `App.svelte`).
