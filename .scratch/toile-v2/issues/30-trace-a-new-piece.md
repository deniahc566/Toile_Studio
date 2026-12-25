# 30: Trace a new piece from others

**Why:** A fashion student needs to make complex details, not only choose them from a list (2026-12-24). The user asked for this group in this order: folds, pattern changes, layers, DXF.

**What to build:** Draw a piece from parts of pieces that exist: a facing from the neckline and the shoulder, a pocket bag, a yoke, a lining.

**Blocked by:** 28

**Status:** done

- [x] **Trace:** choose edges and inner lines of one or more pieces, close the outline with lines where it is open: a new piece, with the grain of the first one.
- [x] **Offset** an edge or a line by a distance (a facing 5 cm wide in two steps); **round a corner** with a radius.
- [x] The new piece can be sewn to the one it came from at once ("Sew to its source"), and it says where it came from; it does not follow later changes of the source (say so in the app).
- [x] Tried on three tasks: a neck facing for the T-shirt, a yoke for the skirt, a pocket bag.
- [x] UI text in both languages (new terms in `design-system/project/01-writing.md`); touch, Pencil, mouse and keyboard; every drag has a number field; each change is one undo step; axe passes.
- [x] README section and the Result: what was chosen, what was measured, how it looks (pictures from the front, the side and near), what is assumed, what is not met.

## Result (2026-12-25)

**Built.** One panel, "Trace a new piece", in the way of ticket 29: facing band or chosen lines, a distance per line, live preview, "Sew to its source" (on by default), provenance note on the piece. "Round the corner" is a field and a button on a selected point. File version 21.

**Tried in the browser** (`app/scripts/browser-test-trace.mjs`, 3 checks pass): a neck facing of the T-shirt (front and back across the shoulder, 50 mm), a yoke and a pocket bag of the A-line skirt from drawn inner lines. The garments came to rest after each with the largest seam gap 0.88 mm or less. A rounded hem corner; axe in the panel in English and Vietnamese.

**Looks** (`../pictures/30/`): the flat pieces are as a pattern maker draws them (the waist dart is closed in the yoke). In 3D the garment looks as before, from the front, side, back and near, because a traced piece is not placed.

**Chosen.** A traced piece gets no 3D placement. Measured: a yoke placed 4 mm behind its source and sewn rested with a seam 61 mm open. A facing from two pieces, placed flat, stood up past the head.

**Measured size.** First load 3 083 467 bytes after gzip, about 37 kB more (limit raised to 3 099 000).

**Assumed.** 8 mm reach for inner lines that stop short; 6 mm largest difference between two edges that are laid together. The Vietnamese terms are not checked with a source.

**Not met, or weak.**
- A traced piece is not seen in 3D, so "its 3D place behind the source" is not there.
- The new piece does not get the inner lines of its source.
- "Sew to its source" is a switch at trace time only; later, the person sews by hand.
- A rounded sewn corner leaves the two edges of the seam unequal (7.5 mm at the T-shirt hem, 30 mm radius).
- A line that misses the outline by more than 8 mm gives "more than one outline", which does not say which line.
- Seen, not from this ticket's code as far as checked: with two inner lines that cross on the skirt front, the front was not on the body after the next change (1 071 vertices instead of about 2 000).
- Pencil and a real touch device were not tried; touch was Chromium's emulation.

