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

## Result (2026-12-25, after review)

**Built.** One panel, "Trace a new piece", in the way of ticket 29: facing band or chosen lines, a distance per line, live preview, "Sew to its source" (on by default), provenance note on the piece. "Round the corner" is a field and a button on a selected point, with "Round the sewn corner too" where a seam ends there. File version 21. Inner lines that cross are now split by the mesher (older fault: the piece left the 3D view); pieces without crossings mesh as before.

**Tried in the browser** (`app/scripts/browser-test-trace.mjs`, 3 checks): a neck facing of the T-shirt (front and back across the shoulder, 50 mm), a yoke and a pocket bag of the A-line skirt from drawn inner lines, a rounded hem corner, axe on the panel in English and Vietnamese. The garments came to rest after each with seam gaps under 1 mm.

**Looks** (`../pictures/30/`; `facing-placed-shows-through.jpg` is why a facing is not placed): the flat pieces are as a pattern maker draws them (the waist dart is closed in the yoke). In 3D, with the yoke or the pocket bag inside the skirt, the skirt looks as before from the front, side, back and near.

**3D place, measured again with the seams right.** The first version twisted every seam to the source (the cause of the 61 mm it reported).
| Traced piece | Placed 4 mm inside and sewn | So |
|---|---|---|
| yoke, pocket bag (one source, two seams or more) | rests, gaps under 1 mm, nothing shows | placed |
| neck facing of the front alone (one seam) | rests (gap 0.49 mm), but its free edge shows through the shirt near the neck | not placed |
| neck facing, front and back | still moving at the check's time limit, one seam 96 mm open, shows through | not placed |

A piece that is not placed: the trace panel says why, the placement panel warns that placing it by hand can make it show through, and the 3D view does not ask to place it.

**Measured size.** First load 3 092 251 bytes after gzip with ticket 19 merged (limit 3 107 000). Trace and round added about 37 kB in the first version.

**Assumed.** 8 mm reach for inner lines that stop short, a short line named up to 100 mm; 6 mm largest difference between two edges that are laid together. The Vietnamese terms are not checked with a source.

**Not met, or weak.**
- A facing has no 3D place, so "its 3D place behind the source" is met for yokes and pocket bags only. A facing needs the contacts between two sewn pieces of ticket 25.
- The placing rule is a rule from three measured cases, not a test of each drape: two seams from one source can still lie badly.
- The new piece does not get the inner lines of its source.
- "Sew to its source" is a switch at trace time only; later, the person sews by hand.
- "Round the sewn corner too" uses the same radius: where the partner's corner has another angle, the two edges can still differ; the seam list shows it.
- A compact form of `TracePart` was not tried.
- Pencil and a real touch device were not tried; touch was Chromium's emulation.
