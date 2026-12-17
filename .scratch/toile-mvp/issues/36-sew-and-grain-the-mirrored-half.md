# 36: Sew and grain the mirrored half of a folded piece

**What to build:** A piece cut on the fold (ticket 09) behaves as the full piece in 3D. Today a seam sews only the drawn half: the mirrored side of a folded piece stays open. And the mirrored half uses the drawn half's grainline as it is, not mirrored, in the cloth and in the glTF UVs.

**Blocked by:** 31 Sew every fabric smoothly (both change the seams in the simulation)

**Status:** ready-for-agent

- [ ] A seam between two folded pieces also sews their mirrored edges (the mirror of the seam), with no second seam to draw.
- [ ] The Sew tool can take an edge on the mirrored half of a folded piece, to sew it to a piece that is not folded (for example two back pieces). The seam is saved as on the mirrored side (a file version step, older files open).
- [ ] The cloth's warp on the mirrored half is the mirror of the grainline, and the glTF UVs of the mirrored half follow it.
- [ ] Native and browser tests: a folded front and a folded back sewn at the side close on both sides and rest; a bias grainline on a folded piece gives mirrored warp directions.
