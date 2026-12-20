# 51: Measure in 2D and on the 3D garment

**What to build:** Pattern makers check lengths and girths all the time (gap list, item 2). Today only a segment length shows. The user asked for the whole gap list to be ticketed and queued (2026-12-17; `.scratch/toile-mvp/gap-list.md`).

**Blocked by:** See the queue in HANDOFF.md.

**Status:** parked (v2 pivot, 2026-12-20: `docs/product-v2.md`; an Advanced-layer or later feature).

- [ ] 2D: a Measure tool: the distance between two points (straight), the length of a path along the outline or an internal line between two points, the angle at a point; the results stay as dimension marks on the canvas (saved with the project) until deleted. Values in mm with a decimal comma in Vietnamese.
- [ ] 3D: the girth of the garment at a height (a horizontal cut of the cloth: chest, waist, hip lines of the mannequin, and any height the user sets), the ease (girth of the garment minus the mannequin's girth at that line), and the gap between the cloth and the body at a picked point. On the CPU path (41) too.
- [ ] A POM list (points of measure) per project: name, what is measured, the value in 2D and in 3D; ticket 61 (tech pack) will print it.

- [ ] UI text in both languages (ticket 39: keys in `en.ts` and `vi.ts`, its rules and glossary; a new term goes into the glossary's "Terms added" table with its source). Touch, Pencil and keyboard (tickets 06, 23; the draft buttons of 43). Every drag has a NumberField.
- [ ] A change of the project file goes with a new file version, a migration and fixture tests (only if the ticket saves something new).
- [ ] Tests (engine, UI) and browser checks; README section with what was chosen and measured. Tick boxes only when met; say plainly what is not.
