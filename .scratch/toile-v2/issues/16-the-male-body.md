# 16: The male body and the men's size chart

**What to build:** The user chooses the body: Female or Male (a choice in the Model tab, or the Design panel until ticket 03). The male mannequin is made the same way as the female one: a distance field from a table of cross-sections (`crates/avatar`), with the measurements of ticket 02 (height, chest, waist, hip and the details; no under-bust). A Vietnamese men's size chart S–XL gives its sizes, with a source for each value (or "assumed"). Decided with the user on 2026-12-20 (ticket 02, "CLO 3D research": CLO has female, male and child avatars in its library).

**Blocked by:** 02 (the measurement set, the linking, the sizes and the body kind in the file)

**Status:** done, to review (see Result)

- [x] A male base body: its table of cross-sections (wider shoulders, no bust, a man's waist and hip) and its arms; each size of the men's chart gives a body whose measured girths are within 1 cm of the chart (native test that measures the mesh).
- [x] The men's size chart S–XL with its sources; values without a source are marked assumed; the list is in the Result for review.
- [x] The body kind is chosen per design and kept in the file (ticket 02's field); changing it is one undo step; the sizes and the linked details follow the kind.
- [x] The arrangement points, the collision field and the fit map follow the male body; the T-shirt at men's M on the male body M rests with the seams closed and no vertex inside the body (browser check, CPU = GPU difference 0).
- [x] The first load grows by less than 20 KB after compression (the second table), measured and written in the README.
- [x] UI text in both catalogs (MVP 39 rules); a new term goes into the glossary's "Terms added" table.

## Result (2026-12-22)

Branch `worktree-agent-acd2b6f152c408598` (on the integration branch 9acc9b1). README: "The male body and the men's size chart (v2 ticket 16)". No new file version: the kind is ticket 02's field (a build from before this ticket refuses a file with `male` as damaged).

- **Body:** `Base` per kind in `crates/avatar/src/mannequin.rs`; the default male body is 175 / 100 / 86 / 100 cm (chest, waist, hip). The female body is unchanged (`mannequin.glb`, `mannequin.avatar` the same bytes). Men's S–XL measure the chart on the mesh within 1 cm (native test).
- **Choice:** Model tab, Body: Female / Male, one undo step; sizes, linked details, the label "Chest", no under-bust. The advanced editor's Avatar panel shows "Chest" and resets to the kind's default, but has no kind choice.
- **Checks:** Rust tests of avatar, engine and `sized_bodies`; vitest 469 tests; svelte-check; clippy. Browser: "Male body" (new; GPU against CPU 0 m), "Model tab" (ticket 02), "ticket 44" (3), "New from template > T-shirt", "Home and design editor" English and the mouse layout: pass. The fit map is not checked on its own on the male body (it reads the same cloth).
- **Not from this ticket:** the touch layout check of ticket 03 fails on the integration branch too (Model tab: the size buttons S and L are 43.0 and 41.7 px wide; the number fields and the buttons under them are -1 px apart). The English check expected no "Export pattern (PDF)" menu item (ticket 09): the test line is updated.
- **Left:** an error message of a man's chest still says "avatar bust". The pattern PDF's list of sizes comes from the women's chart (the same names S–XL; the engine grades a man's design by the men's chart).

**The men's chart and its sources** (`size-chart-vn-men.json`), S / M / L / XL, cm. Every source was read only in a web search summary (shopee.vn was not reachable); a pattern maker should check all of it.

| Measurement | S / M / L / XL | Source |
|---|---|---|
| height | 162.5 / 167.5 / 172.5 / 177.5 | Shopee tables (XL from a coat table), middle of each range |
| chest | 90 / 94 / 98 / 103 | Shopee men's and shirt tables, middle |
| waist | 73 / 79 / 85 / 91 | Shopee men's (S, M) and suit (L, XL) tables, middle |
| neck | 34.5 / 36.5 / 38.5 / 40.5 | Shopee collar sizes less 2 cm (MUJI's rule; the step from collar to neck is assumed) |
| hip | 92 / 96 / 100 / 105 | **assumed** (about the chest + 2 cm) |
| shoulder | 41.5 / 43 / 44.5 / 46 | **assumed** |
| back length | 44 / 45 / 46 / 47 | **assumed** |
| arm length | 58.5 / 60.5 / 62 / 64 | **assumed** (about 36 % of the height) |
| upper arm | 28 / 29.5 / 31 / 33 | **assumed** (about 31 % of the chest) |
| thigh | 52 / 55 / 57 / 60 | **assumed** (about 56 % of the hip) |
| crotch height | 74 / 76 / 78.5 / 81 | **assumed** (about 45.5 % of the height) |

Also **assumed**: the plausible bands of a man's details and the male base body's proportions.
