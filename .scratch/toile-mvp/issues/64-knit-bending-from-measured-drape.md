# 64: The knits' bending from measured drapes

**What to build:** Ticket 45 found that the library's knits drape too freely against measured drapes. Cotton piqué drapes 30.0 % in Toile at 20 mm, but its source measures 46.8 % (Assefa & Govindan 2020, J. Eng. Fibers Fabr. 15). The same source's single jersey measures 41.0 %, but Toile's cotton jersey (ticket 18) drapes 30.6 %. Each knit's bending is assumed, from the knitted-cotton range of US patent 5,427,156 (B 0.002–0.050 gf·cm²/cm), so the assumed values are probably low for the whole family. Decide this once for the knit family, not per preset.

**Blocked by:** Ticket 45 (it adds the knits and keeps each source's measured drape in `drape`).

**Status:** ready-for-agent

- [ ] Find measured bending, or measured drape coefficients with a known test method (Cusick, a 30 cm sample on an 18 cm disc, or name the method), for single jersey, piqué, rib, interlock, French terry and fleece. Give each value a source (paper, table, fabric) or mark it assumed, as ticket 45's presets do. If a page cannot be opened, say so and use only numbers you can quote.
- [ ] Choose one rule for the family and write it down. Either (a) take B from measured bending where it exists, or (b) fit B to the measured drape at 5 mm, inside the source's range, and say in each preset's text that its drape is then not an independent check.
- [ ] Apply it to every knit preset, the original cotton jersey included. Each change is in the catalogs (`preset.<key>.source` / `.assumed`, both languages) and the README presets table.
- [ ] The lab tests pass for every changed preset: the cantilever, the stretch law, the bias check and the drape against 5 mm, or the mesh-edge warning shows. The original jersey's change also changes ticket 18's numbers: update them.
- [ ] Old projects open unchanged. Presets are saved by key, so a project that uses a knit gets the new values; the README says so.
- [ ] Bodice check (`crates/sim/tests/sew.rs`): every changed knit still comes to rest on the sample bodice with the seams closed.
