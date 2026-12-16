# 06: Apple Pencil and touch gestures

**What to build:** On an iPad, the Apple Pencil draws and edits and the fingers move the view. A long press opens the context menu. Safari's default touch behavior does not interfere with the canvas.

**Blocked by:** 03 Draw a piece with straight lines

**Status:** done (real iPad check open)

- [x] When a pen was used in the session, touch only pans and zooms (palm rejection). With no pen, a finger can draw.
- [x] Long press opens the context menu for the piece or point under the finger.
- [x] On a coarse pointer the UI uses the touch density (44 pt targets) automatically.
- [x] On the canvas: no magnifier, no double-tap zoom, no text selection, no overscroll bounce.
- [x] Tests with synthetic pointer events (pointerType pen, touch and mouse).

## Notes

- The rules are in one module with no DOM, `app/src/input/pointer-policy.svelte.ts` (`PointerPolicy` per canvas, one `InputSession` per window), tested in `app/src/tests/pointer-policy.test.ts`. `PatternView` sends every pointer through it; the 3D pane (ticket 12) and later tools use the same (README: Input rules).
- Pen mode starts at the first pen contact, not at pen hover. "Stop pen mode" in the status bar turns it off until the next pen contact. In pen mode a finger only pans and zooms: no tap and no long press (so a resting palm does not open menus).
- Palm window: 500 ms after the last pen event, hover included. A finger that has not moved when the pen touches down is dropped as a palm; one that already pans continues.
- A single finger or the pen tip is held until it is a tap, a drag (10 px finger, the same as `TAP_SLOP`; 6 px pen) or a gesture. So the pen's click (a Draw point) comes at its lift or at the start of its drag, and a one-finger pan starts after 10 px (then catches up).
- One long press path: the policy (500 ms) sends a `contextmenu` event at the press point. The canvas `ContextMenu` has `longPress={false}`; the @toile/ui ContextMenu no longer passes Bits UI's 700 ms touch timer to its trigger (the `longPress` attachment is its one path), and a second finger now cancels that attachment. The browser's own `contextmenu` from a finger (or a pen that the policy holds) is dropped.
- Density: `ToileProvider` `auto` uses `(any-pointer: coarse)`, not `(pointer: coarse)`: on iPadOS with a trackpad, Safari reports `pointer: fine`, but the other hand still taps the toolbars. The CSS fallback before JavaScript still uses `(pointer: coarse)`. The design system Density page still says `(pointer: coarse)`.
- The "Stop pen mode" button is 24 × 22 px (the status bar is 24 px high); there is no menu command for it yet.
- `-webkit-tap-highlight-color: transparent` was added to `tl-surface`. Safari gesture events are always prevented on the canvas (`blockPageGestures`), also while fingers pinch.
- Only a real iPad can confirm: Apple Pencil hover events and the palm window in practice; that iPadOS Safari sends no second context menu or loupe on a long press; no page zoom or rubber band; the 10 px and 6 px slops; the density with a Magic Keyboard (ticket 22).
