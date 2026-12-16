# 02: 2D pattern canvas with WebGPU

**What to build:** The 2D pane is a WebGPU canvas that the engine draws. It shows a millimetre grid and one sample piece in the Tailor's Chalk colors, which come from the generated Rust tokens. The user can zoom and pan with a mouse, a trackpad and two fingers.

**Blocked by:** 01 App shell that runs on iPad

**Status:** done

- [x] The engine draws the grid and the sample piece. Colors come from the generated Rust tokens. A theme change (dark/light) changes the canvas colors.
- [x] Zoom with the mouse wheel and trackpad pinch, around the pointer. Pan with Space+drag or the middle button. Two-finger pinch and pan on touch.
- [x] The status bar shows the zoom level. "Zoom to fit" fits the pattern in the pane.
- [x] The canvas follows the pane size (window resize, Split View) and the device pixel ratio, without stretch or blur.
- [x] Without WebGPU, the 2D pane shows a clear message and the rest of the UI continues to work.
- [x] A browser test with software WebGPU draws the canvas and checks pixel colors at known positions.

## Notes

- The sample piece (a bodice front) comes from `Engine::piece_outlines()` in `toile-engine`. It is not in the project model, the snapshot or undo. Ticket 03 changes only the body of that function. The pane says "The sample piece is not in the project."
- A plain wheel event zooms, also a two-finger trackpad scroll: the browser cannot tell a mouse wheel from a trackpad scroll. On a trackpad, pan with Space + drag. Safari's `gesture*` events give the pinch on macOS Safari.
- Zoom 100 % is real size at 96 CSS px per inch. Zoom limits: 2 % to 6400 %. The View menu has Zoom in (+), Zoom out (−), Zoom to fit (⇧1) and Zoom to 100 % (⇧0). The first draw fits the pattern.
- Safari has no `device-pixel-content-box`. There, the canvas size is round(CSS size × devicePixelRatio). This is exact at ratio 2 and 3 (iPad, iPhone, Mac); at a fractional ratio it can be one pixel off.
- If the browser loses the GPU device, the pane says "The 2D pattern stopped" with a Reload button. The app does not make a new device automatically.
- Not tested on a real iPad or in Safari: the browser test is Chromium with SwiftShader WebGPU. Headless Chromium needs `--use-angle=vulkan --enable-features=Vulkan` for canvas WebGPU; without them it loses the device at the first frame.
- Pen input and palm rejection are not in this ticket (06). A pen with the primary button does nothing yet, except with Space.
