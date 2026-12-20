# 57: More mannequin measurements, bodies and poses

**What to build:** After ticket 44 (height, bust, waist, hip): more measurements, other bodies and poses (gap list, item 8; CLO: Avatar Editor, Flip Pose, animation). The user asked for the whole gap list to be ticketed and queued (2026-12-17; `.scratch/toile-mvp/gap-list.md`).

**Blocked by:** See the queue in HANDOFF.md.

**Status:** replaced by v2 ticket 02 (bodies) and 10 (poses) (`.scratch/toile-v2/issues/`, 2026-12-20). Read this ticket for its research; build the v2 ticket.

- [ ] More measurements: shoulder width, arm length, upper arm girth, neck girth, thigh girth, inseam, back length (say which and why), with a size table if a checked source exists (e.g. a national standard table).
- [ ] Bodies: a male and a child mannequin (made the same way as the female one, from a distance function and a table), chosen per project.
- [ ] Poses: arms down / A-pose / T-pose at least, and a walk cycle (a few seconds) that the cloth follows (the body field moves with the pose: say how, and what it costs on GPU and on the CPU path).
- [ ] Placement points follow the body and the pose.

- [ ] UI text in both languages (ticket 39: keys in `en.ts` and `vi.ts`, its rules and glossary; a new term goes into the glossary's "Terms added" table with its source). Touch, Pencil and keyboard (tickets 06, 23; the draft buttons of 43). Every drag has a NumberField.
- [ ] A change of the project file goes with a new file version, a migration and fixture tests (only if the ticket saves something new).
- [ ] Tests (engine, UI) and browser checks; README section with what was chosen and measured. Tick boxes only when met; say plainly what is not.
