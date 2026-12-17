# 33: Fit map

**What to build:** A fit map in the 3D view colors the cloth by how much it is stretched, so the user sees where a garment is tight. It uses the map tokens and the MapLegend of the design system (bins "ok", "tight", "over", with the engraved hatching for the tight and over bins so that color is not the only signal).

**Blocked by:** None (can start immediately)

**Status:** done

- [x] A "Fit map" switch in the 3D pane header and the View menu shows the map on the cloth; off by default, saved with the view settings.
- [x] The map value per point is the strain of the cloth (the largest stretch along the warp or the weft, in %), computed on the GPU from the current positions; the CPU reference computes the same values and a test compares them.
- [x] The legend (MapLegend) shows the scale in % with ticks and the three bins; the bin limits are in the README (for example under 3 % ok, 3 to 10 % tight, over 10 % over) and come from tokens or one constant table.
- [x] Both themes, both densities; axe has no problem with the legend; the map works while the cloth runs, rests or is dragged.
- [x] Browser check: a piece pulled tight around the body shows "tight" or "over" pixels where it is stretched and "ok" pixels elsewhere; the glTF export is unchanged.

**Results (ticket 33):**
- Strain: per triangle `(max(|F w|, |F f|) − 1) × 100` % (F: the deformation gradient in the warp/weft frame of `ClothSetup::triangles`, so `|F w|` is the warp stretch); per slot the mean of its triangles weighted by rest area. Shear alone gives 0; compression is negative and shows as "fits". Ticket 27 changes `map_strain` (in `crates/sim/src/strain.rs` and `crates/render/src/fit_map.wgsl`) to show the strain its curve predicts.
- Levels (one table, `FIT_SCALE` in `crates/render/src/fit_map.rs`, read by the app with `fitMapScale()`): fits under 3 %, tight 3 to 10 %, too tight over 10 %; color scale 0–20 % over `map-0` … `map-4`, values 0, 5, 10, 15, 20. In the README (Fit map).
- GPU: a compute pass in the render crate (`slot_strain`) on the solver's position buffer before each render pass with the map on; the strain buffer is a vertex attribute of the `fit` pipeline. The solver is not changed; nothing is read back. CPU reference: `toile_sim::strain`. GPU and CPU give the same values (difference 0 in the browser checks).
- On the cloth: the map color, and screen-space hatching (1 px lines every 5 px, the hatch tokens): tight one diagonal in `map-4` ink, too tight crossed lines in `map-0` paper. The legend's chips are the design system's hatched fit chips.
- "Saved with the view settings": there were no view settings before; `ViewSettings` (`app/src/viewport/view-settings.svelte.ts`) keeps them on this device (localStorage `toile.view-settings`), not in the project.
- Browser (`browser-test-fit.mjs`): five strips GPU = CPU; switch, menu, legend text, kept after a reload; axe on the legend in both themes, compact and touch; the sample bodice made narrower (widths × 0.75) on the body: at rest 581 of 1155 slots fit, 429 tight, 145 too tight (max 24.9 %, bust and hips), 138 tight points on the front all show the tight colors or lines and 134 points that fit (the waist) show none; while it runs the map changes with no GPU reads; a drag 100 px down at the waist makes the cloth there tight (9.4 %); the glTF export is the same file with the map on and off.
- Not done: the hatching is in screen space (it does not follow the cloth's surface; it stays still when the camera turns).
