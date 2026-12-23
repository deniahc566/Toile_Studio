# 18: Pockets, ruffles, pleats, darts and slits

**What to build:** More details in the format of ticket 05. Split from ticket 07 on 2026-12-22.
- Pockets: patch and in-seam.
- Ruffles on a hem, a sleeve or a neckline; pleats (knife, box) and darts.
- Side slits.

Each one is offered only for the templates that it fits, and is drafted from the edge that it goes on.

**Blocked by:** 07

**Status:** done but for the pleats (drafted, not offered: they wait for the fold angle, MVP ticket 52) and darts for the T-shirt and the shirt

- [x] Each detail on the templates it fits, S–XL: closed outlines, matching seams, planned ease for ruffles (native tests).
- [ ] The T-shirt with a patch pocket, the skirt with a ruffle and with pleats, and the dress with side slits rest on the avatar with the seams closed (browser check).
- [x] Applying, changing and removing each one is one undo step.
- [x] Sources listed; assumed values marked.

## Result

2026-12-22. Side slits, ruffles and pockets are in the Details tab. **Pleats are drafted but not offered. Darts for the T-shirt and shirt are not done.** The second box is open for the pleats only.

### What there is

| Detail | Templates | Options |
|---|---|---|
| Side slits | skirt, dress | length (handle) |
| Ruffle on the hem | skirt, dress | height (handle), fullness 1.2 to 2.2 |
| Ruffle neck | T-shirt, dress | neck depth, height, fullness |
| Ruffle sleeve | T-shirt, dress | sleeve length (handle), height, fullness |
| Chest pocket | T-shirt, shirt | width, height, position |
| Patch pockets (two) | skirt, dress | width, height, position |
| In-seam pockets | skirt, dress | mouth length, mouth below the waist |
| Knife pleats, box pleats | skirt | depth; `"offered": false` |

One detail per place (side, hem, neckline, sleeves, pocket), so they combine. With side slits, the hem ruffle stops at each slit (its two strips are not sewn together). The longest slit ends 26 cm below the waist, under the longest pocket mouth.

### How each one looks (M)

Pictures: native renders of the drape (front, side, back) for every detail; screenshots of the app (near and far) for the T-shirt pocket, the skirt and the dress with slits.

- **Side slits:** reads. The seam is closed above and open below. At rest the two edges hang together, so it is the topstitch and the small offset at the hem that show it. From far it is hard to see.
- **Hem ruffle:** reads well, near and far. Clear gathers and a flounce.
- **Ruffle neck:** reads as a small frill. It is a little uneven.
- **Ruffle sleeve:** reads as a ruffle sleeve on the T-shirt and the dress (knit). On the shirt (woven) it crumpled and one seam stayed 1.11 mm open, so the shirt does not offer it.
- **Chest pocket, patch pockets:** read as pockets near (topstitch outline with a hem line). From far they are faint.
- **In-seam pocket:** only the stitched mouth on the side shows.
- **Pleats:** the skirts rest with the seams closed (0.59 and 0.87 mm), but under the waistband the cloth crumples. It looks like bad gathering, not pressed pleats. Longer fold lines did not help. A tailor would not call these pleats. They wait for the fold angle (MVP ticket 52).

### Numbers

- App (browser check): T-shirt with pocket, seam gap max 0.49 mm; skirt with slits, patch pockets and ruffle 0.76 mm; dress with slits 0.59 mm. None has a vertex inside the body.
- Native drapes (`crates/sim/tests/skirts.rs`): every detail above under 1 mm. Every combination that the Details tab offers takes and meshes at S and XL (`every_combination_of_offered_details_meshes`).
- First load: 2 806 087 bytes gzip, 53 913 under the limit.

### Limits

- A pocket piece is in the pattern and the PDF, not on the avatar: nothing can be sewn to the inside of a piece (a seam is a span of an outline). The mark on the garment is internal lines, drawn as topstitch. Its options have no handles.
- On the front that is cut on the fold, the pattern view shows the chest pocket mark on the half that is drawn; 3D shows it on the wearer's left only.
- After a design is detached from its template, every internal line of its pocketed pieces still shows as stitching.
- The collection's flat drawings are one picture per template: they do not show details.
- With the elastic waist, pleat details change nothing.
- Darts "where a template has none" (T-shirt, shirt): not done. The engine has darts on an edge only, and a knit T-shirt takes none; a shirt with darts needs its own draft.
- The pleats are not in a browser check: the app cannot apply a detail that is not offered.

### Format

No change of the project file. Details and templates gained: `"for"`, `"offered"`, `"marks"`, `"stitchMarks"`, `"splits"`, `"unless"` on a seam (detail); `"edges"`, `"edgeAllowances"`, `"pleats"` (splice); `"pleats"`, `"meshEdge"` (piece).

### Sources and assumed values

All web sources were read as **web search summaries only**; no page was opened. thietkerapvn.com is outside the network domains that this session can reach (mayhongngoc.com too).

- Ruffle fullness 1.5 to 2 times the edge: [Utah State University Extension](https://extension.usu.edu/sewing/research/dropped-waist-skirt-with-ruffles.php).
- Chest pocket position and the shirt's 12 by 13 cm: [thietkerapvn](https://thietkerapvn.com/thiet-ke-so-mi-tay-dai-cong-thuc/).
- T-shirt pocket size: [Helen's Closet](https://helensclosetpatterns.com/2021/10/26/how-to-draft-and-sew-a-t-shirt-pocket/) (not a Vietnamese method).
- Round neck depth of the ruffle neck: thuvientrithuc (ticket 01). Sleeve cap of the ruffle sleeve: xuongmaychipi (ticket 01).
- **Assumed:** slit length and its limits; all ruffle heights and limits; the skirt and dress patch pocket; the in-seam pocket and its bag; all of the pleat draft (depth, place, fold line length); the mesh edge lengths; every option range.

Each value says `assumed` or its source in the detail file. A pattern maker should check them.

### Checks

Run on the branch with the integration branch merged (ticket 19's air drag taken back, ticket 20): `cargo fmt`, clippy (engine, sim, web), Rust tests of engine, web and sim, vitest (566), svelte-check, `check:size`, and the browser checks "v2 ticket 06) in Vietnamese", "Details (v2 ticket 05): the Details tab", "Drag a detail" and "v2 ticket 18". "Drag a detail" failed first: the Details list is longer now, so the item that the finger drags was scrolled out of view; the check now brings it into view.

Tests: `template/tests.rs`, `design/tests.rs` (apply, change, remove: one undo step each, the formula view and the PDF's pieces), `crates/sim/tests/skirts.rs`, browser `ONLY="v2 ticket 18"`.
