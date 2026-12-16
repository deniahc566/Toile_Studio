# 02: 2D pattern canvas with WebGPU

**What to build:** The 2D pane is a WebGPU canvas that the engine draws. It shows a millimetre grid and one sample piece in the Tailor's Chalk colors, which come from the generated Rust tokens. The user can zoom and pan with a mouse, a trackpad and two fingers.

**Blocked by:** 01 App shell that runs on iPad

**Status:** ready-for-agent

- [ ] The engine draws the grid and the sample piece. Colors come from the generated Rust tokens. A theme change (dark/light) changes the canvas colors.
- [ ] Zoom with the mouse wheel and trackpad pinch, around the pointer. Pan with Space+drag or the middle button. Two-finger pinch and pan on touch.
- [ ] The status bar shows the zoom level. "Zoom to fit" fits the pattern in the pane.
- [ ] The canvas follows the pane size (window resize, Split View) and the device pixel ratio, without stretch or blur.
- [ ] Without WebGPU, the 2D pane shows a clear message and the rest of the UI continues to work.
- [ ] A browser test with software WebGPU draws the canvas and checks pixel colors at known positions.
