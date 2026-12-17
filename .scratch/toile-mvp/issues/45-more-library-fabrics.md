# 45: More fabrics in the library

**What to build:** The library (Library fabrics, ticket 18) has five presets: silk satin, cotton poplin, cotton jersey, wool suiting, denim. The user asks for more (2026-12-17). Add about five common garment fabrics with values from sources, in the same form as the five (`crates/engine/src/presets.rs`: KES-F or FAST bending, E100 or EMT stretch, shear, weight, thickness, friction, and a drape coefficient if the source has one).

**Blocked by:** None.

**Status:** ready-for-agent

- [ ] About five new presets that pattern makers in Vietnam use often, for example: chiffon or georgette (polyester), linen (plain weave), cotton twill / khaki, a cotton–spandex single jersey ("thun"), fleece or French terry, an organza or a poplin–spandex. Choose by what sources exist; say what you left out and why.
- [ ] Each value has a source (paper or standard, its table and the fabric in it) or is marked assumed with the range it comes from, as the five have it today (`preset.<key>.source`, `preset.<key>.assumed` in the catalogs, ticket 39). Use web search to find the values; record what you could not read. Never invent a measured value.
- [ ] Names and texts in both languages (`en.ts`, `vi.ts`; ticket 39's rules; the Vietnamese trade names, e.g. "vải kaki", "vải lanh", "voan", "thun cotton", "nỉ"; each new term goes into the glossary's "Terms added" table with its source). The library keeps its order (lightest first) and each preset has a typical color.
- [ ] Lab tests for every new preset (`crates/sim/tests/lab.rs`): the cantilever at `c / 8` within 41.5° ± 3°, the stretch law at E100, the bias test, and the drape at 20 mm within 10 points of 5 mm (and of the source's drape coefficient when it has one; say the difference). The mesh size advice (ticket 38) holds for each.
- [ ] The engine's ranges (`STRETCH_RANGE` …) take the new values, or the README says why a value is clamped. Old projects open unchanged (presets are saved by key; no file version change).
- [ ] Browser check: each new preset can be added from the library and simulates on the sample bodice to rest (one check for all; keep it short).
- [ ] README: the presets table with the new rows and their sources.
