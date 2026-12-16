# 12: 3D viewport with avatar

**What to build:** The 3D pane shows a sample avatar on a neutral gray background. The user can turn, pan and zoom the camera with a mouse, a trackpad and the fingers. In landscape the 2D and 3D panes are side by side; in portrait the user changes between them with tabs.

**Blocked by:** 02 2D pattern canvas with WebGPU

**Status:** ready-for-agent

- [ ] Neutral gray viewport with a floor grid. A sample avatar in glTF, with a license that allows redistribution (a simple generated mannequin is acceptable).
- [ ] Orbit, pan and zoom with mouse, trackpad and touch. Reset camera, and front, back and side views.
- [ ] Landscape: 2D and 3D side by side with a split that the user can move. Portrait or narrow window: tabs.
- [ ] The 3D pane uses the same GPU device as the 2D pane.
- [ ] A browser test with software WebGPU draws the avatar.
