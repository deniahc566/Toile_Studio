# 14: How it is drafted: the formula view

**What to build:** For students and tailors: the user opens "How it is drafted" for a design and sees the drafting steps of its template and details:
- each step's formula, in Vietnamese measurement names;
- its value for the current measurements;
- its source.

A step highlights its points and lines on the 2D pattern. Read-only in this ticket.

**Blocked by:** 03

**Status:** done

- [x] The steps of the T-shirt (and each template that exists then) show with formulas, values and sources; a value updates when a measurement changes.
- [x] Selecting a step highlights its points on the pattern; keyboard and screen-reader access; axe passes.
- [x] Text in the active language.

## Result

Advanced › "How it is drafted" in the design editor opens a panel beside the pattern. It lists the measurements and options, the values, the lengths taken from the pattern, the points and the curves of the T-shirt with its chosen details. Each step shows its formula in a tailor's words ("Vòng ngực / 4 + cử động ngực"), its value in cm for the current body and options, and its source: title and note, "Assumed" or "Not checked: read only in a search summary" where the file says so. A selected step marks its points and lines on the pattern. It is read-only: no command, no undo step, no change of the project file. The T-shirt is the one template on this branch.

**The engine's steps were not complete.** `Drafted.steps` had no curve formulas, no chosen table entry and no option default formulas. `Engine::drafting` (`crates/engine/src/design/steps.rs`) adds them; `template/eval.rs` did not change.

**From a step to the pattern's points.** The design piece is found by the drafted piece's key. In a live design, the start of outline segment `i` is the drafted point `i`, with the same name; a mirrored copy of a piece runs the other way. A point marks itself and the two lines at it. A curve marks its segment and ends. A length marks the edge. A measurement, option or value marks the points whose formulas use it (also through other values, not through other points), the lines beside them and the curves that use it.

**Behaviour to know.** The panel closes the library tab, so the pattern has room, and gives it back when it closes. Beside the panel, the pattern only pans and zooms. While a step is marked, the canvas does not draw the selection, the seams or the lengths; the selection stays.

**Numbers.** First load: +23.8 kB gzip (wasm +14.9 kB, JS +8.5 kB, CSS +0.4 kB), against a build of the branch before this ticket. Checks: Rust tests of engine, render and web; 511 vitest tests; svelte-check; clippy and fmt; the two browser checks of this ticket and those of tickets 03 and 15.

**Not met or not done.**
- Source titles are in Vietnamese in both languages, as their pages give them. The panel has no link to a source.
- The file format gives no source for an option's default; the panel says so.
- Notches, grain lines and seams are not steps.
- The unit of a value (cm, degrees or a ratio) comes from a rule on its name and formula, not from the template.
- No real screen reader was tried: the checks cover the names, the roles, the announced text, the keys and axe. The stacked layout under 760 px was not looked at.
- No Vietnamese source was checked for the new words (`design-system/project/01-writing.md`).
- A new template or detail must add `designValue.*`, `designPiece.*` and `designEdge.*` texts and the texts of its notes (`app/src/drafting/notes.ts`), and name its points with 1 to 3 letters. The tests fail if it does not. This applies to the skirt and dress of ticket 06 at the merge.
- Seen, not changed: at 1024 x 1366, touch, Vietnamese, two rows of the design toolbar are 6 px apart (the rule is 8 px), also before the panel opens.
