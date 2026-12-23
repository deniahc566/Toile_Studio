# 07: The shirt and its collars

**What to build:** A shirt template: a shirt collar with a stand, a button placket, cuffs, a yoke as an option. Collars as details (ticket 05) that other templates can take too: shirt, mandarin, Peter Pan. The collars are drafted from the neckline length.

Split on 2026-12-22 (it was too large for one agent): the trims (buttons, zips, topstitch) are ticket 17; pockets, ruffles, pleats, darts and slits are ticket 18.

**Blocked by:** 05, 06 (the same template files), 17 (the shirt's buttons)

**Status:** done; its two folded collars are ticket 21

- [x] The shirt at S–XL (women and men) and each collar on the templates it fits: closed outlines, matching seams (native tests).
- [x] The shirt with its collar and cuffs rests on the avatar with the seams closed (browser check).
- [x] The placket and the cuffs have their buttons (ticket 17).
- [x] Sources listed; assumed values marked.

## Review (2026-12-22, at the merge)

The numbers pass, the look does not: the shirt collar stands up around the jaw with a hole at the neck, and one half of the Peter Pan collar goes under the shirt. Both are out of the Details list (`"offered": false`) until ticket 21; the shirt starts with the mandarin collar, which looks right. What the Result below says about the start of the shirt is from before this.

## Result (2026-12-22)

**What it is.** A shirt template (cotton poplin) with its own card: two fronts, a yoke (or a plain back), a curved hem, long sleeves with cuffs, and three collars as details of the neckline: shirt collar with a stand, mandarin, Peter Pan. Sizes S to XL, women and men. The pattern PDF shows the button places and how many to cut.

**The front.** Two fronts that overlap by 1.5 cm past the center front, with a 3 cm placket grown on the front (a 4 cm allowance at the front edge: placket plus 1 cm; fold it back along the front edge). The solver has no openings, so the two front edges are sewn together in the drape: the draped shirt is 3 cm wider at the front than a buttoned one. Six buttons on the wearer's left front, one on the collar stand, one on each cuff. The PDF draws one front ("cut 2, one turned over") with the places for buttons and buttonholes.

**Collars.** Each is drafted from the neckline length of the template it is on.
- Shirt collar with a stand: shirt only. It buttons on an open front; the T-shirt and the dress have none.
- Mandarin and Peter Pan: shirt (with a button extension), T-shirt and shift dress (closed). On the T-shirt and the dress the neckline goes over the head only because they are knits; in a woven fabric they would need an opening.

**What the drape simplifies.** There is no fold line in the engine.
- The shirt collar is drafted as it lies, folded down. The two ends of the stand are not sewn to each other. In the app it stands out as a band near the jaw, its two ends are not quite even, and its points hardly show from the front. It reads as a collar, but not yet as a good one.
- The mandarin collar looks right.
- The Peter Pan collar passes the measured tests (at rest, seams under 1 mm, outside the body) but **does not look right on one side**: the shirt covers part of one half, and the other ends stand up a little. It needs cloth contact that works for a thin flat collar, or a fold line.
- Cloth collision stays off. To show a collar over the garment, a piece now rests 2 mm farther from the body for each layer while collision is off (`LAYER_LIFT` in `crates/sim/src/setup.rs`). **This also changes the drape of projects where the user set layers.** The two UI texts about layers say so.

**Numbers** (CPU solver, native, at rest with seams under 1 mm and no vertex inside the body): the shirt at S, M, XL (women) and S, XL (men), without a yoke, with short sleeves, without sleeves, with each collar; the mandarin collar on the T-shirt and the Peter Pan collar on the dress. Shirt M in the browser: 3 202 vertices, at rest after 199 frames, seams 0.50 mm at most, nearest 1.45 mm from the body, GPU against CPU 0 m after 40 frames.

**Edit on the 3D garment (ticket 08).** Handles: the shirt's length, the sleeve's length (cuffed sleeve), the stand height, collar width and collar point of the shirt collar, the mandarin collar's height, the Peter Pan width. A tap on the collar selects the neckline (collar, stand height, width, fabric, trims; the point is in More), a tap on a cuff the sleeves (sleeve, sleeve length, cuff height, fabric, trims), a tap on the placket the body (fit, length, fabric, trims). This showed a fault: a seam in parts (the yoke) puts points into the sleeve's outline, and the handle of the left sleeve was then on the underarm. `edge_point` (`template/handle.rs`) now counts only the template's points; the drop places of ticket 08 use it too.

The Details tab has its own small picture for each collar and for the cuffed sleeve.

**With the collection (ticket 12) and the faster settling (ticket 19).** The shirt has its flat drawing in the strip and the collection, and "Add design" lists it. After the merge the native shirt drapes pass (7 of 7), with 369 engine tests, 563 app tests and the 3 browser checks of this ticket.

**Also changed.** The yoke option is in the toolbar's More menu: in the row it made a third line at 1180 px in Vietnamese. The neck of the shirt is 1/6 of the neck girth plus 1 cm, so that the stand is near the neck.

**Sources** (every one read only in a web search summary; the pages could not be opened, the network does not allow their hosts):
- thietkerap.com.vn: chest width bust/4 + 2 (regular), neck width 1/6 neck, shoulder slope 1/10 shoulder + 0.5, hip ease, button line 1.5 cm, placket 3 cm.
- xuongmaychipi.com (men's shirt): armhole depth bust/4, cap diagonal from the armholes, cuff length bust/10 + ... (the source gives a cuff opening of 22 to 24 cm; the formula here is assumed).
- vestnguyen.com: front neck depth = neck width + 0.5.
- dungpham1985.blogspot.com: yoke height shoulder/4 + 2.5.
- thuvientailieu.org (textbook): cap height bust/10 + 2.5.
- vainghia.vn, hocthietkefree.wordpress.com: the stand (3 cm) and the shirt collar; bocotruongoanh.com: a collar of 6 cm (not used as drafted: 5 cm).
- hoc247.net (school textbook): the Peter Pan collar drafted on the neckline.
- The T-shirt's sources (ticket 01) for shoulder width and the hem point.

**Assumed** (marked in the files): the ease of fitted and loose, the extra armhole depth for them, the extra neck width (1 cm) and front neck depth (0.5 cm), back neck depth 1.5 cm, armhole curve 1 cm, hem rise 3 cm, the place of the yoke line on the armhole, the cap reduction 0.3 cm, cuff pleats 4 cm, cuff height 6 cm, the whole mandarin collar (height 3.5 cm, rise 0.8 cm), the stand's rise 1 cm and its curves, the collar point 7 cm, the Peter Pan width 6 cm, its sweep (180 degrees) and round corner, button sizes and spacing, all placements on the avatar.

**Small things left for a later ticket.** A direction for each handle point (collar handles from the front and the left); a better shirt and Peter Pan collar (needs a fold line or cloth contact for thin collars); the men's button side; fold lines for the cuff and the placket in the PDF.

**Not done or not met.**
- Men's shirts button on the other side: the buttons stay on the wearer's left for both.
- The pattern draws the fold of the cuff and of the placket as the stitching line, not as a fold line. The buttonhole of the cuff is not marked.
- The stand is as long as the neckline (the source adds 0.5 cm).
- The collar handles do not show in the front view or the left view. They show from the back and from the right view. The 3D view (ticket 08) takes one outward direction for each piece, and the collar pieces are placed at the back of the neck; a handle is on the drawn half of its piece. A fix belongs in `crates/web/src/garment.rs`: a direction for each point.
- Safari and an iPad were not run.
