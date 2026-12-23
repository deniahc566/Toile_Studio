# 13: Tech pack with flats

**What to build:** Export › Tech pack makes a PDF for a sample room or a teacher:
- the flats: front and back technical drawings, generated from the template and its details (each template and detail has a flat drawing in the template format);
- the measurement chart: the points of measure for each size;
- the fabrics, prints and trims (buttons, zips) with their quantities;
- the pieces list (name, cut count);
- construction notes from the template.

This replaces MVP ticket 60 (the marker, the cutting layout, is parked): read it for its research.

**Blocked by:** 05, 09

**Status:** done

- [x] Flats for every template and detail, front and back, as clean vector lines (not a render); they change with the options and details.
- [x] The measurement chart has the points of measure for each size, from the same formulas as the pattern.
- [x] Fabrics, prints and trims with quantities; the pieces list.
- [x] The PDF has no validator error and its text is in the active language.

## Result

(2026-12-22, model claude-sonnet-5-6.)

**What it is.** Export menu › Export tech pack (PDF) in the design editor. The dialog shows the flats of the design on screen and asks for A4 or Letter. The PDF is in the app's language, with real text: the flats; the points of measure with letters on the flat and a table for every size of the chart (the design's size is the gray column; a design for a person's measurements has one column); fabrics with their area; prints; logos; colorways; trims with quantities (buttons with their diameter, zippers with their length, topstitch with the length of its stitch line); the pieces with cut count, fabric, how to cut and seam allowances; the seams of the template with their length and planned ease. The shirt is 4 pages, the other templates 3. For a detached design (its pattern changed by hand) the dialog shows the engine's message and makes no file. A project with no design (a freehand pattern) does not show the menu item.

**How a flat is made, and why.** From the drafted pieces, with a description file for each template and detail (`crates/engine/flats/`). The pieces alone are not enough: a sewn garment does not look like its pieces (the cap of a sleeve, a folded band, a collar that turns over, a dart). A description with its own shapes would state each shape a second time and drift from the pattern. So the files name pieces and edges and say how they show; every number in them is a formula over the template's values. A flat then changes with the size, the fit, the options and the details.

**How to add the flat of a new detail.** Write `crates/engine/flats/<detail id>.json`, add one line to `BUILT_IN` in `crates/engine/src/flat/mod.rs`, and run `cargo test -p toile-engine --lib flat`. The module's top comment describes the elements (`piece`, `inside`, `band`, `sleeve`, `gather`, `line`, `button`, and since ticket 18 `ruffle`, `slit`, `pocket`, `mouth`). Two tests guard it: `every_template_and_every_offered_detail_has_a_flat`, and `every_garment_draws_with_every_piece_and_no_letters_on_each_other` (every cut piece of the detail is drawn, or listed in `shows` or `hidden`). New points of measure need a `pom.*` text in both catalogs and in `POINT_KEYS`.

**How the flats look** (looked at as pictures: all templates with all their details at the regular fit, and the PDF pages):

- **T-shirt:** reads at once. Neckbands (round, V) as a second line along the neck with the inside gray; boat and square have facings, so only the opening shows. Sleeveless, cap, short, three-quarter, long, puff (bulge and gather ticks) and cuffed (pleats and button) are distinct.
- **Shirt:** button placket with its buttons and stitching, yoke seam on the back, curved hem. The mandarin collar with its overlap and button, the Peter Pan collar and the shirt collar (leaf over stand) are clear.
- **A-line skirt:** waistband, darts, hem stitching; the zipper back shows the center seam and the zipper's pull and stop; the elastic waist shows a zigzag and gather ticks.
- **Shift dress:** waist seam, bust darts and waist darts, the same necklines and sleeves as the T-shirt.
- **Lines:** closed, two weights (outline; seams and stitching), symmetrical. Measure letters do not lie on each other (a test checks it); they can lie over a garment line or a button, and the area near the collar on the back is crowded.
- **What a pattern maker may remark:** the armhole seam has the S shape of the drafted armhole. A dart is one line, not its two legs. A sleeve lies at the angle that fits its underarm length.

**What is assumed.** The way each point of measure is taken (for example "body length from the shoulder at the neck", "armhole, straight", "sleeve length from the shoulder") is common practice as I know it, not checked against a source. The angle of the sleeves, the shape of the folded collars and the depth of gather ticks are drawing choices. The fabric area is the area inside the cutting lines, with allowances, times the cut count. All new Vietnamese terms are unchecked (table in `01-writing.md`).

**Not met, or not done.**

- No tolerances: no source.
- No sewing order or method: Toile has no data for it. "Construction" is the seam list and the allowances.
- No marker or fabric length (parked).
- Prints are not drawn on the flats, and a logo on a sleeve is not drawn (both are listed in the tables). A logo on a body piece is a crossed box, not the image.
- The prints table gives the repeat and the pieces, with no separate quantity (the fabric area covers it).
- "No validator error": `pikepdf` (qpdf) `check_pdf_syntax()` found no problem in 12 files (all templates, A4 and Letter, English and Vietnamese), every stream decodes, PDFium renders every page, and pdf.js gives no warning. As for the pattern PDF, the validator is not a test of the repository. No PDF/A or PDF/UA check: the file is not tagged.
- The collars that are not offered yet (shirt, Peter Pan) have flats; ticket 21 may change their pieces, and the two files with them.
- Not run: Safari, an iPad, a paper print.

**Size.** The first load grows by 65.6 KB after gzip (2 787 052 to 2 852 643 bytes, the limit is 2 860 000): mostly the engine's wasm. 7 357 bytes are left, so tickets 18 and 21 together with this one may pass the limit at the merge. Reading the flat files by hand in place of derived code saved 17 KB.

### Follow-up: ticket 18's details

(2026-12-22, model claude-sonnet-5-6.) The 12 offered details have flats; the two pleat details (not offered) have none, so a tech pack of a design that has pleats fails.

- **Ruffles** (neck, sleeve, hem): gather ticks at the seam, a wavy free edge with its stitching. A hem ruffle stops open at a side slit.
- **Slit:** the side stands 1.5 cm open from the bar tack to the hem (drawn open so that it reads), with its stitching.
- **Pockets:** patch and chest pockets from their marks (chest: the wearer's left only). An in-seam pocket is its mouth along the drawn side, on the front only.
- **Points of measure:** ruffle heights, slit length, pocket width, height and place, pocket mouth. With a ruffle, body, skirt and sleeve length say "ruffle included", and the hem width is replaced by the width at the ruffle seam. The plain skirt's length and hip lines moved from 5 to 3 cm off the center, clear of the patch pockets.
- **PDF:** a pocket has no seam in the list, so one line under it says so: patch and chest pockets are stitched on along the marked lines; in-seam bags go into the side seam between the notches. A side with a slit is named "Side seam" only, not also "Side".
- **Looked at:** each detail at S and XL, the three combinations of the follow-up at S and XL, and the PDFs of a dress (English) and a skirt (Vietnamese) with all their details.
- **Weak:** the open slit shows as a gray strip, also through the ruffle; the neck ruffle hides most of the neck line under it; measure lines cross pockets and ruffles.
- **Size:** the first load is 2 877 935 bytes after gzip, over the limit of 2 860 000 (not changed here).

## Review (2026-12-22, main session)

- **Pictures:** the pages of all four templates looked at; the flats read as flats.
- **Fixed at the merge:** the list of seams had the button front ("Left front: Front edge" to "Right front: Front edge"), the ends of the mandarin collar and the ends of the cuffs. The cloth joins them, but on the garment buttons close them: a sample room that follows the list would sew the shirt shut. A seam of a template or detail can now say `"closure": true`; the PDF lists those apart, "Closed with buttons, not sewn". Test: `a_button_front_is_not_a_seam`. **A new detail with a button closing needs the mark.**
- **The follow-up** (ticket 18's details): the flats of the four garments with every new detail looked at, and the dress's PDF: a sample room can read them. The slit is drawn open as a gray strip: accepted. The limit of the first load is raised to 2 920 000 bytes (ticket 20, "Later").
