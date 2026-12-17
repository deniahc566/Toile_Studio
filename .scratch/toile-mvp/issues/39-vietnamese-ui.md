# 39: Vietnamese UI in simple Vietnamese

**What to build:** The user can use Toile in Vietnamese. All text in the app (menus, buttons, panels, dialogs, messages, errors, undo labels, status, help text, the splash screen and the PWA name) shows in Vietnamese, written in a simple, controlled Vietnamese that follows the same rules as our ASD-STE100 English. English stays, and the user can change the language at any time.

**Blocked by:** None (can start immediately). It touches the text of almost every panel, so start it when the tickets that change panels are merged, and merge main often.

**Status:** ready-for-agent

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
| My fabrics, Library fabrics, In this project | Vải của tôi, Vải mẫu, Trong dự án này | plain words |
| project | dự án | common word |
| undo, redo | hoàn tác, làm lại | Vietnamese shortcut lists (VNU), LibreOffice Vietnamese |
| open, save, import, export | mở, lưu, nhập, xuất | common words |
| delete, duplicate, select, drag | xoá, nhân bản, chọn, kéo | common words |
| sew, cut, mirror | may, cắt, lật đối xứng | common words |

Tone marks: the Ministry of Education's spelling rule for textbooks (Quyết định 1989/QĐ-BGDĐT, 2018) puts the mark on the main vowel: "hoà", "quý hoá", "thuỷ thủ". Toile writes "xoá", "hoà", "thuỷ".
Numbers: iPadOS in Vietnamese writes "48,02 GB" and "12,9 inch" (a decimal comma, a space before the unit); Toile does the same.

## Acceptance criteria

- [ ] A language switch next to the theme switch; the first start follows the browser's language; the choice stays after a reload; `<html lang>` follows it.
- [ ] Every user-facing string of the app, of `@toile/ui` (built-in labels such as "Close message") and of the engine (errors, undo labels, preset and fabric type names, default names, status text) comes from the catalogs. The PWA manifest and the splash screen have Vietnamese too.
- [ ] The Vietnamese text follows the rules and the final glossary above (a term not in the glossary is added to it, with its source, before it is used). The writing guide in the design system has the Vietnamese section and the glossary, and the design system artifact is updated.
- [ ] Fraunces and IBM Plex show every Vietnamese mark (load the Vietnamese subsets; today Fraunces loads only Latin).
- [ ] Numbers in Vietnamese use a decimal comma; number fields accept a comma and a point; files keep a point.
- [ ] Vietnamese text fits: no clipped menu items, buttons, tabs or panel headers in both themes and both densities, on the iPad sizes of ticket 1.
- [ ] Unit tests: every key has both languages, no key is unused, number format and parse in both languages, engine keys map to strings.
- [ ] Browser checks run in English as today (the locale is pinned). A new check switches to Vietnamese, walks the main screens (2D, 3D, the inspector, menus, dialogs, an error, an undo label), finds no English string from the catalog on screen, and runs axe with `lang="vi"`. Screenshots of both languages.
