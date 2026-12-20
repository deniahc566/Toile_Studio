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

**Status:** done (on the agent branch; needs review and merge)

- [x] The template format is documented in the README (fields, formula syntax, errors) and has unit tests: a syntax error, an unknown name and a cycle each give a clear error.
- [x] The T-shirt at S, M, L and XL gives closed outlines; the seams that sew together have equal lengths within 1 mm (shoulder, side, sleeve underarm); the sleeve cap is 0–15 mm longer than the armhole (ease), as the method says. These are native tests.
- [x] New from template › T-shirt, then Simulate: the T-shirt sews and rests on the avatar with the seams closed (browser check, CPU = GPU difference 0).
- [x] Changing the size, fit, body length or sleeve length makes the pieces again in one undo step; undo and redo work; the 3D view follows after Simulate.
- [x] File version 12: a design saves its recipe; a version 11 file opens as a detached design; fixture tests. (Done as version **14**: `main` was at 13; a version 13 or older file opens as one detached design.)
- [x] Every formula and size value has a source or is marked assumed; the list is in the Result for review.

## Result

Branch of the agent worktree (2026-12-20). Continued from `wip/v2-01` (template format, evaluator, T-shirt, size chart), checked and finished.

**What is built**
- Template format and evaluator (`crates/engine/src/template/`), the T-shirt (`crates/engine/templates/t-shirt.json`), the Vietnamese women's size chart S–XL (`size-chart-vn-women.json`). README: "Garment templates and designs (v2 ticket 01)".
- `toile_avatar::Measurements` has neck, shoulder, backLength and armLength with ranges (serde default per field: a file or command without them gets the default's). The body does not follow them yet (ticket 02). A body kind (female/male, ticket 02) can be one more field with a serde default.
- Design model (`crates/engine/src/design.rs`): `addDesign`, `setDesignSize`, `setDesignOption`, each one undo step; a remake keeps piece IDs, names, placements, fabric, mesh edge length, layer, seam IDs and tags, and the place on the pattern; an edit that a remake would undo detaches the design in the same step. The mannequin follows the size.
- File version **14** (not 12: `main` was at 13; ticket v2 11 takes 15): `project.designs`; migration 13 → 14 makes one detached design of all pieces and seams.
- Wasm: `designTemplates()`, `sizeCharts()`, the commands and `designs` in the TypeScript protocol. App: File › New from template › T-shirt (`ProjectSession.newFromTemplate`), the Design panel (`app/src/design/DesignPanel.svelte`, inspector, no piece selected). Texts in `en.ts` and `vi.ts`.
- A fix found by the browser check: an avatar's bytes keep only the four body measurements, so `clothSync` compared the project's mannequin (8 values) with the avatar's and waited for the body forever. It now compares the four (`Measurements::same_body`).

- After ticket 03 merged (`claude/sweet-knuth-dx4ipx`): the home screen's T-shirt card starts the design (`newTemplateProject`, `startTemplate` case `tshirt`), and the design editor's toolbar shows its size, fit, body length, sleeve and sleeve length before the fabric (`studio/options.ts`, `designOptions`). The home browser check (Vietnamese, touch) goes home → T-shirt → on the avatar → Simulate → export. File › New from template and the Design panel stay in the advanced editor.

**Numbers**
- Sleeve cap minus armhole (native, per sleeve): 6.5–9.0 mm over S–XL, all fits (limit 0–15 mm). Shoulder, side and underarm seams: equal within 1 mm (native, template and engine).
- Browser (`ONLY="v2 ticket 01"`, SwiftShader): size M at rest after 193 frames, 2 127 vertices, seam gap max 0.50 mm (mean 0.23 mm), 586 vertices touch the body, nearest 1.86 mm (none inside); GPU vs CPU reference after 40 frames: 0 m. Size L (one undo step, undo, redo), Simulate again: at rest after 181 frames, 2 176 vertices, seam gap max 0.46 mm.

**Not done / to know**
- No neckband or facing: the T-shirt is front, back and sleeves. The format can do it (a band with edges sewn to the necklines); not drafted.
- The design editor's toolbar has six options for the T-shirt: at 1366 px the number fields scroll out of view (ticket 03's toolbar layout should fold them).
- The template has no notches (the format and the evaluator support them).
- The seams list shows the sleeve caps as "Δ 3.9 mm" problems: the cap ease is by the method, but `SEAM_TOLERANCE` is 3 mm.
- A seam that the user adds to a live design's pieces goes at the next remake (its points are new). Other edits that a remake would undo detach the design first.
- The default mannequin's neck 34, shoulder 38, back length 41 and arm length 59 cm are assumed; so are the ranges of the four new measurements.
- The sources were read in web search summaries, not opened (see `reached` in the files): a pattern maker should check them and the "assumed" values below.

### Sources and assumed values

**Template sources** (`t-shirt.json`; each was read in a web search summary on 2026-12-20, the pages themselves were not opened):

- `thuvientrithuc`: Học cắt may cơ bản: áo tay căn bản, nách cong, không ben, cổ tròn, https://thuvientrithuc.wordpress.com/2011/08/11/h%E1%BB%8Dc-c%E1%BA%AFt-may-c%C6%A1-b%E1%BA%A3n-ao-tay-can-b%E1%BA%A3n-nach-cong-khong-ben-c%E1%BB%95-tron/
- `binhthuy`: Học cắt may cơ bản: áo tay căn bản, nách cong, không ben, cổ tròn (Công đoàn giáo dục Bình Thủy), http://congdoangiaoduc.binhthuy.vn/index.php?language=vi&nv=news&op=Nu-cong-gia-chanh%2FHoc-cat-may-co-ban-ao-tay-can-ban-nach-cong-khong-ben-co-tron-39
- `maioanh`: May áo căn bản không bành, cổ tròn, https://maioanh.blogspot.com/2010/10/may-ao-can-ban-khong-banh-co-tron.html
- `thietkerap`: Áo tay ráp căn bản không pince, https://thietkerap.com.vn/ao-tay-rap-can-ban-khong-pince/
- `xuongmaychipi`: Rập may áo thun nam nữ, https://xuongmaychipi.com/rap-may-ao-thun-nam-nu/

**T-shirt values** (formula; source):

| Name | Formula | Source |
|---|---|---|
| chestEase | `by fit: fitted 1 [assumed (less than the book's 2 cm)]; regular 2 [thietkerap (2 cm cử động)]; loose 4 [assumed (more than the book's 2 cm)]` | thietkerap |
| chestWidth | `bust / 4 + chestEase` | thietkerap (ngang ngực = Vn/4 + cử động) |
| armholeEase | `by fit: fitted 0; regular 1; loose 2` | assumed (a T-shirt's armhole a little lower than the blouse's) |
| armholeDepth | `bust / 4 + armholeEase` | thuvientrithuc (hạ nách = Vn/4) |
| neckOpening | `1.5` | assumed (a T-shirt's neck opens wider than the blouse's) |
| neckWidth | `neck / 5 + neckOpening` | thuvientrithuc (vào cổ = 2/10 Vc, + neckOpening) |
| neckDrop | `1` | assumed (a T-shirt's front neck a little lower than the blouse's) |
| frontNeckDepth | `neck / 5 + 0.5 + neckDrop` | thuvientrithuc (hạ cổ = 2/10 Vc + 0,5, + neckDrop) |
| backNeckDepth | `2` | assumed |
| shoulderHalf | `shoulder / 2` | maioanh (ngang vai = Rv/2) |
| shoulderDrop | `4` | xuongmaychipi (hạ xuôi vai 4 cm) |
| armholeScoop | `0.5` | binhthuy (nách cong vào 0,5 cm) |
| hipEase | `by fit: fitted 2 [thietkerap (Vm/4 + 2–3)]; regular 3 [thietkerap (Vm/4 + 2–3)]; loose 3 [assumed (the book's largest)]` | thietkerap |
| hemWidth | `max(chestWidth, hip / 4 + hipEase)` | thietkerap (ngang mông = Vm/4 + 2–3; never narrower than the chest (assumed)) |
| shoulderAngle | `angle(S.x - N.x, S.y - N.y)` | assumed (the shoulder line's direction) |
| armholeChord | `angle(U.x - S.x, U.y - S.y)` | assumed (the direction from the shoulder point to the underarm point) |
| capHeight | `bust / 10 + 3` | binhthuy (hạ nách tay = Vn/10 + 3) |
| capTrim | `0.3` | assumed (keeps the cap's ease under 1 cm with the curves here) |
| capDiagonal | `(front.armhole + back.armhole) / 2 - capTrim` | xuongmaychipi (AB = (vòng nách sau + vòng nách trước) / 2, − capTrim) |
| sleeveHalfWidth | `sqrt(capDiagonal * capDiagonal - capHeight * capHeight)` | xuongmaychipi (B on the cap-height line, AB long) |
| sleeveHemHalf | `by sleeve: short sleeveHalfWidth - 1.5; long bust / 10 + 1` | assumed |

**Points:**

| Point | x | y | Source |
|---|---|---|---|
| N | `neckWidth` | `0` | thuvientrithuc (the neck point on the top line) |
| S | `shoulderHalf` | `shoulderDrop` | maioanh (ngang vai, hạ xuôi vai) |
| U | `chestWidth` | `armholeDepth` | thietkerap (ngang ngực on the line of hạ nách) |
| G | `(S.x + U.x) / 2 - armholeScoop * (U.y - S.y) / hypot(U.x - S.x, U.y - S.y)` | `(S.y + U.y) / 2 + armholeScoop * (U.x - S.x) / hypot(U.x - S.x, U.y - S.y)` | binhthuy (the armhole 0,5 cm in from the straight line at its middle) |
| Hs | `hemWidth` | `length` | thietkerap (ngang mông at the hem) |
| Hc | `0` | `length` | thuvientrithuc (dài áo on the centre line) |
| Cb | `0` | `backNeckDepth` | assumed |
| Cf | `0` | `frontNeckDepth` | thuvientrithuc (hạ cổ trước on the centre line) |
| T | `0` | `0` | xuongmaychipi (A, the top of the sleeve) |
| Er | `sleeveHalfWidth` | `capHeight` | xuongmaychipi (B, the underarm point) |
| Wr | `sleeveHemHalf` | `sleeveLength` | assumed |
| Wl | `-sleeveHemHalf` | `sleeveLength` | assumed |
| El | `-sleeveHalfWidth` | `capHeight` | xuongmaychipi (B on the other side) |

**Option defaults and ranges** (all assumed): fit fitted / regular / loose, default regular; body length 40–80 cm, default backLength + 23; sleeve short / long, default short; sleeve length short bust/10 + 6 to 30 cm (default 18), long 40 to 70 cm (default armLength).

**Pieces and curves:**

- back: thuvientrithuc (the back piece, cut on the fold); curves: S→ (assumed (at a right angle to the shoulder)), G→ (assumed (at a right angle to the side)), Cb→ (assumed (at right angles to the fold and to the shoulder)); seam allowance 1 cm, hem 2 cm (assumed)
- front: binhthuy (the front takes its length and armhole from the back); curves: S→ (assumed (at a right angle to the shoulder)), G→ (assumed (at a right angle to the side)), Cf→ (assumed (at right angles to the fold and to the shoulder)); seam allowance 1 cm, hem 2 cm (assumed)
- sleeve: xuongmaychipi (the sleeve, its cap from the armhole); curves: T→ (assumed (flat at the top and at the underarm)), El→ (assumed (flat at the underarm and at the top)); seam allowance 1 cm, hem 2 cm (assumed)

**Size chart** (`size-chart-vn-women.json`; sources: `shopeeDress` Bảng size váy nữ, https://shopee.vn/blog/bang-size-vay-nu/; `shopeeWomen` Bảng size quần áo nữ, https://shopee.vn/blog/bang-size-quan-ao-nu/; `shopeeShirt` Bảng size áo sơ mi nữ, https://shopee.vn/blog/bang-size-ao-so-mi-nu/):

| Measurement | S | M | L | XL |
|---|---|---|---|---|
| height | 157 (assumed (between the sizes around it)) | 162.5 (shopeeWomen (M: 160–165 cm, the middle)) | 165 (assumed (a step above M)) | 167 (assumed (a step above L)) |
| bust | 83 (shopeeDress (S: 81–85 cm, the middle)) | 88 (shopeeWomen (M: 86–90 cm, the middle)) | 92.5 (shopeeShirt (L: 91–94 cm, the middle)) | 97 (shopeeShirt (XL: 95–99 cm, the middle)) |
| waist | 65 (shopeeDress (S: 63–67 cm, the middle)) | 70 (shopeeWomen (M: 68–72 cm, the middle)) | 74.5 (shopeeShirt (L: 73–76 cm, the middle)) | 79 (shopeeShirt (XL: 77–81 cm, the middle)) |
| hip | 89 (shopeeDress (S: 87–91 cm, the middle)) | 94 (shopeeWomen (M: 92–96 cm, the middle (the sportswear table))) | 98 (assumed (4 cm above M)) | 102 (assumed (4 cm above L)) |
| neck | 32 (assumed (1 cm a size)) | 33 (assumed (1 cm a size)) | 34 (assumed (1 cm a size)) | 35 (assumed (1 cm a size)) |
| shoulder | 35 (assumed (1 cm a size)) | 36 (assumed (1 cm a size)) | 37 (assumed (1 cm a size)) | 38 (assumed (1 cm a size)) |
| backLength | 36 (assumed (1 cm a size)) | 37 (assumed (1 cm a size)) | 38 (assumed (1 cm a size)) | 38.5 (assumed (0.5 cm above L)) |
| armLength | 53 (assumed (1 cm a size)) | 54 (assumed (1 cm a size)) | 55 (assumed (1 cm a size)) | 56 (assumed (1 cm a size)) |

Assumed: 8 of 21 values, 3 of 13 points, every curve direction, the option ranges and defaults, and 21 of 32 size values.
