# 48: Import and export DXF-AAMA / ASTM

**What to build:** Factories exchange patterns as DXF files in the AAMA or ASTM D6673 form (Gerber, Lectra, Optitex, Clo3D read and write them). Toile exports only glTF (ticket 20). Export the pattern as DXF-AAMA (and ASTM D6673 if it is little more), and import such a file into a project. The user asked for it (2026-12-17, the gap list against Clo3D).

**Blocked by:** None. Ticket 47 (darts, pleats) and 49 (grading) add to it later; keep the writer open to them.

**Status:** parked (v2 pivot, 2026-12-20: `docs/product-v2.md`; an Advanced-layer or later feature).

- [ ] Export (File > Export DXF): each piece as a block with its cut line (outline with the seam allowance, ticket 07), its sew line, internal lines, notches, grainline, fold line (mirror), and the piece name, in mm, on the layers that AAMA defines (layer numbers: 1 cut line, 8 sew line, 4 notches, 7 grainline, 11 internal lines, 13 drill holes, as the standard says: check them against the standard and write the table in the README). Curves as the standard allows (points; say how curves are cut into points and the error).
- [ ] Import (File > Open file accepts .dxf, or File > Import DXF): reads AAMA/ASTM files: pieces from their blocks, the cut and sew lines (if only the cut line is there, the seam allowance is computed or the cut line becomes the outline: say which), notches, grainlines, internal lines, names. A file it cannot read gives a clear error in both languages, never a crash. One undo step.
- [ ] Round trip: export then import gives the same pieces (points within 0.01 mm, notches, grainlines, names). Fixture tests with real AAMA/ASTM files from other software if any can be found with a clear license; else hand-made files that follow the standard, and say so.
- [ ] The writer and reader are in Rust (the engine or a new crate), with native tests; the browser download and file picker as for the .toile and glTF files (Safari 17.5 too).
- [ ] UI text in both languages (ticket 39). README section with the layer table and what is not supported.
