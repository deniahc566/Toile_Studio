# 44: Change the mannequin's measurements

**What to build:** The user asks to change the mannequin's measurements (2026-12-17). Today the mannequin is fixed: 1.75 m, bust 88 cm, waist 70 cm, hip 96 cm (`crates/avatar/src/mannequin.rs`, a signed distance built from a torso table; `assets/mannequin.glb` is made from it by `make-mannequin`, and the body field of ticket 15 is made from the same `distance` at run time in a worker). The user sets height, bust, waist and hip for the project; the 3D view, the collision body, the placement points and the cloth follow.

**Blocked by:** None.

**Status:** ready-for-agent

- [ ] The project has mannequin measurements: height, bust, waist and hip (cm; defaults the ones of today, so an old project looks the same). They are saved in the project file and are one undo step per change ("Change mannequin"). The project file goes to version 11 with a migration from 10 and fixture tests (version 10 opens with the defaults).
- [ ] UI: a Mannequin section (inspector, when no piece is selected, or the 3D pane; choose and say why) with four NumberFields with units and ranges (say what you chose, e.g. height 150–195 cm, bust 76–124, waist 56–112, hip 82–128), and Reset to default. Errors in STE and in Vietnamese (ticket 39: keys in both catalogs, its glossary: "manơcanh", "số đo"). Optional, only with a checked source: size presets (a standard size table) — else leave them out and say so.
- [ ] The shape: the measurements change the torso table (the cross-sections at the bust, waist and hip lines scale to the new girths; heights scale with the height; arms, legs, neck and head follow) with no kinks; the girth measured on the generated mesh at each line is within 1 cm of the value set, and the height within 0.5 cm. Native tests.
- [ ] Run time: the mesh is made in wasm (in a worker if it takes more than 50 ms; measure), not only from the static `mannequin.glb` (keep that file for the default if it saves start-up time). The body field is made again for the new shape (the body worker of ticket 29); the placement points (`arrange.rs`) and their wrap cylinders follow the shape; placed pieces move with their points. A cloth that simulates is built again on the new body (or carried, with `Body::push_out`), with no vertex inside the body.
- [ ] The CPU path without WebGPU (ticket 41: the cloth worker gets the new body field) and the WebGL2 drawing (ticket 40) work the same. CPU and GPU solvers unchanged (the browser test's max difference 0 m).
- [ ] Browser checks: change each measurement, the mannequin and the placement markers move, undo and redo, a reload keeps it, the sample bodice simulates to rest on a larger mannequin with no vertex inside; the first-load size grows by at most 50 KB gzip (README size table).
- [ ] README: a section with what was chosen and measured (times to make the mesh and the field, sizes).
