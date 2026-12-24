# 56: Advanced pattern tools

**What to build:** Trace, offset, cut and join, fillet, slash and spread, seam-allowance corner types and notch types (gap list, item 7; CLO: Trace with Fill/Trim/Slice, Extend/Trim, Align Points, Slash & Spread). The user asked for the whole gap list to be ticketed and queued (2026-12-17; `.scratch/toile-mvp/gap-list.md`).

**Blocked by:** See the queue in HANDOFF.md.

**Status:** replaced by v2 tickets 28, 29 and 30, but for the allowance corners and notch types (parked)

- [ ] Offset an outline or a line (a new piece or line at a distance), trace a new piece from parts of existing outlines and internal lines.
- [ ] Cut a piece along an internal line into two pieces (seams and marks follow), and join two pieces along a seam into one.
- [ ] Fillet (round a corner with a radius), extend/trim a line to another, align points (horizontally, vertically).
- [ ] Slash and spread: open a piece along a line by an angle or a distance about a pivot (rotate a dart, add flare).
- [ ] Seam-allowance corner types (square, mitered, mirrored/folded back) per corner; notch types (slit, T, V) per notch.

- [ ] UI text in both languages (ticket 39: keys in `en.ts` and `vi.ts`, its rules and glossary; a new term goes into the glossary's "Terms added" table with its source). Touch, Pencil and keyboard (tickets 06, 23; the draft buttons of 43). Every drag has a NumberField.
- [ ] A change of the project file goes with a new file version, a migration and fixture tests (only if the ticket saves something new).
- [ ] Tests (engine, UI) and browser checks; README section with what was chosen and measured. Tick boxes only when met; say plainly what is not.
