# 23: Finger drag edits points without a pen

**What to build:** On an iPad without an Apple Pencil, the user can move points and curve handles with one finger. A one-finger drag that starts on a point, a handle or a selected segment edits it, like a mouse drag. A one-finger drag that starts on empty canvas pans, as now. In pen mode, fingers continue to only pan and zoom.

**Blocked by:** 05 Edit points and curves, 06 Apple Pencil and touch gestures

**Status:** ready-for-agent

- [ ] Without pen mode, a one-finger drag that starts on a point or a handle (touch hit tolerance) moves it, as one undo step.
- [ ] A one-finger drag on empty canvas still pans. A two-finger gesture still pans and zooms and cancels an edit drag that has started.
- [ ] In pen mode, fingers never edit.
- [ ] A marquee selection with one finger is possible (for example after a long press on empty canvas, or with a modifier in the context menu): choose one and note it.
- [ ] Browser test with synthetic touch PointerEvents.
