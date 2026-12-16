# 23: Finger drag edits points without a pen

**What to build:** On an iPad without an Apple Pencil, the user can move points and curve handles with one finger. A one-finger drag that starts on a point, a handle or a selected segment edits it, like a mouse drag. A one-finger drag that starts on empty canvas pans, as now. In pen mode, fingers continue to only pan and zoom.

**Blocked by:** 05 Edit points and curves, 06 Apple Pencil and touch gestures

**Status:** done (real iPad check open)

- [x] Without pen mode, a one-finger drag that starts on a point or a handle (touch hit tolerance) moves it, as one undo step.
- [x] A one-finger drag on empty canvas still pans. A two-finger gesture still pans and zooms and cancels an edit drag that has started.
- [x] In pen mode, fingers never edit.
- [x] A marquee selection with one finger is possible (for example after a long press on empty canvas, or with a modifier in the context menu): choose one and note it.
- [x] Browser test with synthetic touch PointerEvents.

## Notes

- Routing rule: `PointerPolicy` has a third route, `edit`. When a single held finger (no pen mode) passes the 10 px slop, the policy asks the sink once, with the first contact position, `dragEdits(p)`. The 2D canvas (`patternPointerSink` in `pattern-view.svelte.ts`) answers with `SelectTool.dragEditsAt`: the Select tool is active and the Rust `editHit` (touch tolerance 16 px) finds a point or a curve handle, or a segment that is selected. Yes: the press is route `edit` and goes to the Select tool from its first position, as a pen drag (live, `beginGesture`/`commitGesture`). No: route `tools`, it pans as before. Taps, long presses and two-finger presses are never asked.
- A finger on a segment that is not selected pans (segments cover much of a piece; a pan must stay easy). Select the segment with a tap first, then drag it.
- Another pointer that goes down during an edit drag stops it: `sink.cancel(last, 'edit')` (`cancelGesture`, no undo step), then a second finger pinches with the first finger from its current position; a pen makes the finger a palm (pen mode is now on, and fingers never edit in pen mode).
- One-finger marquee: the context menu of the Select tool has "Select area" (long press on the canvas). The next drag, of any pointer and from any place, is a marquee; "Drag to select the points in an area. A tap or Esc cancels." shows at the bottom of the canvas. A press without a drag does nothing and stops it, as do Esc and another tool. Two-finger pinches do not stop it.
- `Tools.selectTool` (a getter) is the one change in `tools.svelte.ts`: the sink sends `edit` pointers to the Select tool directly, so `Tools` keeps its finger rules (tap or pan).
- Mouse and pen: no change (`dragEdits` is asked only for touch with route `tools`). A long press still wins over a drag: a finger that stays still on a point for 500 ms opens the context menu.
- To check on a real iPad: the 10 px slop and the 16 px hit tolerance feel right for a point and a handle; a slow start on a point (near 500 ms) is not taken as a long press too often; a second finger in the middle of a drag cancels and pinches without a jump; Safari sends no `pointercancel` during a one-finger edit drag (`touch-action: none`); the Select area menu item and hint are easy to find.
