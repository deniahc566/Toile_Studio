# 39: Vietnamese UI in simple Vietnamese

**What to build:** The user can use Toile in Vietnamese. All text in the app (menus, buttons, panels, dialogs, messages, errors, undo labels, status, help text, the splash screen and the PWA name) shows in Vietnamese, written in a simple, controlled Vietnamese that follows the same rules as our ASD-STE100 English. English stays, and the user can change the language at any time.

**Blocked by:** None (can start immediately). It touches the text of almost every panel, so start it when the tickets that change panels are merged, and merge main often.

**Status:** done, except one part of box 3: the design system artifact is not updated (see Result).

## Decisions

- **Two languages, English and Vietnamese.** The first start uses the browser's language (`vi` gives Vietnamese, any other gives English). A language switch sits next to the theme switch. The choice is kept on the device, like the theme. `<html lang>` follows it.
- **One catalog per language, with keys.** No user-facing text stays in a component or in Rust. Engine messages (errors, undo labels, preset names, fabric types, default names) come from the engine as a key and values, and the app shows them in the chosen language. A missing Vietnamese string is a test failure, not a silent English fallback.
- **Data stays as it is.** Names that the user typed (pieces, fabrics, projects) do not change with the language. A default name ("Piece 1" or "Chi tiết 1") is made in the language that is active when the piece is made.
- **Numbers follow the language.** Vietnamese uses a decimal comma and a space before the unit: "3,4 mm". Number fields in Vietnamese accept "3,4" and "3.4". Files (`.toile`, DXF, glTF) keep a decimal point.
- **Shortcuts do not change.**

## Writing rules: simple Vietnamese (in the spirit of ASD-STE100)

These go into the design system's writing guide (`01-writing.md`) as a Vietnamese section, next to the English rules.

| Rule | Example |
|---|---|
| One instruction per sentence | "Chọn hai cạnh. Sau đó chọn May hai cạnh." |
| Instructions: 25 syllables (tiếng) or fewer. Descriptions: 35 or fewer | Tooltips, help, empty states, errors |
| An instruction starts with the verb. No "Hãy", "Vui lòng", "Bạn có thể", "chỉ cần" | "Thêm dấu bấm", not "Bạn hãy thêm một dấu bấm" |
| Active voice, with a clear subject. No "được", "bị" for the passive | "Toile đã lưu rập vào tee-v3.dxf.", not "Rập đã được lưu." |
| No pronoun for the user ("bạn") in instructions | "Chọn một chi tiết." |
| One word, one meaning (the glossary below) | "chi tiết" is always a pattern piece, never "detail" |
| A common Vietnamese word before a rare Sino-Vietnamese one | "dùng", not "sử dụng"; "cần", not "yêu cầu" |
| Condition first, then the instruction | "Nếu đường may còn hở, đóng đường may trước." |
| Buttons and menu items: verb + noun, capital first letter, no full stop | "May hai cạnh", "Xuất rập", "Xoá chi tiết" |
| Errors: what is wrong, then what to do, with numbers and units | "Hai cạnh của đường may S2 không dài bằng nhau. Chênh lệch: 3,4 mm." |
| Confirmations: the title says what happens, the body says the result and if it can be undone | "Xoá chi tiết" / "Toile xoá chi tiết này. Có thể hoàn tác." |
| States: short adjectives or results | "Vải đã đứng yên", "Đã tạm dừng để tiết kiệm pin" |
| Tone marks on the main vowel (Quyết định 1989/QĐ-BGDĐT), NFC, everywhere the same | "xoá", "hoà", "thuỷ" |
| Product and format names stay | Toile, DXF, glTF, WebGPU, PWA |

## Glossary (final, 2026-12-17)

The garment terms are the ones Vietnamese pattern-making textbooks and trade sites use; the software terms are the common ones. Where no Vietnamese source was found, the table says so.

| English | Tiếng Việt | Source |
|---|---|---|
| piece | chi tiết | "Thiết kế mẫu rập nữ" (textbook): "số lượng chi tiết trên mặt phải của rập"; MPattern dictionary: "xoay một chi tiết rập" |
| pattern | rập | thietkerap.com.vn, "Thiết kế mẫu rập nữ" |
| block | rập cơ bản | Sao Đỏ University course outlines: "bộ mẫu cơ bản" |
| seam | đường may | textbooks |
| seam allowance | đường chừa may | English–Vietnamese garment glossaries; textbooks use the verb "chừa" ("cổ chừa 1 cm") |
| notch | dấu bấm | textbook "Mẫu rập sang dấu bấm"; MPattern dictionary "Khớp dấu bấm" |
| dart | pen | Sao Đỏ University: "chuyển đổi pen", "chùm pen" |
| pleat | ly | glossaries ("ly gấp"); "xếp ly" |
| fold line, cut on the fold | đường xếp đôi, xếp đôi | textbook: "thân trước thường được xếp đôi theo chiều dọc canh sợi" |
| internal line | đường nội vi | thietkerapsodo.com (pattern CAD training): "đường nội vi" |
| grainline | canh sợi | textbooks: "dọc canh sợi" |
| warp, weft, bias | sợi dọc, sợi ngang, canh xéo | Hanoi University of Industry papers; textbook "xéo 45 độ" |
| fabric | vải | — |
| avatar | manơcanh | Sao Đỏ University: "đo các thông số kích thước trên manơcanh" |
| grading | nhảy mẫu | Sao Đỏ University: "nhảy mẫu và giác sơ đồ" |
| drape (the property) | độ rủ | Vietnam textile testing centre: "xác định độ rủ" (TCVN 10041-9) |
| simulate (the button), at rest | mô phỏng, vải đã đứng yên | common words |
| fabric weight (g/m²) | định lượng | Hanoi University of Industry (g/m², TCVN 5793) |
| stretch, shear | độ giãn, độ trượt | Hanoi University of Industry: "độ giãn theo hướng sợi dọc và ngang"; shear: no Vietnamese source found |
| bending stiffness | độ cứng uốn | no Vietnamese source found; plain words |
| thickness, friction | độ dày, ma sát | common words |
| placement point | điểm đặt | Toile's own term, plain words |
| mesh edge length | độ dài cạnh lưới | plain words |
| fit map (strain) | bản đồ độ giãn | plain words |
| My fabrics, the library ("Library"), In this project | Vải của tôi, Vải mẫu, Trong dự án này | plain words |
| project | dự án | common word |
| undo, redo | hoàn tác, làm lại | Vietnamese shortcut lists (VNU), LibreOffice Vietnamese |
| open, save, import, export | mở, lưu, nhập, xuất | common words |
| delete, duplicate, select, drag | xoá, nhân bản, chọn, kéo | common words |
| sew, cut, mirror | may, cắt, lật đối xứng | common words |

### Terms added during the work (2026-12-17)

These terms were not in the final glossary. The work had no web access, so no Vietnamese source was checked: they are common words or plain words. The user should review them. The design system's writing guide (`design-system/project/01-writing.md`) has the same table.

| English | Tiếng Việt | Source |
|---|---|---|
| outline (of a piece) | đường bao | plain words |
| point, segment, edge, side (of a seam) | điểm, đoạn, cạnh, bên | common words |
| line, curve (a segment's type) | đường thẳng, đường cong ("Thẳng", "Cong") | common words |
| handle (of a curve) | tay nắm | plain words |
| mesh, to mesh, vertex, triangle | lưới, chia lưới, đỉnh, tam giác | common words (geometry, FEM) |
| grid, snap | ô kẻ, bắt ("Bắt theo ô kẻ") | plain words; "lưới" is the mesh |
| move (a point) | dời | common word ("di chuyển" is longer) |
| type (a value), click, tap, press (a key) | gõ, nhấp, chạm, nhấn | common words; "nhập" is import |
| file, version, device, browser, storage | tệp, phiên bản, thiết bị, trình duyệt, bộ nhớ | common words |
| engine (the WebAssembly core) | bộ máy | plain words |
| menus File, Edit, View | Tệp, Sửa, Xem | common words |
| theme (Light, Dark), language | giao diện (Sáng, Tối), ngôn ngữ | common words |
| zoom (in, out, to fit) | thu phóng (phóng to, thu nhỏ, vừa khung) | common words |
| camera (Reset camera), view (Front view) | góc nhìn, nhìn từ trước | plain words |
| placement, offset, rotation, shift | vị trí trên manơcanh, khoảng cách, góc xoay, độ dời | plain words |
| woven, knit; wales, courses | dệt thoi, dệt kim; cột vòng, hàng vòng | textile terms |
| weight (a mass, g), a weight (to hang), strip, overhang | khối lượng, quả cân, dải vải, đoạn chìa ra | plain words; "định lượng" is g/m² |
| bending length, stretch stiffness | độ dài uốn, độ cứng chống giãn | plain words |
| fits, tight, too tight (the fit map) | vừa, chật, quá chật | common words |
| measurements, default fabric, color code | số đo, vải mặc định, mã màu | common words |
| untitled, sample, front, back (pieces) | chưa đặt tên, mẫu, thân trước, thân sau | common words (pattern making) |
| remove (the last point of a drawing), cancel, close (an outline) | bỏ ("Bỏ điểm cuối"), huỷ, đóng ("Đóng chi tiết") | common words, ticket 43; "xoá" is delete (a command), "bỏ" takes a point away from an outline that is not a piece yet |

### Terms added for ticket 45: the library's fabrics (2026-12-17)

The names of the fabrics of the library and its families. Where a Vietnamese fabric guide or shop uses the name, the table names it (found with a web search; the pages themselves could not be opened). The other names are trade names that no checked Vietnamese source gave: the user should review them.

| English | Tiếng Việt | Source |
|---|---|---|
| the library's headings (one per fabric type): Light wovens, Medium wovens, Knits, Suiting and wool, Heavy wovens | Dệt thoi mỏng, Dệt thoi vừa, Dệt kim, Vải may vest, len, Dệt thoi dày | the first words of the fabric types' names (ticket 26), plain words |
| search (in a list) | tìm | common word |
| stretch (a fabric with elastane), elastane, spandex | co giãn, elastane, spandex | hydrashop.vn ("kaki thun thì pha thêm sợi Spandex để tăng độ co giãn"); fibre names |
| chiffon, georgette (polyester); voile (cotton) | voan chiffon, voan georgette; voan cotton | hydrashop.vn ("Voan bắt nguồn từ 'voile' trong tiếng Pháp – là một loại vải mỏng, trơn và nhẹ") |
| organza (silk) | organza tơ tằm | trade name; no Vietnamese source checked |
| taffeta | tafta | fptshop.com.vn ("Vải tafta là gì?": vải dệt trơn bóng, từ tơ tằm, sợi tổng hợp, acetate, polyester) |
| crepe, viscose (rayon), oxford | crepe, rayon (viscose), oxford | trade names; no Vietnamese source checked |
| linen | lanh (linen) | hydrashop.vn ("Lanh (linen)") |
| khaki (cotton twill), stretch khaki | kaki, kaki thun | hydrashop.vn ("Kaki không thun", "kaki thun") |
| corduroy, velvet | nhung tăm, nhung | trade names; no Vietnamese source checked |
| canvas | canvas | hydrashop.vn lists "vải thô (canvas)" |
| wool crepe, wool flannel, wool coating | len crepe, len flannel, dạ | fptshop.com.vn ("Vải dạ là gì?": dạ lông cừu, dạ tweed, dạ lì); "len crepe", "len flannel": trade names, no source checked |
| cotton–spandex jersey | thun cotton 4 chiều | shop listings ("co giãn 4 chiều") |
| piqué (a knit) | thun cá sấu | fptshop.com.vn ("Vải Lacoste, còn được gọi là vải thun cá sấu … áo polo") |
| rib knit, interlock | thun gân, interlock | trade names; no Vietnamese source checked |
| fleece, French terry | nỉ bông, nỉ da cá | hydrashop.vn ("Nỉ bông (nỉ cotton)"); "nỉ da cá": trade name, no source checked |
| scuba (a double knit) | scuba | trade name; no Vietnamese source checked |

Two choices to review: the Simulate button is "Chạy mô phỏng" (the menu is "Mô phỏng", and a menu and a button with the same name confuse a screen reader); the placement points on the avatar are "Thân, phía trước", "Hông, phía sau" … so that "thân trước" stays the front piece of a pattern.

### Terms added for ticket 64: the knits' bending (2026-12-17)

Words of the knit presets' source texts. No Vietnamese source was checked: the user should review them.

| English | Tiếng Việt | Source |
|---|---|---|
| estimate (a value) | ước lượng | common word; no source checked |
| geometric mean | trung bình nhân | the school mathematics term |
| median | trung vị | the school mathematics term |
| check (a value against a measurement) | kiểm chứng | common word; no source checked |
| patent application | đơn sáng chế | plain words (the law's term is "đơn đăng ký sáng chế"); no source checked |

### Terms added for v2 ticket 03: the home screen and the design editor (2026-12-20)

No Vietnamese source was checked (no web access): the user should review them. "Chi tiết" stays the pattern piece, so a *detail* of a design (a collar, a sleeve, a pocket) is "bộ phận".

| English | Tiếng Việt | Source |
|---|---|---|
| template (a garment to start a design from) | mẫu thiết kế | plain words; "mẫu" is a sample or a pattern in the trade |
| detail (a collar, sleeve, pocket, ruffle that you add to a design) | bộ phận | plain words; not "chi tiết" (a pattern piece) |
| print (a repeat pattern on a fabric), logo | hoạ tiết, logo | common words (QĐ 1989: "hoạ") |
| uploads (your own pictures) | Tải lên | common word |
| the library (the left bar of the design editor: Templates, Details, Fabrics, Prints, Avatar, Uploads) | thư viện | common word; not "Vải mẫu", which is the fabric library |
| Home (the home screen) | Trang chủ | common word |
| Advanced (the MVP's pattern editor) | Nâng cao | common word |
| editor | trình chỉnh sửa | common word |
| toolbar | thanh công cụ | common word |
| design (a garment in a project), "Options: Design" | thiết kế, "Tuỳ chọn: Thiết kế" | common words |
| T-shirt; blank pattern | áo thun; rập trống | common words (hydrashop.vn and shops: "áo thun") |
| Soon | Sắp có | common words |
| later version | phiên bản sau | common words |
| ruffle, collar, sleeve, pocket | bèo, cổ áo, tay áo, túi | textbooks and shops |
| colorway | phối màu | plain words; no source checked |
| fabric look (the surface of a fabric) | bề mặt vải | plain words |
| scale (of a print) | tỉ lệ | common word |
| Show: 3D, Pattern, Both | Hiển thị: 3D, Rập, Cả hai | common words |

### Terms added for v2 ticket 11: prints, logos, uploads and colorways (2026-12-20)

No Vietnamese source was checked (no web access in the agent's session): the user should review them. "Hoạ tiết" for Prints was already the library tab of v2 ticket 03.

| English | Tiếng Việt | Source |
|---|---|---|
| print (an image that repeats on the fabric) | hoạ tiết | common word (garment trade: "hoạ tiết in"); v2 ticket 03's library tab |
| repeat, repeat width | mẫu lặp, độ rộng mẫu lặp | plain words |
| logo | logo | trade word |
| colorway | phối màu | trade word ("bảng phối màu"); no source checked |
| upload (verb), uploads | tải lên, ảnh đã tải lên | common words |
| image | ảnh | common word |
| weave, sheen (the 3D look) | kiểu dệt, độ bóng | plain words |

Tone marks: the Ministry of Education's spelling rule for textbooks (Quyết định 1989/QĐ-BGDĐT, 2018) puts the mark on the main vowel: "hoà", "quý hoá", "thuỷ thủ". Toile writes "xoá", "hoà", "thuỷ".
Numbers: iPadOS in Vietnamese writes "48,02 GB" and "12,9 inch" (a decimal comma, a space before the unit); Toile does the same.

## Acceptance criteria

- [x] A language switch next to the theme switch; the first start follows the browser's language; the choice stays after a reload; `<html lang>` follows it.
- [x] Every user-facing string of the app, of `@toile/ui` (built-in labels such as "Close message") and of the engine (errors, undo labels, preset and fabric type names, default names, status text) comes from the catalogs. The PWA manifest and the splash screen have Vietnamese too.
- [ ] The Vietnamese text follows the rules and the final glossary above (a term not in the glossary is added to it, with its source, before it is used). The writing guide in the design system has the Vietnamese section and the glossary, and the design system artifact is updated. **Not met:** the artifact is not updated (it belongs to the old account; HANDOFF.md). The added terms have no checked Vietnamese source (no web access): "Terms added during the work" above.
- [x] Fraunces and IBM Plex show every Vietnamese mark (load the Vietnamese subsets; today Fraunces loads only Latin).
- [x] Numbers in Vietnamese use a decimal comma; number fields accept a comma and a point; files keep a point.
- [x] Vietnamese text fits: no clipped menu items, buttons, tabs or panel headers in both themes and both densities, on the iPad sizes of ticket 1.
- [x] Unit tests: every key has both languages, no key is unused, number format and parse in both languages, engine keys map to strings.
- [x] Browser checks run in English as today (the locale is pinned). A new check switches to Vietnamese, walks the main screens (2D, 3D, the inspector, menus, dialogs, an error, an undo label), finds no English string from the catalog on screen, and runs axe with `lang="vi"`. Screenshots of both languages.

## Result

- **Catalogs:** `app/src/i18n/en.ts` and `vi.ts`, 549 keys each (the engine's 155 keys included: errors, undo labels, value names, load and mesh errors, preset names and sources, fabric types, placement points). `vi.ts` is typed `Record<MessageKey, string>`: a missing text is a type error. `@toile/ui` has 11 built-in texts of its own (`ui/src/lib/i18n.ts`).
- **Engine:** no text for the person in Rust. `toile_engine::message::Message` (key + values) for `CommandError`, `LoadError`, `AllowanceError` and `MeasurementError`; undo labels are keys; `FabricPreset` lost `name`, `source` and `assumed`, `FabricType` lost `name`, the avatar's `ArrangementPoint` lost `label`; `MeshError::key`. `newProject`, `addPiece`, `addFabric` and the samples take their names from the app. The project file is unchanged (version 10, no migration: it never held the preset texts).
- **App:** every component, store and message (toasts, hints, notices, status bar, dialogs, the bending guide, the splash) takes its text from the catalogs. Storage errors are keys. Errors without an engine message show a general text in the language (their English text goes to the console).
- **Page:** `<html lang>`, the description and the manifest (`manifest.vi.webmanifest`) follow the language; `<noscript>` has both.
- **Tests:** `app/src/tests/i18n.test.ts` (9 tests), `ui/src/tests/i18n.test.ts` (4), a language test in `App.test.ts`; the Rust tests check every error key and the data keys. Browser: `browser-test-i18n.mjs`, 4 checks (first start and switch with the Vietnamese font files loaded; the walk with no English text and axe with `lang="vi"` on 6 screens; no clipped text on iPad landscape and portrait, touch and compact, Ecru and Nocturne, with the four menus open). The other checks pin `en-US`.
- **Check (2026-12-17, after merging main with ticket 41):** `npm run check:all`: Rust fmt, clippy and tests pass; `@toile/ui` check, 51 tests and build pass; the app's svelte-check, 43 test files (372 tests) and build pass; browser 109 passed, 8 failed. Six failures were mine and are fixed: the Fabric section's "Library" field had taken the text "Library fabrics" (Fabric 18, Fabric 30, My fabrics, Export glTF and the CPU fabric change could not find it), and the marquee check read the refusal's English text in the console (it is the key now). Two were the checks that HANDOFF.md calls flaky under load ("Show mesh: the page stays responsive", the CPU bodice's "no long task", 156 ms; the load average was 7 to 11). Each of the eight passes when it runs alone after the fixes, and the WebGL2 checks pass after the last merge of main (a CI change). No full run after the fixes.
