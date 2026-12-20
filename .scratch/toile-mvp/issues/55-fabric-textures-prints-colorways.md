# 55: Fabric textures, prints and colorways

**What to build:** Today a fabric has one color (gap list, item 6). The user asked for the whole gap list to be ticketed and queued (2026-12-17; `.scratch/toile-mvp/gap-list.md`).

**Blocked by:** See the queue in HANDOFF.md.

**Status:** replaced by v2 ticket 11 (`.scratch/toile-v2/issues/`, 2026-12-20). Read this ticket for its research; build the v2 ticket.

- [ ] A fabric can have an image texture (repeat size in mm, offset, angle following the grainline; from a file the user picks) and an optional normal map; drawn in 3D with the UVs of the glTF export (ticket 20: 1 UV unit = 1 m of fabric) and on WebGL2 (40).
- [ ] Prints and logos: an image placed on a piece (position, size, angle in 2D), drawn in 2D and on the cloth in 3D, exported in glTF.
- [ ] Colorways: a project has several colorways; each sets the color/texture of each fabric and print; switch the active one; the glTF export writes the active one (or all, say which).
- [ ] Images stay small: size limits and compression (say which), saved in the project file (version change) or as separate assets in OPFS (say which and why).

- [ ] UI text in both languages (ticket 39: keys in `en.ts` and `vi.ts`, its rules and glossary; a new term goes into the glossary's "Terms added" table with its source). Touch, Pencil and keyboard (tickets 06, 23; the draft buttons of 43). Every drag has a NumberField.
- [ ] A change of the project file goes with a new file version, a migration and fixture tests (only if the ticket saves something new).
- [ ] Tests (engine, UI) and browser checks; README section with what was chosen and measured. Tick boxes only when met; say plainly what is not.
