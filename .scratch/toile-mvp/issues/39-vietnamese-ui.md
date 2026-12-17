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
| Tone marks in the new style, NFC, everywhere the same | "xoá", "hoà", "thuỷ" (as iPadOS) |
| Product and format names stay | Toile, DXF, glTF, WebGPU, PWA |

## Glossary (draft: the user reviews it before the strings are final)

| English | Tiếng Việt |
|---|---|
| piece | chi tiết |
| pattern | rập |
| block | rập gốc |
| seam | đường may |
| seam allowance | đường chừa may |
| notch | dấu bấm |
| dart | pen |
| pleat | ly |
| fold line | đường gập |
| internal line | đường bên trong |
| grainline | canh sợi |
| warp, weft, bias | sợi dọc, sợi ngang, canh xéo |
| fabric | vải |
| avatar | ma-nơ-canh |
| drape (the simulation) | mô phỏng (button "Mô phỏng"; state "Vải đã đứng yên") |
| placement point | điểm đặt |
| mesh edge length | độ dài cạnh lưới |
| stretch, shear, bending | độ giãn, độ trượt, độ cứng uốn |
| density (g/m²), thickness, friction | định lượng, độ dày, ma sát |
| fit map (strain) | bản đồ độ giãn |
| My fabrics, Library fabrics, In this project | Vải của tôi, Vải mẫu, Trong dự án này |
| project | dự án |
| open, save, import, export | mở, lưu, nhập, xuất |
| delete, duplicate, select, drag | xoá, nhân bản, chọn, kéo |
| undo, redo | hoàn tác, làm lại |
| sew, cut, mirror | may, cắt, lật đối xứng |

## Acceptance criteria

- [ ] A language switch next to the theme switch; the first start follows the browser's language; the choice stays after a reload; `<html lang>` follows it.
- [ ] Every user-facing string of the app, of `@toile/ui` (built-in labels such as "Close message") and of the engine (errors, undo labels, preset and fabric type names, default names, status text) comes from the catalogs. The PWA manifest and the splash screen have Vietnamese too.
- [ ] The Vietnamese text follows the rules and the glossary above. The writing guide in the design system has the Vietnamese section and the glossary, and the design system artifact is updated.
- [ ] Fraunces and IBM Plex show every Vietnamese mark (load the Vietnamese subsets; today Fraunces loads only Latin).
- [ ] Numbers in Vietnamese use a decimal comma; number fields accept a comma and a point; files keep a point.
- [ ] Vietnamese text fits: no clipped menu items, buttons, tabs or panel headers in both themes and both densities, on the iPad sizes of ticket 1.
- [ ] Unit tests: every key has both languages, no key is unused, number format and parse in both languages, engine keys map to strings.
- [ ] Browser checks run in English as today (the locale is pinned). A new check switches to Vietnamese, walks the main screens (2D, 3D, the inspector, menus, dialogs, an error, an undo label), finds no English string from the catalog on screen, and runs axe with `lang="vi"`. Screenshots of both languages.
