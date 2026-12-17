# 40: Draw the 2D pattern and the 3D view without WebGPU (WebGL2)

**What to build:** Toile works on a browser that has no WebGPU but has WebGL2, such as Safari 17 on iPadOS 17.5.1 (the user keeps that version; ticket 22's first try). The app asks for WebGPU first. When the browser has no WebGPU, or WebGPU gives no adapter, it draws the 2D pattern and the 3D view with WebGL2 through wgpu's GL backend. The user can draw, edit, sew, place pieces and see the avatar and the pieces in 3D. The cloth simulation without WebGPU is ticket 41; until then the 3D view shows the pieces at their placement and a short note that the simulation needs ticket 41.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] wgpu gets the WebGL2 backend next to WebGPU. The app opens WebGPU when it can, else WebGL2. `__toile` (or the status bar) tells which one is in use, so the tests and the user can see it.
- [ ] The 2D pattern (grid, outlines, strokes, selection, notches, grainlines, fold, seams) and the 3D view (floor, avatar, placed pieces, lights, both themes) draw the same on WebGL2 as on WebGPU. The shaders stay one WGSL source; where WebGL2 cannot do a thing (storage buffers, compute), the WebGL2 path does it another way.
- [ ] The message "cannot show" now shows only when the browser has neither WebGPU nor WebGL2. On an iPad it says what to do in that case.
- [ ] The first-load size grows by less than 0.5 MB after compression (today about 2.06 MB).
- [ ] Browser checks: the headless Chromium without WebGPU (the "no navigator.gpu" and "no adapter" cases of the "without WebGPU" check) draws a piece in 2D and the avatar in 3D, with pixels checked; axe; screenshots. The WebGPU checks stay as they are.
- [ ] Nothing that needs Safari 18 or later is used without a check for it (CSS and JS too): list what you checked against Safari 17.5 in the README.
