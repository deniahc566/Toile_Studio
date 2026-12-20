# 50: Duplicate, rotate, mirror and move pieces

**What to build:** Pattern makers copy, turn and mirror pieces all the time; the engine has no command for it (gap list, item 1). Add them, and a linked symmetric copy (CLO: Clone Pattern with linked editing). The user asked for the whole gap list to be ticketed and queued (2026-12-17; `.scratch/toile-mvp/gap-list.md`).

**Blocked by:** See the queue in HANDOFF.md.

**Status:** parked (v2 pivot, 2026-12-20: `docs/product-v2.md`; an Advanced-layer or later feature).

- [ ] Commands, one undo step each: duplicate pieces (with their marks, allowance, fabric; offset so the copy is visible), rotate by an angle (90° steps and any angle, about the piece's centre or a point), mirror (horizontal, vertical), move by dx, dy (mm). In the Edit menu, the pieces list context menu and the inspector, with shortcuts (say which).
- [ ] Linked symmetric copy: a mirrored copy whose outline edits follow the original (and the other way), until the user unlinks it; seams can be sewn between the two (as a sleeve pair).
- [ ] The 3D placement of a copy: unplaced, or placed on the mirrored point (left/right) when the original is placed.

- [ ] UI text in both languages (ticket 39: keys in `en.ts` and `vi.ts`, its rules and glossary; a new term goes into the glossary's "Terms added" table with its source). Touch, Pencil and keyboard (tickets 06, 23; the draft buttons of 43). Every drag has a NumberField.
- [ ] A change of the project file goes with a new file version, a migration and fixture tests (only if the ticket saves something new).
- [ ] Tests (engine, UI) and browser checks; README section with what was chosen and measured. Tick boxes only when met; say plainly what is not.
