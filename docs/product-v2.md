# Toile v2: Canva for clothing design

Decided with the user on 2026-12-20. This brief replaces the "Clo3D clone" direction of the MVP. The MVP's engine stays: v2 is a new way in, on top of it.

## The idea in one line

Pick a template, drag on details, see it on a 3D body at once. In minutes, get a pattern you can sew and mockup images. No CAD skills needed.

Toile is to Clo3D what Canva is to PowerPoint. (In the trade, a *toile* is a test garment in plain cotton, which is what the app makes.)

## Users

The users and what they need:
- **Designers at fashion brands** design a new collection. They need many variants fast, colorways, graded sizes and tech packs.
- **Fashion design students** do projects (5–8 looks) fast and accurately. They want to try things freely, show their work, and sew real samples from the patterns.
- **Home sewists and small tailors** design for themselves or for a customer. They need a pattern that fits the measurements, prints at home, and can be shown to the customer first.

The pivot combines made-to-measure (a pattern that fits) and fashion mockups (images to show and sell).

## Principles (from Canva)

1. **Template first.** A design starts from a garment template, not from a blank page.
2. **Details are elements.** Collars, sleeves, pockets, ruffles and pleats are details. You drag a detail onto a design and it fits: a sleeve is drafted from the armhole, a collar from the neckline. The seams sew themselves.
3. **Edit what you see.**
   - Tap a part of the 3D garment and the toolbar shows only that part's options.
   - Drag the hem or the neckline on the 3D garment.
   - The pattern follows.
4. **Hard to get wrong.** Pieces always match and seams always close. The seam allowance, grain and ease come from the template and the fit ("fitted / regular / loose").
5. **Plain words.** Fabrics are "cotton, silk, denim, jersey". Solver values stay in Advanced.
6. **One design, many outputs**, behind one Export button:
   - the pattern (PDF A4 tiled, A0, sizes S–XL);
   - a mockup (images, turntable video);
   - a tech pack (flats, measurement chart, fabric, trims).
7. **Depth when you want it.** There are three layers:
   - Quick design: templates, details, 3D.
   - See the pattern and how it is drafted: formulas from the measurements.
   - Advanced: the free pattern editor of the MVP.

## Layout

- The 3D view is the main view; the 2D pattern is a switch or a split.
- On the left, the library: Templates, Details, Fabrics, Prints, Model, Uploads.
- On top, a toolbar for the selected part.
- At the bottom, the strip of designs in the collection.
- Top right, Export.

## Decisions (Q1–Q8)

| # | Decision |
|---|---|
| Q1 | Main way to design: template, then drag-and-drop details, then edit on the 3D garment. |
| Q2 | 3D is the main view; the 2D pattern is a secondary layer. |
| Q3 | First templates: T-shirt, shirt, skirt, dress; about 12 details. Women's body first; the men's body right after (ticket 16, decided 2026-12-20). |
| Q4 | Drafting method: the common methods of Vietnamese sewing books, with a source for each formula (a formula without a reachable source is marked "assumed" for review). |
| Q5 | MVP outputs: pattern PDF with sizes S–XL, mockup images in 3 views, tech pack with flats. DXF for factories comes later. |
| Q6 | A collection (several designs in one project) is in the MVP. |
| Q7 | After the MVP: share links, brand kit (own blocks, size chart, fabrics, colors, logo), DXF import of brand blocks, AI features. |
| Q8 | MVP 41 (cloth on the CPU), 39 (Vietnamese) and 42 (solver stability) are done (2026-12-18). Of the CLO3D gap tickets 43–64: 43–47, 62–64 are done and stay; 53, 55, 57, 59, 60 are replaced by v2 tickets; 27, 48–52, 54, 56, 58 are parked. The MVP's pattern editor becomes the Advanced layer. |

Vietnamese is the default language; English stays available.

## Architecture decisions

- **Templates and details are data, not code.**
  - A template is a file with named measurements, options, and formulas for points and curves.
  - It also lists its pieces, the seams between their edges, the placement on the body, the grain, the fold, the seam allowance, and where details attach.
  - A small evaluator in Rust turns template, options and measurements into the engine's pieces, seams and placements.
  - This gives four things:
    - pattern makers can add templates without code;
    - grading is the same template at each size's measurements;
    - students can see the formulas;
    - later, users can share templates.
- **A design keeps its recipe:** template, options, details, size or measurements, fabric and colorways. Its pieces are derived from the recipe; a change makes them again, as one undo step.
  - Opening a design in Advanced detaches it: from then on it is plain pieces, as in the MVP.
  - A project (the collection) holds several designs.
  - File version 11 and later. An MVP file opens as one detached design.
- **The body follows the measurements.** The mannequin is generated from a signed distance field (`crates/avatar`), so it can be made from a size or from a person's measurements.
- **The cloth follows each change.** There is no Simulate button in the new flow.
  - The drape goes on from the current shape after a change.
  - A coarse mesh is used while a slider moves, a fine one when it stops.
  - The solver stops when the cloth rests.
  - The GPU is used where there is WebGPU, the CPU worker (MVP 41) elsewhere.
- **Keep from the MVP:** the engine, mesher, solver (GPU and CPU), 3D view, fabrics (30 library fabrics, ticket 45), seams, fold, darts and pleats (47), self-collision and layers (46), the mannequin's measurements (44), fit map, PWA, WebGL2, the Vietnamese UI (39), the iPad layout (62), the design system and the input rules.

## Not in the MVP

- share links and comments;
- brand kit;
- DXF import or export for factories;
- AI;
- the children's bodies (the men's body is ticket 16, in the MVP since 2026-12-20);
- trousers, jackets and áo dài (after the first four templates).

## Risks

- **The template library is the product.** Each template needs a pattern maker's method and a real sewn toile to check it.
- **Brands work from their own blocks.** Until DXF import exists, brands use Toile to sketch collections and make mockups.
- **AI image tools compete on mockups.** Toile's edge is the sewable pattern and the exact tech pack.
- **Old iPads** (iPadOS 17.5) drape on the CPU: slower.

## Tickets

`.scratch/toile-v2/issues/`, numbered in dependency order. They build on the MVP tickets in `.scratch/toile-mvp/issues/`.
