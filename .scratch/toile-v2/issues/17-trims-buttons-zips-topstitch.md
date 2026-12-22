# 17: Trims: buttons, zips and topstitch

**What to build:** The trims that a garment needs to look finished and that the tech pack (ticket 13) lists. Split from ticket 07 on 2026-12-22; it replaces MVP ticket 53 (read it for its research).
- A trim is part of a piece or a seam, and a template or a detail can declare it, in the template format: buttons along an edge (count or spacing, offset, size), a zip along a seam (length, visible or invisible).
- Buttons and zips show in 3D on the cloth and follow it, on WebGPU and WebGL2.
- Topstitch is a look on a seam or an edge (offset, one or two rows), not geometry that the solver sees.
- The design keeps its trims; a list gives each trim with its size and count, for the tech pack.

The trims do not change the simulation: a closed zip is a sewn seam, a buttoned front is sewn where it overlaps.

**Blocked by:** 05

**Status:** done (2026-12-22)

- [x] The trim model in the engine and the template format, with a file version, a migration and fixture tests; a change of a trim is one undo step.
- [x] Buttons and zips show in 3D, sit on the cloth and follow it while it moves (browser check on WebGPU and WebGL2); the frame time with 12 buttons is measured.
- [x] Topstitch shows on a seam in 3D (offset, one or two rows).
- [x] A selected part shows its trims in the toolbar: size, count or spacing, color; touch, keyboard, axe.
- [x] `Engine` gives the list of trims of a design (kind, size, count, color) for the tech pack; a test counts them.
- [x] glTF export has the trims.
- [x] UI text in both catalogs (MVP 39 rules).

## Result

**What it is.** A trim is a row of buttons, a zipper or topstitch on edges of pieces (README, "Trims"). The solver does not see it. File version 18. Four commands, one undo step each. A trim does not detach a design, and a remake keeps it. `Engine::trim_list(design)` gives the list for the tech pack.

**What a user can do with this ticket alone.** On a T-shirt, open **Trims** in the toolbar and switch on **Front buttons** and **Topstitched hems**. Set the button size, the number of buttons or the distance between them, the color, the distance of the thread from the edge and one or two rows. Select a piece to see the trims on it and remove them. See them on the cloth, and get them in the 3D model. A zipper shows and exports too, but the app has no button to add one and no built-in template has one: only the command `addTrim` or a template's `"trims"` makes it (the skirt of ticket 06 can use the latter).

**How they are drawn.**
- Buttons and zippers: each thing sits on a triangle of the cloth's mesh. The GPU copies the three corners from the cloth's position buffer in each frame; the vertex shader makes the frame. No read-back of the cloth. The same code on WebGPU and WebGL2.
- Topstitch: no geometry. A blended pass measures each pixel's distance to the thread on the pattern, so it is sharp near. A thread thinner than a pixel is drawn one pixel wide and fainter, and the stitches turn into their average, so it does not break up far away.

**Numbers.**
- Browser check, T-shirt M at a 30 mm mesh, 12 buttons, two zippers, hems: 166 shapes; the buttons move up to 58 px with the cloth from the placed pieces to rest; WebGPU and WebGL2 give the same.
- Frame time (draw and wait for the GPU, median of 40 frames, T-shirt M at the default mesh, 1280 × 900). On SwiftShader, on a shared 4-CPU machine with a load of 8 to 10, two runs:

  | ms | no trims | 12 buttons | topstitched hems | all, with 2 zippers |
  |---|---|---|---|---|
  | WebGL2 | 101, 69 | 112, 77 | 108, 98 | 82, 114 |
  | WebGPU | 354, 299 | 338, 271 | 218, 337 | 326, 392 |

  The runs differ more than the trims do. The 12 buttons cost nothing that these runs can show. Topstitch can cost 30 to 40 ms here, because the pass runs on each pixel of the piece in software. No real GPU was measured.
- First load (`app/dist`, every file, gzip -9, against the integration branch at 46fe4aa): 3 239 050 → 3 295 524 bytes (+56.5 KB): the wasm +54.0 KB, the JS +2.3 KB.
- The 3D model with trims passes the Khronos glTF Validator (0 errors, 0 warnings).

**A fix on the way** (`ui/src/lib/components/NumberField.svelte`): in a toolbar, only the first press of an arrow key changed a number; the next presses sent the same value again. It stepped on from the text of the value before the change. A unit test covers it.

**Not done, or not checked.**
- No control to add a zipper (above), and no buttonhole, overlap or placket: a button row is only what shows.
- The panel of a selected piece is tested in the unit tests and, with the keyboard, in one browser check; not with a finger.
- The buttons of the 3D model have no holes or thread.
- The fit map hides the trims.
- A zipper's tape is made of 10 mm segments; on a coarse mesh it can show small kinks.
- The Vietnamese words are not checked with a source (`design-system/project/01-writing.md`).
- Not tried on an iPad.

