# 54: Elastic, shirring, fusing and fabric shrinkage

**What to build:** Waistbands, cuffs and gathered parts need elastic and shirring; collars and facings need fusing; real fabrics shrink (gap list, item 5). The user asked for the whole gap list to be ticketed and queued (2026-12-17; `.scratch/toile-mvp/gap-list.md`).

**Blocked by:** See the queue in HANDOFF.md.

**Status:** parked (v2 pivot, 2026-12-20: `docs/product-v2.md`; an Advanced-layer or later feature).

- [ ] Elastic on an edge or line: the rest length of that edge is shortened by a ratio, so it gathers (a waistband, a cuff); the ratio in the inspector.
- [ ] Shirring / gathering: an edge sewn to a shorter edge gathers evenly (ease), or an internal line with a shorter rest length; the 3D shows the gathers.
- [ ] Fusing / interfacing: a piece or part gets a fusing that adds bending stiffness (a factor or a fusing preset); saved with the project.
- [ ] Shrinkage: a fabric has a shrinkage in warp and weft (%); the cloth's rest shape is scaled by it (the pattern does not change).
- [ ] All solver changes stay equal on CPU and GPU; the lab tests still pass.

- [ ] UI text in both languages (ticket 39: keys in `en.ts` and `vi.ts`, its rules and glossary; a new term goes into the glossary's "Terms added" table with its source). Touch, Pencil and keyboard (tickets 06, 23; the draft buttons of 43). Every drag has a NumberField.
- [ ] A change of the project file goes with a new file version, a migration and fixture tests (only if the ticket saves something new).
- [ ] Tests (engine, UI) and browser checks; README section with what was chosen and measured. Tick boxes only when met; say plainly what is not.
