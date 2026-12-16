# MapLegend

The key for a strain, stress or pressure map on the 3D garment.

- The map uses `map-0` to `map-4`, an ink ramp: ecru (low), ochre, madder, aubergine, indigo (high). Lightness falls at every stop, so the order reads in gray. Do not use a rainbow scale.
- Always show numbers and units on the ticks in `data`. The person can change the range.
- Fit check has three levels that differ in lightness and in hatching, not only in hue: Fits (`map-0`, bare paper), Tight (hatched `map-1`/`map-2`), Too tight (dense hatching of `map-3`/`map-4`). Never use a red and green pair.
- Directional strain (warp or weft) uses the same scale; the selected axis is named in the title with its axis dot.
