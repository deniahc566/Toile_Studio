# 11: Fabric look: weave, prints, logos and colorways

**What to build:** Fabrics look like fabrics, and designs can have prints and logos:
- each fabric preset has a look (weave or knit texture, sheen, how it takes light) on WebGPU and on WebGL2;
- the user uploads a print (an image), sets its scale and angle, and it repeats on the pieces along the grain;
- a logo or a graphic is placed on a piece;
- a design has colorways (fabric and print sets) and the user switches between them.

Uploads are kept in the project (OPFS), with a size limit and a clear message. The glTF export carries the textures. This replaces MVP ticket 55: read it for its research.

**Blocked by:** 01

**Status:** done on `worktree-agent-ab3c5e40f6b18cbba` (2026-12-20), waiting for review and merge

- [x] Each fabric preset has a look that a person can tell apart in the 3D view (cotton, silk, denim, jersey); a browser check compares pixels on WebGPU and WebGL2.
- [x] A print repeats along the grain with its scale and angle, and matches across a seam where the pieces line up; a logo stays where it was placed after a change.
- [x] Colorways: add, rename, switch; one undo step each; kept in the file.
- [x] Uploads over the limit are refused with a message; projects with uploads export and open again; glTF has the textures and passes the glTF validator.

## Result

Continued from `wip/v2-11` (the engine, the renderer's looks, the glTF textures and the wasm bindings: compiled and its tests passed as they were). Added: file version 15 (v2 01 takes 14), the app's UI, the images in the 3D view, the browser checks, the README section ("Fabric looks, prints, logos and colorways"), and a WGSL fix (Tint refused `a * b ^ c * d` without parentheses, so the 3D view was black on WebGPU; naga took it).

- **Looks:** one procedural look per preset (weave or knit, cell 0.5–3.4 mm, relief, the weft's contrast, slubs, fuzz, specular, sheen along the threads), one WGSL for WebGPU and WebGL2. The browser check puts cotton poplin, silk satin, denim and cotton jersey in one color on the torso, close up: mean / spread / fine detail / highlights = 143.0 / 1.2 / 0.03 / 0 % (poplin), 132.5 / 3.2 / 0.07 / 0 % (satin), 144.9 / 26.3 / 14.29 / 22 % (denim), 130.2 / 5.6 / 2.79 / 0 % (jersey). WebGL2 against WebGPU: mean difference 0.000 of 255. Not as strong as it could be: on a flat placed piece seen from the front, poplin and satin differ mostly in brightness (10 levels); the satin's sheen shows at a slant and on a draped garment.
- **Prints:** upload in the inspector (Upload print), repeat width (5–2000 mm), angle, offset. On two pieces that touch in the pattern with the same grainline, 16 vertices of the shared edge have the same print coordinates (glTF `TEXCOORD_1`) on both pieces. **Logos:** the piece 40 mm wider at the top (a point moved in the inspector): the logo moved 20.00 mm with the top middle (its x and y stay).
- **Colorways:** add, rename, switch, delete in the inspector; each is one undo step ("Undo add colorway", "rename colorway", "switch colorway"); Navy with denim 2.58 % blue pixels against 0.00 % in Colorway 1; a reload keeps them and the active one. They are on the project, not on a design: they move to v2 01's design when it merges (the commands stay; `colorway.rs` says so).
- **Uploads:** kept in the project file (base64; the file is in OPFS like every project) rather than as separate OPFS assets, so export, Open file and undo need nothing more. Limits: 4 MiB and 4096 px per image, 16 MiB per project; the app makes an image over 2048 px smaller (3000 × 1500 → 2048 × 1024) and refuses a file over 32 MiB before reading it. Messages checked in the browser: 5000 × 100 px, a 33 MB file, a project at 15.6 of 16 MB. Export project, then Open file in a new page: the uploads, the print and the logo are back. Cost: `save()` with 15.6 MB of images takes 105–220 ms (node, this machine) at each autosave; separate assets are the next step if the iPad needs it.
- **glTF:** the images in the file, the print as `baseColorTexture` on `TEXCOORD_1`, each logo as its own mesh with `alphaMode` `BLEND`; the Khronos glTF Validator (npm `gltf-validator` 2.0.0-dev.3.10, in node): 0 errors, 0 warnings, 2 infos (unused `TEXCOORD_0` of a printed piece's material).
- **UI:** `app/src/look/` (PrintPanel, UploadsList, ColorwaysPanel) in the advanced editor's inspector and in the design editor's library tabs Fabrics (colorways), Prints (the selected piece's print and logos) and Uploads (v2 03's placeholders replaced; its unit and browser checks updated). Text in English and Vietnamese; new Vietnamese terms are in ticket 39's "Terms added for v2 ticket 11" (to review).
- **Size:** first load +66.3 KB gzip (+43.5 KB brotli): the wasm +58.0 KB gzip, the JS +6.7 KB gzip (README size table).
- **Not done:** prints and logos are not drawn in the 2D pattern view; a logo is placed with number fields, not by a drag on the 3D garment; a print's transparent parts are opaque in the glTF.
- **Checks run:** `cargo fmt`, `cargo clippy --workspace --all-targets -D warnings`, `cargo test` of engine, avatar, render, web; app vitest (all files) and svelte-check; browser: the four checks of `browser-test-look.mjs`, and, as the renderer changed, "Export glTF (ticket 20)", "without WebGPU (no adapter)" and "Fabric (ticket 18): a library fabric on a piece" (all pass). Not run: `check:all`.

