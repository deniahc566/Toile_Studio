# 52: Tack, freeze, pin, and the fold angle of seams and internal lines

**What to build:** Collars, facings, plackets and pockets need a fold that holds, points held together, and parts that stay still while the rest drapes (gap list, item 3). The user asked for the whole gap list to be ticketed and queued (2026-12-17; `.scratch/toile-mvp/gap-list.md`).

**Blocked by:** See the queue in HANDOFF.md.

**Status:** parked (v2 pivot, 2026-12-20: `docs/product-v2.md`; an Advanced-layer or later feature).

- [ ] Tack: join two points of the cloth (or a point to the body) with a short spring, from the 3D view or 2D; delete it later. Saved with the project.
- [ ] Freeze a piece (it keeps its shape and position and still collides) and unfreeze; pin vertices in 3D (hold them in place) and unpin. Saved with the project; the solver change stays equal on CPU and GPU (`cpu.rs`/`energy.rs` = `solver.wgsl`).
- [ ] Fold angle: an internal line or a seam gets a fold angle (0–360°, 180 flat) and a strength; the hinges on it rest at that angle (a collar roll line, a placket edge, a turned seam). Equal on CPU and GPU; the lab tests still pass.
- [ ] Seam type: a turned seam (the two sides fold back, as a facing at a neckline) uses the fold angle.

- [ ] UI text in both languages (ticket 39: keys in `en.ts` and `vi.ts`, its rules and glossary; a new term goes into the glossary's "Terms added" table with its source). Touch, Pencil and keyboard (tickets 06, 23; the draft buttons of 43). Every drag has a NumberField.
- [ ] A change of the project file goes with a new file version, a migration and fixture tests (only if the ticket saves something new).
- [ ] Tests (engine, UI) and browser checks; README section with what was chosen and measured. Tick boxes only when met; say plainly what is not.
