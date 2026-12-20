# 09: Pattern PDF: A4 tiled, A0, and graded sizes

**What to build:** Export › Pattern makes a PDF that a person can print and sew from:
- the pieces with the seam allowance and the cutting line, the stitching line, the grainline, the notches, the fold, and the labels (piece name, size, "cut 2", "on fold");
- a 5 × 5 cm test square;
- A4 or Letter pages tiled with overlap and matching marks, with a page map, or one A0 sheet;
- one size, or all sizes S–XL nested with a line style per size. Grading is the template at each size's measurements.

The PDF code loads only when the user exports, so the first load does not grow.

**Blocked by:** 01

**Status:** ready-for-agent

- [ ] The PDF opens in Chrome, Safari and a PDF validator with no error; the test square measures 50.0 mm when printed at 100 % (check the PDF's units).
- [ ] A4 tiling: overlaps and marks let the pages line up; the page map shows which page is where; a browser check renders a page and finds the marks.
- [ ] Nested sizes S–XL: each size has its own line style and label; the sizes grade outwards in order.
- [ ] The export works offline (PWA) and on WebGL2; the first-load size does not grow (the code is loaded on demand); write the size of the loaded part.
- [ ] Labels and the page text in the active language.
