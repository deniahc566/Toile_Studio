# 17: Drag cloth in 3D

**What to build:** While the simulation runs, the user can take the cloth with the mouse, a finger or the pen and pull it. When the user releases it, the cloth falls back.

**Blocked by:** 13 Hanging cloth: first GPU solver

**Status:** ready-for-agent

- [ ] Pointer down on the cloth takes the nearest vertex. Drag moves it in the view plane. Release lets it go.
- [ ] Works with mouse, touch and pen.
- [ ] Picking does not stall each frame on a GPU readback.
