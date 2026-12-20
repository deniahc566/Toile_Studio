# 60: Tech pack, BOM, POM and a cutting marker

**What to build:** Factories need documents and the fabric use (gap list, item 11). The user asked for the whole gap list to be ticketed and queued (2026-12-17; `.scratch/toile-mvp/gap-list.md`).

**Blocked by:** See the queue in HANDOFF.md.

**Status:** replaced by v2 ticket 13 (the marker is parked) (`.scratch/toile-v2/issues/`, 2026-12-20). Read this ticket for its research; build the v2 ticket.

- [ ] Tech pack: a printable document (PDF or a print page) with the cover (design system: tech pack cover), the 3D views (front, back, side), the pieces with their measurements, the seams, the fabrics and colorways (55), the trims (53), the POM table (51) and the sizes (49).
- [ ] BOM: the list of fabrics and trims with their amounts (fabric area per piece and size).
- [ ] Marker: lay out the pieces of a size (or several sizes) on a fabric width, with the grainline kept (rotation 0/180°, or free on knits), and report the length and the efficiency (%); export it (DXF of ticket 48 or PDF).

- [ ] UI text in both languages (ticket 39: keys in `en.ts` and `vi.ts`, its rules and glossary; a new term goes into the glossary's "Terms added" table with its source). Touch, Pencil and keyboard (tickets 06, 23; the draft buttons of 43). Every drag has a NumberField.
- [ ] A change of the project file goes with a new file version, a migration and fixture tests (only if the ticket saves something new).
- [ ] Tests (engine, UI) and browser checks; README section with what was chosen and measured. Tick boxes only when met; say plainly what is not.
