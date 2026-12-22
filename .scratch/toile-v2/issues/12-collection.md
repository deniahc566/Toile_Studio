# 12: Collection: several designs in one project

**What to build:** A project is a collection. The strip at the bottom shows its designs:
- add from a template, or duplicate one as a variant;
- reorder, rename, delete.

A grid view shows all designs side by side in 3D, with their colorways. Export › Line sheet makes one page with every design and colorway (PDF or PNG).

**Blocked by:** 03

**Status:** done

- [x] Add, duplicate, reorder, rename and delete designs in the strip; each is one undo step; the project file keeps them.
- [x] The grid view shows each design's drape (from its last rest) without running every solver at once.
- [x] The line sheet export has every design and colorway with its name; a browser check finds them.
- [x] A project with 8 designs opens and switches between them without a long task over 200 ms.

## Result

2026-12-22. In the design editor (`#/design`).

**What it is**

- **One design on screen.** The 3D view, the cloth, the handles and the tap selection, the toolbar, the pattern view and the exports show that design only. A piece in no design shows with every design. Which design it is is not an undo step; the file keeps it, and Undo and Redo show the design that they change. The advanced editor shows the same design; to go to another one, use the design editor.
- **Strip.** Add design (from a template, in the size of the design on screen), Duplicate, Rename, Move (drag the grip with mouse or finger, the arrow keys, or the menu) and Delete. Each is one undo step. Delete asks no question: Undo brings the design back with its look, trims, placement and colorways. The only design cannot be deleted.
- **Colorways** belong to a design. File version 19 moves them from the project into each design; an older file opens the same (fixture tests).
- **All designs** (the grid): each design, in the colorway on screen, as a still of its last drape. No solver runs for the pictures. "Drape the other designs" shows, one after the other, the designs without a drape at rest, then goes back.
- **Line sheet** (Export menu or the grid): each design in each colorway with its name, template, size and fabric, 3 x 3 on A4, as a PDF with selectable text or as PNG images at 150 dpi. It drapes first the designs without a drape at rest.

**Drapes.** The app keeps the cloth of a design in memory when you leave the design and when the cloth comes to rest. The design starts from it when you come back. The file does not keep the drapes: they are about 2.6 MB for 8 designs, and the app saves the file after each change. So after a project opens, only the design on screen has a drape; the other cards show a flat drawing until you drape them.

**Numbers**

- 8 designs (T-shirts, skirts, dresses), headless Chromium with SwiftShader: the longest task was at most 172 ms (opening the project, and each switch, with and without a drape) in the worst of three runs, on a 4-CPU machine that other work also used.
- Memory: the 8 drapes keep 2.6 MB. The open grid keeps one 640 px picture for each design (1.6 MB each, two copies: about 26 MB for 8), freed when it closes. GPU memory was not measured, and nothing was measured on an iPad.
- First load, gzip -9, against the integration branch at f19ae34 (tickets 08 and 19): wasm +29.8 KB, JavaScript +4.0 KB, CSS +0.2 KB.
- On demand: the grid 2.6 KB, the line sheet 4.7 KB, both gzip, plus the PDF writer and font of the pattern PDF.

**Checks**

- Rust tests of the engine, render and web crates, vitest, svelte-check, clippy and fmt.
- Two browser checks named "v2 ticket 12" (`browser-test-collection.mjs`): the strip, the grid, axe and touch targets, the reload, and the line sheet read back with pdf.js; then the 8 designs.
- Also run, because this change can break them: the checks of ticket 03, the colorways of ticket 11, the Vietnamese first start of ticket 39, the mockup images of ticket 10 (WebGPU), Edit pattern of ticket 15 (mouse) and the selection on the garment of ticket 08. The other browser checks were not run.

**Not met or not done**

- The grid shows the colorway on screen of each design, not every colorway. The line sheet shows every colorway.
- The pictures of the grid and the line sheet are from the front only.
- The line sheet is A4 only, with no US Letter, prices or style codes.
- Touch is emulated: not tried on an iPad or in Safari.
- The new Vietnamese terms are plain words, and "line sheet" stays in English: the user should review them.
