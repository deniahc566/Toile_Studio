# 01: Garment templates: the format, the T-shirt, and a design that remakes its pieces

**What to build:** The user starts a design from a template: New › T-shirt, picks a size (S–XL) and a fit (fitted / regular / loose), sets the body length and the sleeve length, and sees the pieces in 2D and the T-shirt on the avatar in 3D. Each change makes the pieces again (one undo step). This is the tracer bullet of v2 (see `docs/product-v2.md`, "Architecture decisions").

- **Template format: data, not code.** A template file holds:
  - its measurements (named, with Vietnamese and English labels from the catalogs) and its options (choices and ranges, with defaults);
  - formulas for points and curves, written with measurements, options and earlier values;
  - its pieces (outlines from those points), the seams between their edges, the placement on the avatar, the grain, the fold, the seam allowance, and the notches;
  - for each formula, its source (book and page, or "assumed").
- **Evaluator in Rust.** It turns template + options + measurements into the engine's pieces, seams and placements. It is deterministic, and its errors say which formula and why.
- **Size chart.** A Vietnamese women's size chart S–XL (the measurements the templates need), with its source; values without a source are marked assumed. Build on MVP ticket 44's `toile_avatar::Measurements` (height, bust, waist, hip; the project's `"mannequin"`): add the measurements the templates need (e.g. neck, shoulder width, back length, arm length), with ranges. Ticket 02 makes the body follow the new ones.
- **The T-shirt.** Front and back (on the fold), sleeves, and a neckband or a facing. Options: fit, body length, sleeve length (short or long, and a range). Drafted by a common method of Vietnamese sewing books (Q4); list the sources.
- **Design model.** A design keeps its recipe: template id and version, options, size or measurements, and fabric. Its pieces are derived from the recipe. The project file can hold several designs (the collection, ticket 12); this ticket shows one. File version 12 (ticket 44 made 11), with a migration: an older file opens as one detached design with its pieces.
- **Use what the MVP has:** the darts and pleats of ticket 47 for darts; the library fabrics of ticket 45.
- **Minimal UI in the current app.** File › New from template › T-shirt, and a Design panel with size, fit and the options. The new home comes in ticket 03.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] The template format is documented in the README (fields, formula syntax, errors) and has unit tests: a syntax error, an unknown name and a cycle each give a clear error.
- [ ] The T-shirt at S, M, L and XL gives closed outlines; the seams that sew together have equal lengths within 1 mm (shoulder, side, sleeve underarm); the sleeve cap is 0–15 mm longer than the armhole (ease), as the method says. These are native tests.
- [ ] New from template › T-shirt, then Simulate: the T-shirt sews and rests on the avatar with the seams closed (browser check, CPU = GPU difference 0).
- [ ] Changing the size, fit, body length or sleeve length makes the pieces again in one undo step; undo and redo work; the 3D view follows after Simulate.
- [ ] File version 12: a design saves its recipe; a version 11 file opens as a detached design; fixture tests.
- [ ] Every formula and size value has a source or is marked assumed; the list is in the Result for review.
