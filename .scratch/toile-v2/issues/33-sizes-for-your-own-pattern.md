# 33: Sizes for your own pattern (grading)

**Why:** The user wants Toile to come near Clo3D here too (2026-12-24: "still to be done"), for a fashion student and for pictures that sell.

**What to build:** A template drafts every size itself. A pattern that a student draws or changes by hand has one size. Give it more (nhảy cỡ). From MVP ticket 49.

**Blocked by:** 28

**Status:** done but for the tech pack and a try with a Pencil

- [x] A size table for a detached or drawn pattern; each outline point moves by a step (x, y) per size; steps typed, dragged, or copied from another point or piece; a nest view shows all sizes over each other.
- [x] A detached design starts with the steps that its template gave, so nothing is lost at the detach.
- [x] Seams stay matched in every size; a mismatch is shown with its length.
- [ ] The 3D view, the pattern PDF, the DXF (ticket 31) and the tech pack take every size.
- [x] Saved (the next free file version, a migration and a fixture).
- [ ] UI text in both languages (new terms in `design-system/project/01-writing.md`); touch, Pencil, mouse and keyboard; each change is one undo step; axe passes.
- [x] README section and the Result: what was chosen, what was measured, how it looks (pictures from the front, the side and near), what is assumed, what is not met.

## Result (2026-12-25)

**Built.** A panel "Sizes" in the Advanced editor, and a size choice in the design editor's toolbar for a pattern with a list. File version 22 (ticket 24 on another branch also raises the version: renumber at the merge). The engine part is `crates/engine/src/grade.rs` and `piece/grade.rs`.

**Chosen.**
- The pieces are drawn in the base size. Each point has a step for each size; each curve handle has a correction for each size. So an edit of the pattern is an edit of all sizes, and undo is as before.
- At the detach the steps come from the template's drafts, lined up on the fold (or the grain center) and the top.
- A new point gets the exact split of every size. A point without a step does not move, except in darts, pleats and inner lines, which follow the outline around them.
- The 3D view reads a copy of the project in the shown size. Another size drapes from its placement: carried over from the size before, the XL T-shirt kept a seam 96 mm open.
- With a size other than the base on the avatar, a drag of a selected point is its step, not a change of the pattern.

**Measured.**
| What | Result |
|---|---|
| Detach, every template at base M and XL, default options: largest distance from the template's own draft in S to XL | 0.001 mm (test limit 0.05 mm) |
| T-shirt graded by hand, S and XL, at rest in the browser (software GPU) | largest seam gap 0.50 and 0.44 mm |
| Shift dress, bust dart moved to the shoulder, each size | every seam fits (before the per-size turn: up to 6 mm open) |
| Shift dress, slash by 9 degrees: the opened seam | 60.9 to 64.8 mm in S to XL, 62.5 mm in M |
| First load | 3 133 126 bytes after gzip; limit raised from 3 107 000 to 3 145 000, about 30 000 bytes of it the engine's .wasm |

**Looks** (`../pictures/33/`): `nest.jpg` (T-shirt, XL strong), `tshirt-S-front-side-near.jpg`, `tshirt-XL-front-side-near.jpg`, `ipad-vi.jpg` (a drawn piece, Vietnamese, iPad size). The S and XL shirts lie on their bodies like the template's M; no torn or open seam was seen.

**Assumed.** Up to 12 sizes. A step is mostly the same from size to size. The Vietnamese terms are not checked with a source.

**Not met, or weak.**
- **The tech pack does not take a graded pattern.** It needs the flats of a template and refuses every design off its template, as before.
- A design that left its template before this ticket has no sizes; **Add sizes** gives it steps of zero.
- A slash opened by an angle turns each size about the base size's closed end, so the opened edges differ by a few mm between sizes (table above). A princess seam was tried only for save and open, not for the fit of each size.
- A notch keeps its share of its edge in every size. The handle corrections of a size cannot be edited by hand.
- The PDF has 6 line styles; with more sizes they repeat.
- Nest handles show for selected points only, on the drawn half of a folded piece.
- Apple Pencil, a real iPad and Safari were not tried; the browser check dragged with a mouse in a touch window.
- Most engine tests were written after the code, not before it.
