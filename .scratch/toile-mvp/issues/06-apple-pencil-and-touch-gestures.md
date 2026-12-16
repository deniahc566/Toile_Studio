# 06: Apple Pencil and touch gestures

**What to build:** On an iPad, the Apple Pencil draws and edits and the fingers move the view. A long press opens the context menu. Safari's default touch behavior does not interfere with the canvas.

**Blocked by:** 03 Draw a piece with straight lines

**Status:** ready-for-agent

- [ ] When a pen was used in the session, touch only pans and zooms (palm rejection). With no pen, a finger can draw.
- [ ] Long press opens the context menu for the piece or point under the finger.
- [ ] On a coarse pointer the UI uses the touch density (44 pt targets) automatically.
- [ ] On the canvas: no magnifier, no double-tap zoom, no text selection, no overscroll bounce.
- [ ] Tests with synthetic pointer events (pointerType pen, touch and mouse).
