# 40: Draw the 2D pattern and the 3D view without WebGPU (WebGL2)

**What to build:** Toile works on a browser that has no WebGPU but has WebGL2, such as Safari 17 on iPadOS 17.5.1 (the user keeps that version; ticket 22's first try). The app asks for WebGPU first. When the browser has no WebGPU, or WebGPU gives no adapter, it draws the 2D pattern and the 3D view with WebGL2 through wgpu's GL backend. The user can draw, edit, sew, place pieces and see the avatar and the pieces in 3D. The cloth simulation without WebGPU is ticket 41; until then the 3D view shows the pieces at their placement and a short note that the simulation needs ticket 41.

**Blocked by:** None (can start immediately)

**Status:** done, except the size box: it is met with brotli but not with gzip (see below)

- [x] wgpu gets the WebGL2 backend next to WebGPU. The app opens WebGPU when it can, else WebGL2. `__toile` (or the status bar) tells which one is in use, so the tests and the user can see it.
- [x] The 2D pattern (grid, outlines, strokes, selection, notches, grainlines, fold, seams) and the 3D view (floor, avatar, placed pieces, lights, both themes) draw the same on WebGL2 as on WebGPU. The shaders stay one WGSL source; where WebGL2 cannot do a thing (storage buffers, compute), the WebGL2 path does it another way.
- [x] The message "cannot show" now shows only when the browser has neither WebGPU nor WebGL2. On an iPad it says what to do in that case.
- [ ] The first-load size grows by less than 0.5 MB after compression (today about 2.06 MB).
- [x] Browser checks: the headless Chromium without WebGPU (the "no navigator.gpu" and "no adapter" cases of the "without WebGPU" check) draws a piece in 2D and the avatar in 3D, with pixels checked; axe; screenshots. The WebGPU checks stay as they are.
- [x] Nothing that needs Safari 18 or later is used without a check for it (CSS and JS too): list what you checked against Safari 17.5 in the README.

## Result

- Choice: `app/src/wasm-gpu.ts` `openGraphics`: WebGPU (`Gpu.init()`) first; WebGL2 (`Gpu.initWebGl2()`, wgpu's GL backend) without `navigator.gpu` or when WebGPU gives no adapter or device. `window.__toile.graphics` is "webgpu" or "webgl2"; the status bar shows "Graphics WebGL2" with WebGL2. With WebGL2 each canvas has its own context and device (the GL backend ties a device to its canvas); see README "Without WebGPU (ticket 40)".
- Same pictures: the WGSL did not change (naga makes GLSL ES 3.00). The browser test draws the same scene (the reference piece selected, with its seam allowance and grainline, on the grid; the avatar, the floor and the placed piece in 3D) with WebGPU and with WebGL2: mean difference 0.07 of 255 in each pane (limit 0.5). Notches, fold lines and seams use the same stroke pipeline and are not in that scene. Both themes are checked by pixel colors.
- Not with WebGL2 (no compute): the simulation (Simulate is off, with the note "The simulation needs WebGPU. Toile will run it on the CPU in a later version.") and the fit map (its switch is hidden until ticket 41). CPU positions go to the 3D view through `toile_render::CpuMesh` (`queue.write_buffer`): the placed pieces now, the CPU solver's cloth in ticket 41.
- The message: "This iPad does not have WebGPU or WebGL2. Update iPadOS to version 17.5 or later." (iPhone: iOS; a computer: "Use the latest version of Safari, Chrome, Edge or Firefox."). If an API is there but does not start: "WebGPU and WebGL2 cannot start on this device." (or the one that is there).
- Size, partly met. The first load (`app/dist`, all files) was 2 086 181 bytes with gzip -9 and 1 792 881 with brotli; it is now 2 657 231 (+571 KB) and 2 251 915 (+459 KB). The GL backend alone added 1.14 MB gzip to the wasm; whole-program LTO, size optimisation for all crates but the solver, mesher, renderer and their math, and no function names took it back to +554 KB (wasm 708 699 → 1 263 088 gzip, 503 560 → 948 637 brotli); the JS glue adds 17 KB. Cloudflare Pages sends brotli to the browsers that Toile supports, so the download grows by less than 0.5 MB; measured with gzip it grows by 0.57 MB.
- Safari 17.5: the list is in the README. Nothing found that needs Safari 18 without a check; `scrollbar-width: none` (bits-ui's select list) is ignored, so that list shows a scroll bar.
- Not tested on a real iPad (no device here): ticket 22 should check Safari 17.5 with WebGL2 (frame rate, memory).
