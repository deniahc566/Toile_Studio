# 36: Sew and grain the mirrored half of a folded piece

**What to build:** A piece cut on the fold (ticket 09) behaves as the full piece in 3D. Today a seam sews only the drawn half: the mirrored side of a folded piece stays open. And the mirrored half uses the drawn half's grainline as it is, not mirrored, in the cloth and in the glTF UVs.

**Blocked by:** 31 Sew every fabric smoothly (both change the seams in the simulation)

**Status:** done

- [x] A seam between two folded pieces also sews their mirrored edges (the mirror of the seam), with no second seam to draw.
- [x] The Sew tool can take an edge on the mirrored half of a folded piece, to sew it to a piece that is not folded (for example two back pieces). The seam is saved as on the mirrored side (a file version step, older files open).
- [x] The cloth's warp on the mirrored half is the mirror of the grainline, and the glTF UVs of the mirrored half follow it.
- [x] Native and browser tests: a folded front and a folded back sewn at the side close on both sides and rest; a bias grainline on a folded piece gives mirrored warp directions.

## Notes (done)

- Model: `EdgeSpan.mirrored` (file version 10; written only when true, so a version 9 file opens with every side on the drawn half). `Engine::mirror_seams()` lists the mirrors that are sewn (both sides on folded pieces, not the seam itself, not another seam); they are derived, not saved. The 2D canvas draws them (bands, arrows, tags) and the simulation sews them. Unfold turns each sewn mirror into a seam of its own; a fold that goes removes the seams on its mirrored half ("1 seam was removed.").
- The folded bodice (`sample("folded-bodice")`, tests only): natively in the test fabric closed at frame 36, at rest at frame 273 (the bodice: 37 and 272); the largest gap of S1, S2 and their mirrors 0.28, 0.09, 0.31 and 0.07 mm. In the browser: 40 sewn pairs, at rest at frame 613 (the bodice: 379; the extra outline corners at the centre lines make the difference, see the README), seam gap 0.13 mm, GPU vs CPU equal (0 m).
- The mirrored grain is per triangle (by its centre's half); the mesh is not cut at the fold line, so the triangles across it take one half's grain. A warp along the fold line keeps exactly the same frame on both halves.
- A bias grainline on a fold gives two mirrored halves, as two pieces cut with mirrored grainlines and sewn at the centre (what this ticket asks). A piece really cut on a folded fabric has one grain on both halves; the two are the same when the grainline is along or across the fold line, which is the usual case.
