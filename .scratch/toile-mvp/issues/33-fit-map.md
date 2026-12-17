# 33: Fit map

**What to build:** A fit map in the 3D view colors the cloth by how much it is stretched, so the user sees where a garment is tight. It uses the map tokens and the MapLegend of the design system (bins "ok", "tight", "over", with the engraved hatching for the tight and over bins so that color is not the only signal).

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] A "Fit map" switch in the 3D pane header and the View menu shows the map on the cloth; off by default, saved with the view settings.
- [ ] The map value per point is the strain of the cloth (the largest stretch along the warp or the weft, in %), computed on the GPU from the current positions; the CPU reference computes the same values and a test compares them.
- [ ] The legend (MapLegend) shows the scale in % with ticks and the three bins; the bin limits are in the README (for example under 3 % ok, 3 to 10 % tight, over 10 % over) and come from tokens or one constant table.
- [ ] Both themes, both densities; axe has no problem with the legend; the map works while the cloth runs, rests or is dragged.
- [ ] Browser check: a piece pulled tight around the body shows "tight" or "over" pixels where it is stretched and "ok" pixels elsewhere; the glTF export is unchanged.
