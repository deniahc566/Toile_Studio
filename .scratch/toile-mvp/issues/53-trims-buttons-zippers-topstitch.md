# 53: Buttons, buttonholes, zippers, topstitching

**What to build:** Garments need closures and stitching (gap list, item 4; CLO: Buttons along outline, Buttonholes, Zipper tool, Topstitch, Puckering). The user asked for the whole gap list to be ticketed and queued (2026-12-17; `.scratch/toile-mvp/gap-list.md`).

**Blocked by:** See the queue in HANDOFF.md.

**Status:** replaced by v2 ticket 07 (`.scratch/toile-v2/issues/`, 2026-12-20). Read this ticket for its research; build the v2 ticket.

- [ ] Buttons and buttonholes: place along an edge or an internal line (count, spacing, offset), with a size and a simple 3D shape; a button holds its buttonhole in 3D (the two points are joined), so a front closes. Saved with the project.
- [ ] Zipper: between two edges, with a length; in 3D it joins the two edges along its length (closed or open) with a tape and a slider drawn; an invisible zipper option.
- [ ] Topstitch: along an edge or line, with an offset, stitch length and count of rows; drawn on the cloth in 3D (a line texture or thin geometry: say which) and in 2D; puckering optional (say if left out).
- [ ] Binding/piping optional (say if left out). glTF export includes the trims as their own meshes.

- [ ] UI text in both languages (ticket 39: keys in `en.ts` and `vi.ts`, its rules and glossary; a new term goes into the glossary's "Terms added" table with its source). Touch, Pencil and keyboard (tickets 06, 23; the draft buttons of 43). Every drag has a NumberField.
- [ ] A change of the project file goes with a new file version, a migration and fixture tests (only if the ticket saves something new).
- [ ] Tests (engine, UI) and browser checks; README section with what was chosen and measured. Tick boxes only when met; say plainly what is not.
