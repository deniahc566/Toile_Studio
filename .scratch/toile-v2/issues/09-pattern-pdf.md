# 09: Pattern PDF: A4 tiled, A0, and graded sizes

**What to build:** Export › Pattern makes a PDF that a person can print and sew from:
- the pieces with the seam allowance and the cutting line, the stitching line, the grainline, the notches, the fold, and the labels (piece name, size, "cut 2", "on fold");
- a 5 × 5 cm test square;
- A4 or Letter pages tiled with overlap and matching marks, with a page map, or one A0 sheet;
- one size, or all sizes S–XL nested with a line style per size. Grading is the template at each size's measurements.

The PDF code loads only when the user exports, so the first load does not grow.

**Blocked by:** 01

**Status:** done, with the gaps in Result

- [x] The PDF opens in Chrome's engine, a PDF validator and pdf.js with no error, and the test square measures 50.0 mm at 100 %. **Gap:** Safari was not run here (no Safari); the file uses only PDF 1.4 features (Flate, a CID TrueType font, a form XObject).
- [x] A4 tiling: overlaps and marks let the pages line up; the page map shows which page is where; a browser check renders a page and finds the marks.
- [x] Nested sizes S–XL: each size has its own line style and label; the sizes grade outwards in order.
- [ ] The export works offline (PWA) and on WebGL2 (both checked in the browser test). **Not met as written:** the first-load size grows by 10.8 KB gzip (+8.4 KB brotli), not 0: the engine's `pattern.rs` is in the wasm (+7.7 KB gzip) and the dialog with the texts of both languages is in the main JS (+3.1 KB gzip). The PDF code and the font load on demand: 21.0 KB gzip (19.3 KB brotli).
- [x] Labels and the page text in the active language.

## Result

**What it is:** Export › Pattern (PDF) (and File › Export pattern (PDF) in the advanced editor) opens a dialog (paper: A4 pages, Letter pages, one A0 sheet; sizes: this size, or all sizes S–XL) and downloads (or shares, on iPad) the PDF. The engine drafts each live design at each size without changing the project (`Engine::pattern`, wasm `patternData`). README has the section "Pattern PDF (v2 ticket 09)".

**Numbers**
- T-shirt, size M, A4: 14 pages (1 instructions page and 13 pages of pieces; Letter 15); S–XL on A0: one sheet; the PDF is 39 KB (A4, one size) to 48 KB (A0, four sizes).
- Test square, rendered from the PDF by pdf.js at 5 px per mm: 50.00 × 50.00 mm.
- First load: wasm +21 555 B raw (+7.7 KB gzip, +5.9 KB brotli); main JS +10 429 B (+3.1 KB gzip, +2.5 KB brotli); all files 2 772 384 → 2 804 403 B gzip (+32.0 KB; brotli +28.0 KB). On demand: `load-*.js` 20 351 B (8.5 KB gzip) and the font 23 824 B (12.5 KB gzip).
- Validators: pikepdf/qpdf `check_pdf_syntax()` no problem, every stream decodes; PDFium (Chrome's engine, `pypdfium2`) renders all pages; poppler `pdfinfo` and `pdftoppm`; pdf.js with no warning.
- Checks: `cargo test -p toile-engine` (8 new), vitest (17 new, 461 in all), `ONLY="v2 ticket 09"` (3 browser checks) and the offline export in the PWA check pass.

**Not met or not done:** Safari not run; the first load grows 10.8 KB gzip (see the box); pieces are not turned to put the grain along the sheet and the layout is rows, not shape nesting; "all sizes" uses the chart `vn-women`; new Vietnamese terms are plain words ("trang", "ô thử", "sơ đồ trang", "chồng"): the user should review them (glossary of ticket 39).
