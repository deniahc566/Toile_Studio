# 31: Export the pattern as DXF

**Why:** A fashion student needs to make complex details, not only choose them from a list (2026-12-24). The user asked for this group in this order: folds, pattern changes, layers, DXF.

**What to build:** A pattern goes to Clo3D or to the software of a school or a factory as a DXF file (AAMA, and ASTM D6673 if it is little more). From MVP ticket 48; its import part is not asked for and stays parked.

**Blocked by:** none

**Status:** done (2026-12-25), not tried in other pattern software

- [x] Export › Pattern (DXF), in the design editor and in Advanced: one size, or every size of the chart; each piece a block with its name, size, cut count, cut line, sew line, inner lines, notches, grain, fold line and darts, in mm, on the standard's layers. The layer table is in the README with its source, and what could not be checked is marked.
- [x] Curves as points with an error under 0.05 mm (say how many points a piece has); corners marked as the standard asks.
- [x] The file is read back by a reader that is not ours (for example `ezdxf`, in a check outside the app) with no error, and the lengths and areas agree within 0.1 mm and 0.1 %.
- [x] **Not claimed without a try:** that Clo3D or Gerber opens it. Somebody who has one of them can try the file; the ticket says how.
- [x] Texts in the file are safe for old software (ASCII piece names beside the Vietnamese ones, if the standard has no Unicode).
- [ ] UI text in both languages (new terms in `design-system/project/01-writing.md`); touch, Pencil, mouse and keyboard; every drag has a number field; each change is one undo step; axe passes.
- [x] README section and the Result: what was chosen, what was measured, how it looks (pictures from the front, the side and near), what is assumed, what is not met.

The box "UI text in both languages…" is not ticked: the texts, the glossary, mouse, touch and axe are done; keyboard and Apple Pencil were not tried (the export changes nothing in the project: no drag, no undo step).

## Result (2026-12-25)

**Made.** Export pattern (DXF) in the design editor's Export menu and in Advanced › File: standard (AAMA, the default, or ASTM D6673) and sizes (this size or S–XL). R12 ASCII, mm. The writer is `app/src/pattern-dxf/` (TypeScript, from the PDF's `patternData`; no Rust change). Layer table, sources, choices: README, "Pattern DXF".

**Measured.**
- ezdxf 1.4.5 reads the files of the four templates (both standards, S, M, L, XL) and of a piece drawn on by hand: 0 audit errors; areas within 0.0033 %, outline lengths within 0.016 mm of the engine (`app/scripts/check-dxf.py`, not in CI).
- Curves: at most 0.0099 mm from the engine's true curves. Boundary points on a template piece: 4 to 240 (the hand-made check's pieces: 273 and 326).
- First load, by `check:size` (all that the service worker keeps): 2 962 397 → 2 967 838 B gzip (+5.4 KB: the on-demand dialog and writer 4.6 KB + 0.1 KB CSS, the main bundle +0.7 KB for the menu items and texts). The limit stays 2 975 000.

**How it looks** (`pictures/31/`): drawn by our own script from the files read with ezdxf, and once by ezdxf's drawing add-on. `shirt-m-layers`, `dress-m-layers` (black cut, blue dashed sew, magenta mirror, green grain, orange drill, squares turn points, grey curve points), `notch-darts-fold-near` (ASTM, with its validation copies), `t-shirt-all-sizes-ezdxf`, `dialog-touch`. The T-shirt's outlines were compared by eye with its pattern PDF: the same shapes. The drawings are flat, so there is no front or side view.

**How to try it** in Clo3D or another program: export the T-shirt and the A-line skirt, import as DXF (AAMA or ASTM) in mm. Check: piece count and names; fold pieces become whole; cut and sew lines; grain; the notch of the skirt's back (zip); S–XL. Write here what the program shows.

**Assumed.** The texts of the two standards were not read. Least sure: the notch point's values (`30` depth, `39` width, `50` angle), layers 84/85/87, ASTM's two-part quantity, `$INSUNITS` in R12, buttons as drill holes, the threshold between a turn and a curve point (a corner: more than 30°, or its edges would leave a curve by more than 0.03 mm).

**Not met / to know.**
- Not opened in any pattern software.
- Darts are cut out of the piece (as in the PDF): no drill hole at the apex. The engine's cutting line makes a narrow notch or spike at a dart's mouth; a program may want a straight edge there.
- Texts of nested sizes overlap in a viewer that shows all blocks at once.
- A pair ("Left sleeve / Right sleeve") is one block with quantity 2, not two blocks.
- The words in the file are English also in the Vietnamese app.

