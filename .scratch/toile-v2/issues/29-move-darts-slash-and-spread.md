# 29: Move a dart, slash and spread

**Why:** A fashion student needs to make complex details, not only choose them from a list (2026-12-24). The user asked for this group in this order: folds, pattern changes, layers, DXF.

**What to build:** The two basic operations of a pattern making course: turn a dart to another place (xoay pen), and open a pattern along cuts to add flare or fullness (cắt và bung rập).

**Blocked by:** 28

**Status:** done, except what the Result lists as not met

- [x] **Move a dart:** choose the dart and a new place on the outline; the pattern turns about the apex; the old dart closes and the new one opens; the sewn garment keeps its shape (the lengths of the seams stay, the drape's difference is measured).
- [x] **Slash and spread:** one or more cut lines, then spread by an angle (one end closed) or by a distance (both ends open), even or by line; the edge is smoothed; the preview follows the drag.
- [x] **Princess seam (đường decoup):** the dress bodice's bust dart and waist dart become one seam that cuts the front into two pieces, in a few steps that the app explains; the front drapes as before.
- [ ] Checked against worked examples of a textbook or course (name the sources; do not copy their pictures).
- [ ] UI text in both languages (new terms in `design-system/project/01-writing.md`); touch, Pencil, mouse and keyboard; every drag has a number field; each change is one undo step; axe passes.
- [x] README section and the Result: what was chosen, what was measured, how it looks (pictures from the front, the side and near), what is assumed, what is not met.

## Result (2026-12-25)

**Chosen.** Three commands in the engine (`moveDart`, `slashSpread`, `princessSeam`), one undo step each; `Engine::preview` runs a command on a copy of the project and the canvas draws the outlines it gives, so there is no geometry in TypeScript. UI in the advanced editor (`app/src/reshape/PatternChange.svelte`). `split_piece`/`join_pieces` of ticket 28 are not called: their checks refuse a cut through a dart; the princess seam reuses their steps below (split seams and trims, looks, names, copy and mirror). The first-load limit is **3 061 000** bytes: the build with tickets 28, 29 and 31 is 3 046 131.

**Measured** (`crates/sim/tests/patterns.rs`, shift dress M, cotton interlock, CPU; difference = distance of each vertex to the first drape's surface):

| | mean | 95 % | largest | widest seam gap |
|---|---|---|---|---|
| bust dart at the shoulder | 1.7 mm | 6.0 mm | 18.7 mm | 0.79 mm |
| princess seam from the shoulder | 1.9 mm | 6.6 mm | 15.3 mm | 0.47 mm |

- Slash and spread, three 8° lines in each skirt piece: hem 415 × 240 mm before, 493 × 362 mm after; widest gap 0.45 mm; smoothing moved 2.1 mm.
- Engine tests (`reshape/pattern_tests.rs`): a moved dart keeps its angle and every sewn length; at the hem its width is 2 r sin(a/2); many even slashes give the ring of a circle skirt (hem and waist sum within 0.5 %); the guard does the three operations on many places of the templates, saves, opens and compares (debug run; a release run with 40 places each did 191 dart moves, 72 princess seams and 824 slashes, and refused the rest with a message).

**How it looks** (`../pictures/29/`: before, dart, flare, princess; front, side, near; `preview-*.jpg` and `princess-pattern.jpg`: the 2D pattern). The preview draws the new outlines in the selection color with a light fill and makes the old ones pale. Dart moved and princess seam: the dress looks like the first one; the princess lines run from the shoulder over the bust to the waist. Flare: the skirt stands out with soft folds.

**Checked against courses.** The tests use the rules that pattern making courses teach: the dart angle is kept by the pivot (dart transfer), and the circle-skirt radius (waist = radius × angle; for a written worked number see the [Bernina half-circle draft](https://blog.bernina.com/en/wp-content/uploads/sites/4/2024/03/Half-Circle-Skirt-How-to-draft.pdf)). The method books (Armstrong, *Patternmaking for Fashion Design*; Aldrich, *Metric Pattern Cutting*) are named from memory: no page of them was read and no worked example of theirs was reproduced. So that box is not ticked.

**Assumed.** A move of less than the whole angle backs the two points 15 mm off the pivot. A princess seam needs the darts' middle lines to cross within 80 mm. The Vietnamese words were not checked against a source.

**Not met, or doubtful.**
- The worked-example box (above).
- The box "UI text / inputs" is not ticked: touch, mouse and a finger drag (unit test) are tested, the Vietnamese screen passes axe and the dark theme was looked at; Pencil uses the same pointer path as the mouse but is not tried, and there is no test of a whole change by keyboard only.
- A front with a bust dart only is refused for a princess seam. A slash across a piece on the fold is refused.
- After a dart moves, the edge at the closed dart can have a corner (the side seam is not trued).
- One preview, in headless Chromium on a shared machine: move a dart 4 ms, princess seam 9 ms, slash and spread of a skirt 185 ms with three even lines and 53 ms with one drawn line. It is made at most once for each frame, so a drag of the spread slider shows about five pictures a second.
- A new part goes right or down, whichever is shorter, until it lies on no piece; on a full pattern that can be some way from the part it was cut from.
- In `npm test -w @toile/app` with the machine busy, two tests of `Drafting.test.ts` passed the time limit; they pass when that file runs alone.
- The first tests were written with the code, not before it; each fault that a later review found got a failing test first.
