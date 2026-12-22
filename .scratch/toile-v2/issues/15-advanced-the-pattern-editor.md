# 15: Advanced: open a design in the pattern editor

**What to build:** The MVP's editor is the Advanced layer:
- Advanced › Edit pattern opens a design's pieces in the pattern editor (draw, points, seams, fold, notches, darts and pleats of 47, layers of 46, placement, fabrics, mesh).
- Before the first edit the app says that the design will leave its template, and the user confirms. The design then keeps its pieces, not its recipe.
- Undo goes back to the template design.
- A detached design shows in the strip like the others.

**Blocked by:** 03

**Status:** done, to review: boxes 1, 2 and 4 are met; box 3 is checked in part (see Result)

- [x] Advanced › Edit pattern opens the editor with the design's pieces; the first change asks to detach; Cancel changes nothing.
- [x] After detaching, the design is plain pieces in the file and the template options are gone from the toolbar; undo restores the template design.
- [ ] The MVP's browser checks still pass inside Advanced.
- [x] An MVP project opens as one detached design.

## Result

Branch `worktree-agent-a28b3acbc89aa76bb` (2026-12-22), with ticket 05 merged in (file version 17; this ticket does not change the format). README: "The advanced editor and the template (v2, ticket 15)".

**What it is**
- The design editor's Advanced button is a menu with **Edit pattern**: it opens the design's pieces in the MVP's editor, on the 2D tab.
- **One gate** for every command (`app/src/design/detach.svelte.ts`, in `EngineStore`): before the first change that takes a live design off its template, the app asks "Leave the template?". Cancel changes nothing. It covers both editors, so also a drag, a key or the context menu in the design editor's pattern view, which detached without a word before.
- The engine says which commands need the question (`Engine::detaches_design`, a try on a copy of the project). No new command: `Engine::apply_off_template` is the confirmed change.
- A new seam on a live design now takes it off the template (before, the next remake dropped the seam).
- A drag that ends where it started keeps the design on its template.
- A detached design shows in the strip under its own name; the toolbar has the fabric only; the Details tab and the Design panel say that the pattern was edited.
- An MVP file opens as one detached design (ticket 01's migration) and asks nothing.

**Choices to check**
- **Draw asks too**, although a new piece joins no design and a remake keeps it. After the yes, the shown design leaves its template; the drawn piece stays outside it.
- **A drag** shows its change while the pointer is down. At the release the pieces go back and the question comes; the yes does the drag again as one undo step.
- The file keeps a detached design's recipe as a record (`detached: true`, ticket 01). Nothing drafts from it.
- Undo gives the template design back while the undo history has the step. The history is not saved, so it is gone after a reload.

**Numbers**
- Rust: `toile-engine` 324 tests and 1 size chart test, `toile-web` 35; `cargo fmt` and `cargo clippy -D warnings` of the two crates are clean.
- App: vitest 501 tests in 60 files (26 new in `detach.test.ts`); svelte-check 0 errors, 0 warnings.
- Browser, new (`browser-test-advanced.mjs`): 2 checks pass (mouse and keyboard in English; touch in Vietnamese, the question's targets, axe).
- Browser, after the merge of ticket 05: the 2 Details checks of ticket 05, the 5 checks of ticket 03, v2 ticket 01, the Model tab, the male body and the 3 pattern PDF checks pass.
- Browser, MVP checks, before the merge of ticket 05: Draw piece 3, edit points and curves and undo 5, Sew 6, internal line, notch and grainline 2, fold 4: 20 pass.
- Three older checks changed with the behaviour: the Advanced button needs "Edit pattern" after it (two browser checks and `home.test.ts`), and `DesignPanel.test.ts` answers the question.

**Not met or not done**
- Box 3: only the MVP checks above were run, not all of them; CI runs the rest after the merge. They open `#/advanced` on projects with no live design, where the gate does nothing.
- Not checked on a real iPad.
- The new Vietnamese terms have no checked source (`design-system/project/01-writing.md`).
