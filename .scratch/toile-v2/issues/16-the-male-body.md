# 16: The male body and the men's size chart

**What to build:** The user chooses the body: Female or Male (a choice in the Model tab, or the Design panel until ticket 03). The male mannequin is made the same way as the female one: a distance field from a table of cross-sections (`crates/avatar`), with the measurements of ticket 02 (height, chest, waist, hip and the details; no under-bust). A Vietnamese men's size chart S–XL gives its sizes, with a source for each value (or "assumed"). Decided with the user on 2026-12-20 (ticket 02, "CLO 3D research": CLO has female, male and child avatars in its library).

**Blocked by:** 02 (the measurement set, the linking, the sizes and the body kind in the file)

**Status:** ready-for-agent

- [ ] A male base body: its table of cross-sections (wider shoulders, no bust, a man's waist and hip) and its arms; each size of the men's chart gives a body whose measured girths are within 1 cm of the chart (native test that measures the mesh).
- [ ] The men's size chart S–XL with its sources; values without a source are marked assumed; the list is in the Result for review.
- [ ] The body kind is chosen per design and kept in the file (ticket 02's field); changing it is one undo step; the sizes and the linked details follow the kind.
- [ ] The arrangement points, the collision field and the fit map follow the male body; the T-shirt at men's M on the male body M rests with the seams closed and no vertex inside the body (browser check, CPU = GPU difference 0).
- [ ] The first load grows by less than 20 KB after compression (the second table), measured and written in the README.
- [ ] UI text in both catalogs (MVP 39 rules); a new term goes into the glossary's "Terms added" table.
