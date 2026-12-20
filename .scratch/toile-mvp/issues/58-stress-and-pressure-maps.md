# 58: Stress and pressure maps

**What to build:** Ticket 33 has the strain map. Add the stress map (force in the cloth) and the pressure map (the cloth pressing on the body), and contact points (gap list, item 9). The user asked for the whole gap list to be ticketed and queued (2026-12-17; `.scratch/toile-mvp/gap-list.md`).

**Blocked by:** See the queue in HANDOFF.md.

**Status:** parked (v2 pivot, 2026-12-20: `docs/product-v2.md`; an Advanced-layer or later feature).

- [ ] Stress map: per slot the membrane stress (N/m) from the fabric law (the same as the solver), with its own scale and legend; GPU kernel = CPU reference (difference 0), and on the CPU path (41).
- [ ] Pressure map: per contact the pressure of the cloth on the body (kPa), shown on the cloth (or the body: say which), with a legend; zero where the cloth does not touch.
- [ ] A switch between Strain, Stress, Pressure (the View menu and the 3D pane), saved on the device as the fit map is (ticket 33). Both languages.

- [ ] UI text in both languages (ticket 39: keys in `en.ts` and `vi.ts`, its rules and glossary; a new term goes into the glossary's "Terms added" table with its source). Touch, Pencil and keyboard (tickets 06, 23; the draft buttons of 43). Every drag has a NumberField.
- [ ] A change of the project file goes with a new file version, a migration and fixture tests (only if the ticket saves something new).
- [ ] Tests (engine, UI) and browser checks; README section with what was chosen and measured. Tick boxes only when met; say plainly what is not.
