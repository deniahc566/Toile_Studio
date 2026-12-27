# Writing (ASD-STE100)

All text in Toile follows ASD-STE100 Simplified Technical English, Issue 9 (January 2025). The standard is free from ASD on request. Many people who use Toile read English as a second language; STE makes each sentence mean one thing.

`app/src/tests/i18n.test.ts` checks the rules that a test can check in `en.ts` (marked ✓ below; ticket 62). A procedural sentence is one that starts with an instruction verb. The sources of the library fabrics (`preset.*`, `source.*`) are references and are not checked.

## Rules we apply

| Rule | In Toile |
|---|---|
| One instruction per sentence | "Select two edges. Then select Sew edges." |
| Procedural sentences: 20 words or fewer (✓) | Tooltips, help text, empty states, error text |
| Descriptive sentences: 25 words or fewer (✓) | Help pages, onboarding |
| Imperative for instructions | "Add a notch", not "You can add a notch" |
| Active voice | "Toile saved the pattern as tee-v3.dxf.", not "The pattern was saved." |
| Simple tenses only (present, past, future) | No "has been", no "would" |
| No -ing forms except in technical names (✓: bending, shirting, suiting) | "Cloth active", not "Simulating"; "Save in progress", not "Saving" |
| Articles before nouns where possible | "Delete the piece" |
| Noun clusters of three words or fewer | "Mesh edge length" is the limit |
| No contractions (✓) | "do not", never "don't" |
| One word, one meaning | "piece" is always a pattern piece; never "part", "panel" or "shape" |
| Warnings first | Put the condition before the instruction: "If the seam is open, close it first." |

## Patterns

- **Buttons and menu items:** verb + noun, sentence case, no punctuation. "Sew edges", "Export pattern", "Delete piece".
- **Tooltips:** the command name and shortcut, or one sentence. "Add a notch  N".
- **Errors:** say what is wrong, then what to do, with numbers and units. "The lengths of seam S2 are not equal. Difference: 3.4 mm."
- **Field help:** give the valid value. "Use a value from 2 to 40 mm."
- **Confirmations:** the title says what happens ("Delete the piece"), the body says the result and if it can be undone.
- **Empty states:** one sentence that says what to do first. "Draw a piece or import a DXF file."
- **States:** adjectives or past participles. "Drape settled", "Paused to save battery".

## Glossary: technical nouns

Industry terms are technical nouns in STE. Use these spellings and meanings only.

| Term | Meaning |
|---|---|
| piece | One pattern piece (2D shape that is cut from fabric) |
| pattern | All pieces of one garment |
| block | A base pattern used to make other patterns |
| seam | A connection between two edges |
| seam allowance | The fabric between the seam line and the cut edge |
| notch | A mark on an edge that aligns two pieces |
| dart | A tapered fold sewn into a piece to give it shape |
| pleat | A fold of fabric held at the top |
| fold line | A line where the fabric folds; a piece can be mirrored on it |
| internal line | A line inside a piece (for darts, folds, placement) |
| fold angle | How far the fabric folds at an internal line or a seam (a facing turned in): 0° is flat, 180° is folded flat |
| right side, wrong side | The face of the fabric that shows on the garment, and the face inside |
| grainline | The direction of the warp on a piece |
| warp, weft, bias | Lengthwise yarns, crosswise yarns, 45 degrees between them |
| toile | A test garment; in Toile, the 3D garment |
| avatar | The 3D body |
| drape | The simulation that makes the fabric hang on the avatar |
| colorway | One set of colors for a garment |
| design | One garment in a project |
| collection | The designs of one project |
| line sheet | A page for buyers with each design and its colorways |
| outfit | Two designs worn together: one underneath, one on top ("bộ đồ", "mặc trong", "mặc ngoài") |
| grading | Making the pattern in other sizes |
| POM | Point of measure |
| mesh edge length | The target length of the mesh edges on a piece, in mm |
| strain, stress, pressure | The three map types |

## Glossary: technical verbs

Use these verbs for their technical meaning: **sew, cut, grade, drape, mirror** (garment processes) and **open, save, import, export, delete, undo, redo, select, drag, duplicate** (software processes).

Check each new word against the Issue 9 dictionary before it goes into the product. This glossary is a draft until that check is done.

## Words to avoid

| Avoid | Use |
|---|---|
| Particle distance | Mesh edge length |
| Arrangement point | Placement point |
| Simulate, simulating | Drape, Drape active |
| Panel (for a piece) | Piece |
| OK, Yes, Submit | The name of the result: "Delete piece" |
| Please, simply, just (✓) | (nothing) |

# Tiếng Việt: simple Vietnamese (ticket 39)

Toile also shows its interface in Vietnamese. The Vietnamese text follows the same idea as STE: one sentence means one thing, and one word has one meaning. The texts are in the app's catalogs (`app/src/i18n/en.ts` and `vi.ts`, by key); `app/src/tests/i18n.test.ts` checks the rules that a test can check (marked ✓ below).

## Rules (quy tắc)

| Rule | Example |
|---|---|
| One instruction per sentence | "Chọn hai cạnh. Sau đó chọn May hai cạnh." |
| Instructions: 25 syllables (tiếng) or fewer. Descriptions: 35 or fewer (✓ 35) | Tooltips, help, empty states, errors |
| An instruction starts with the verb. No "Hãy", "Vui lòng", "Bạn có thể", "chỉ cần" (✓) | "Thêm dấu bấm", not "Bạn hãy thêm một dấu bấm" |
| Active voice, with a clear subject. No "được", "bị" for the passive (✓) | "Toile đã lưu rập vào tee-v3.dxf.", not "Rập đã được lưu." |
| No pronoun for the user ("bạn") in instructions (✓) | "Chọn một chi tiết." |
| One word, one meaning (the glossary below) | "chi tiết" is always a pattern piece, never "detail" |
| A common Vietnamese word before a rare Sino-Vietnamese one (✓ "sử dụng", "yêu cầu") | "dùng", not "sử dụng"; "cần", not "yêu cầu" |
| Condition first, then the instruction | "Nếu đường may còn hở, đóng đường may trước." |
| Buttons and menu items: verb + noun, capital first letter, no full stop | "May hai cạnh", "Xuất rập", "Xoá chi tiết" |
| Errors: what is wrong, then what to do, with numbers and units | "Hai cạnh của đường may S2 không dài bằng nhau. Chênh lệch: 3,4 mm." |
| Confirmations: the title says what happens, the body says the result and if it can be undone | "Xoá dự án" / "Toile xoá "Áo sơ mi" khỏi thiết bị này. Không thể hoàn tác." |
| States: short adjectives or results | "Vải đã đứng yên", "Đã tạm dừng" |
| Tone marks on the main vowel (Quyết định 1989/QĐ-BGDĐT), NFC, everywhere the same (✓) | "xoá", "hoà", "thuỷ" |
| Numbers: a decimal comma and a space before the unit (✓ in the catalogs) | "3,4 mm", "12,9 inch"; files (`.toile`, DXF, glTF) keep a decimal point |
| Product and format names stay | Toile, DXF, glTF, WebGPU, PWA |

Names that the person typed (pieces, fabrics, projects) do not change with the language. A default name is made in the language that is active when the thing is made ("Chi tiết 1", "Chưa đặt tên").

## Glossary (thuật ngữ)

The final glossary of ticket 39 (2026-12-17), with its sources in the ticket file. The garment terms are the ones of Vietnamese pattern-making textbooks and trade sites; the software terms are the common ones.

| English | Tiếng Việt |
|---|---|
| piece | chi tiết |
| pattern | rập |
| block | rập cơ bản |
| seam | đường may |
| seam allowance | đường chừa may |
| notch | dấu bấm |
| dart | pen |
| pleat | ly |
| fold line, cut on the fold | đường xếp đôi, xếp đôi |
| internal line | đường nội vi |
| fold angle | góc gấp |
| right side, wrong side | mặt phải, mặt trái (vải) |
| grainline | canh sợi |
| warp, weft, bias | sợi dọc, sợi ngang, canh xéo |
| fabric | vải |
| avatar | manơcanh |
| grading | nhảy mẫu |
| drape (the property) | độ rủ |
| simulate (the button), at rest | mô phỏng ("Chạy mô phỏng"), vải đã đứng yên |
| fabric weight (g/m²) | định lượng |
| stretch, shear | độ giãn, độ trượt |
| bending stiffness | độ cứng uốn |
| thickness, friction | độ dày, ma sát |
| placement point | điểm đặt |
| mesh edge length | độ dài cạnh lưới |
| fit map (strain) | bản đồ độ giãn |
| My fabrics, the library ("Library"), In this project | Vải của tôi, Vải mẫu, Trong dự án này |
| project | dự án |
| undo, redo | hoàn tác, làm lại |
| open, save, import, export | mở, lưu, nhập, xuất |
| delete, duplicate, select, drag | xoá, nhân bản, chọn, kéo |
| sew, cut, mirror | may, cắt, lật đối xứng |

**The user approved the added terms below on 2026-12-23** (all the tables up to v2 ticket 18), so they stay as they are. Where a table says that the user should review them, that is done. What the tables say about sources still holds: most terms have none, so change one if a pattern maker or a sample room uses another word. "Line sheet" stays "line sheet".

### Terms added during the work on ticket 39

These terms were not in the final glossary. No Vietnamese source was checked for them (the work had no web access): they are common words or plain words, and the user should review them.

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

### Terms added in ticket 44 (the avatar's measurements)

No Vietnamese source was checked (no web access): the user should review them. English uses the glossary's "avatar" for the section ("Avatar", "Change avatar measurements"), not "mannequin".

| English | Tiếng Việt | Source |
|---|---|---|
| height, bust, waist, hip (body measurements) | chiều cao, vòng ngực, vòng eo, vòng mông | common words of pattern making (Vn, Ve, Vm); no source checked |
| Reset measurements | Đặt lại số đo | as "Đặt lại góc nhìn" (Reset camera) |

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

### Terms added for ticket 64: the knits' bending (2026-12-17)

Words of the knit presets' source texts. No Vietnamese source was checked: the user should review them.

| English | Tiếng Việt | Source |
|---|---|---|
| estimate (a value) | ước lượng | common word; no source checked |
| geometric mean | trung bình nhân | the school mathematics term |
| median | trung vị | the school mathematics term |
| check (a value against a measurement) | kiểm chứng | common word; no source checked |
| patent application | đơn sáng chế | plain words (the law's term is "đơn đăng ký sáng chế"); no source checked |

### Terms added for ticket 47: darts and pleats (2026-12-17)

"Pen" and "ly" are in the final glossary. The words around them were not: no Vietnamese source was checked (no web access), so the user should review them. English uses the glossary's "dart" and "pleat", and "knife pleat", "box pleat", "apex", "legs" of a dart as the pattern-making terms.

| English | Tiếng Việt | Source |
|---|---|---|
| knife pleat, box pleat | ly dao, ly hộp | the words of the project's gap list (`.scratch/toile-mvp/gap-list.md`); no source checked |
| apex (of a dart), legs (of a dart) | đầu pen, cạnh pen | plain words of pattern making; no source checked |
| width, length, angle (of a dart) | độ rộng, độ dài, góc ("độ rộng pen") | common words |
| depth (of a pleat), fold lines (of a pleat), the folds | độ sâu ("độ sâu ly"), đường gấp, nếp gấp | plain words; no source checked |
| type (knife or box) | kiểu ("Kiểu ly") | common word |

### Terms added in ticket 62 (the UI/UX pass for iPad)

No Vietnamese source was checked: the user should review them.

| English | Tiếng Việt | Source |
|---|---|---|
| Settings (the header button and its panel) | Cài đặt | common word (iPadOS says "Cài đặt"); no source checked |
| density (Auto, Compact, Touch) | mật độ (Tự động, Gọn, Cảm ứng) | plain words; no source checked |

### Terms added for ticket 46: the layers and the collision of the cloth (2026-12-17)

No Vietnamese source was checked (no web access): the user should review them.

| English | Tiếng Việt | Source |
|---|---|---|
| layer (of a piece in the cloth: "Layer", "Layer 1", "Change layer") | lớp ("Lớp", "Lớp 1", "Đổi lớp") | common word; unchecked (no source) |
| cloth collision, to collide ("Collide cloth with cloth", "Change cloth collision") | va chạm vải, va chạm ("Va chạm vải với vải", "Đổi va chạm vải") | common word (physics); unchecked (no source) |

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

### Terms added for v2 ticket 02: the avatar's body (2026-12-20)

No Vietnamese source was checked (the measurement names of tailors' guides were not reached): the user should review them. The English follows CLO 3D's avatar editor in plain words.

| English | Tiếng Việt | Source |
|---|---|---|
| body (the kind of avatar body: female; male in ticket 16) | Giới tính: Nữ (Nam) | plain words; the user asked for "giới tính" |
| neck, shoulder width, back length, arm length | vòng cổ, rộng vai, dài eo sau, dài tay | v2 ticket 01's terms |
| under-bust, upper arm, thigh, crotch height | vòng chân ngực, vòng bắp tay, vòng đùi, chiều cao đáy | common words of tailoring; no source checked ("chiều cao đáy": from the crotch to the floor) |
| More measurements | Thêm số đo | plain words |
| Set by you (a detail that no longer follows the main measurements) | Đặt riêng | plain words (no "bạn": ticket 39's rules) |
| On the avatar: 36.2 cm (what the generated body measures) | Trên manơcanh: 36,2 cm | plain words |
| saved body, Save as my body | bộ số đo đã lưu, Lưu thành số đo của tôi | plain words |

### Terms added for v2 ticket 05: details, necklines and sleeves (2026-12-22)

No Vietnamese source was checked (the pages on these terms were not reached): the user should review them. A *detail* of a design stays "bộ phận" (not "chi tiết", the pattern piece).

| English | Tiếng Việt | Source |
|---|---|---|
| neckline (the kind of attach point); round neck, V neck, boat neck, square neck | cổ áo; cổ tròn, cổ chữ V, cổ thuyền, cổ vuông | tailors' words ("cổ tim" is the V neck's other name); no source checked |
| neckband (a rib band), facing | bo cổ, nẹp cổ | tailors' words; no source checked |
| neck depth, neck width (half), neckband width, facing width | hạ cổ, rộng cổ (nửa), bản bo cổ, bản nẹp cổ | "hạ cổ" and "vào cổ" are the books' words (ticket 01's sources); the rest are plain words |
| sleeve (the kind of attach point); sleeveless, cap sleeve, short sleeve, three-quarter sleeve, long sleeve, puff sleeve | tay áo; không tay, tay con, tay ngắn, tay lỡ, tay dài, tay phồng | tailors' and shops' words ("tay lỡ" is the three-quarter sleeve, "tay con" the cap sleeve); no source checked |
| puff (how much the cap is gathered) | độ phồng | plain words |
| eased (a seam whose sides differ by plan: the cap of a sleeve), stretched (a rib band shorter than its neckline) | nhún, kéo giãn | "nhún" is the sewing word for ease and gathers; no source checked |
| planned ease | độ nhún theo kế hoạch | plain words |
| turned hem | gấu lật | common word |
| hem, waist (the other kinds of attach point) | gấu, eo | common words ("lai" is the southern word for the hem: one word in the app) |
| Remove (a detail), None | Bỏ, Không có | common words |
| More (the toolbar menu with the options of a detail) | Thêm | common word |

### Terms added for v2 ticket 16: the male body (2026-12-22)

No Vietnamese source was checked: the user should review them.

| English | Tiếng Việt | Source |
|---|---|---|
| Male (the kind of avatar body) | Nam | plain word; pairs with "Nữ" (ticket 02) |
| chest (a man's bust, the first girth of the male body) | vòng ngực | the same measurement as the women's "vòng ngực"; the English word follows the body |

### Terms added for v2 ticket 06: the skirt (2026-12-22)

The names of the Vietnamese method the skirt is drafted by (read in web search summaries; the pages themselves could not be opened). The others are plain words: the user should review them.

| English | Tiếng Việt | Source |
|---|---|---|
| A-line skirt | chân váy chữ A | thietkerap.com.vn ("thiết kế rập váy chữ A"), search summary |
| waist of a skirt, waistband | lưng váy | plain words of pattern making; no source checked |
| zip (the closure) | khoá kéo | the sewing sites of the search summaries write "dây kéo" (thietkerap.com.vn) and "khoá kéo"; "khoá kéo" is used |
| elastic waist | lưng thun | common shop words; no source checked |
| skirt length | dài váy | thietkerap.com.vn ("dài váy"), search summary |

### Terms added for v2 ticket 06: the dress (2026-12-22)

The tailor's words come from the notes of the template files; their sources were read in web search summaries only. The others are plain words: the user should review them.

| English | Tiếng Việt | Source |
|---|---|---|
| shift dress | đầm suông | common shop words; no source checked. "Đầm", as the sources write (thietkerap.com.vn), not "váy liền" |
| bodice, skirt (the parts of a dress) | thân áo, thân váy | plain words of pattern making; no source checked |
| bust dart, waist dart | pen ngực, pen eo | thietkerap.com.vn, search summary; "pen" is the app's word for a dart |
| dart width | tô bản pen | thietkerap.com.vn ("tô bản pen ngực"), search summary |
| bust point, bust point depth, distance between the bust points | đầu ngực, hạ ngực, dang ngực | tailors' words; no source checked |
| waist depth, hip depth | hạ eo, hạ mông | thietkerap.com.vn, search summary |
| hem width, hem flare | ngang gấu, phần xoè gấu | "gấu" is the app's word (the sources write "lai") |
| waistband height | bản lưng | plain words of pattern making; no source checked |

### Terms added for v2 ticket 07: the shirt and its collars (2026-12-22)

Some words come from the notes of the template files; their sources were read in web search summaries only. The others are plain words: the user should review them.

| English | Tiếng Việt | Source |
|---|---|---|
| shirt | áo sơ mi | thietkerap.com.vn ("áo sơ mi"), search summary |
| yoke | đô áo | dungpham1985.blogspot.com ("đô áo"), search summary |
| placket, button overlap, front edge | nẹp, giao khuy, mép giao khuy | thietkerap.com.vn ("giao khuy", "nẹp"), search summary |
| cuff | măng sét | badass.vn ("măng sét"), search summary |
| collar stand, collar (leaf), shirt collar | chân cổ, lá cổ, cổ sơ mi | hocthietkefree.wordpress.com, vainghia.vn ("chân cổ", "lá cổ"), search summaries |
| mandarin collar | cổ trụ | common shop word; no source checked |
| Peter Pan collar | cổ lá sen | hoc247.net, vietjack.com ("bâu lá sen"), search summaries; "cổ" is the northern word for "bâu" |
| topstitch (a seam that shows on the face) | diễu | ticket 17's term |
| topstitched collar (v2 ticket 21) | diễu lá cổ | "diễu" (ticket 17) and "lá cổ" above; no source checked |

### Terms added for v2 ticket 15: leaving the template (2026-12-22)

No Vietnamese source was checked: the user should review them.

| English | Tiếng Việt | Source |
|---|---|---|
| Edit pattern (opens the design's pieces in the advanced editor) | Sửa rập | plain words; "rập" is the trade word for a pattern |
| leave the template (a design keeps its pieces, not its options) | tách khỏi mẫu | plain words; not "thoát" (to leave a screen) |

### Terms added for v2 ticket 14: how it is drafted (2026-12-22)

No Vietnamese source was checked: the user should review them. "Cử động", "ngang ngực", "ngang vai", "hạ nách", "hạ cổ", "vào cổ", "hạ xuôi vai", "hạ nách tay" are the words that the sources of the template files use (most were read only in a search summary). The notes of the template files have their texts in `app/src/drafting/notes.ts`.

| English | Tiếng Việt | Source |
|---|---|---|
| How it is drafted; step, formula, value | Cách dựng rập; bước, công thức, giá trị | "dựng rập" is the trade's word for drafting a pattern; no source checked |
| source, note, assumed | nguồn, ghi chú, giả định | "giả định" is the ticket's word |
| Not checked: read only in a search summary | Chưa kiểm chứng: chỉ đọc trong bản tóm tắt tìm kiếm | plain words |
| chest ease, hip ease; armhole depth; front neck depth, neck width | cử động ngực, cử động mông; hạ nách; hạ cổ trước, vào cổ | the template's sources |
| across, down (a point) | ngang, dọc | plain words |
| curve, handle (of a curve), direction | đường cong, tay nắm, hướng | as in the advanced editor |
| shoulder line, armhole, side seam, hem, neckline | vai con, vòng nách, sườn, gấu, vòng cổ | tailors' words; no source checked |

### Terms added for v2 ticket 17: trims (2026-12-22)

No Vietnamese source was checked: the user should review them. English: "zipper" (the American word, as the rest of the catalog), "topstitch" for the thread that shows.

| English | Tiếng Việt | Source |
|---|---|---|
| trim (button, zipper, topstitch) | phụ liệu | the trade's word for what goes on a garment besides the fabric |
| button, front buttons | cúc, hàng cúc trước | "cúc" (North), not "nút" |
| zipper; visible, invisible | khoá kéo; lộ răng, giọt lệ | "giọt lệ" is the shop word for an invisible zipper |
| topstitch, topstitched hems | đường diễu, diễu gấu | "diễu" is the tailors' word |
| rows (of stitches), from edge | số đường, cách mép | plain words |
| distance (between buttons) | khoảng cách | plain words; not "spacing" in English (STE: no -ing form) |
| cap of the sleeve (back, front), underarm seam of the sleeve | đầu tay (sau, trước), sườn tay | tailors' words; no source checked |

### Terms added for v2 ticket 10: mockup images and the 360° video (2026-12-22)

No Vietnamese source was checked: the user should review them. "Mockup" stays "mockup" (the word that print shops and sellers use); "manơcanh" and "phối màu" are the app's words.

| English | Tiếng Việt | Source |
|---|---|---|
| mockup image | ảnh mockup | the English word as it is used in Vietnamese; no source checked |
| ghost mannequin (the garment as worn, without the avatar) | manơcanh tàng hình | the photographers' effect, in plain words; no source checked |
| background (of an image); white, theme color, transparent | nền; trắng, màu giao diện, trong suốt | common words |
| front, back, side (a view) | mặt trước, mặt sau, mặt bên | common words |
| 360° video, one turn | video xoay 360°, một vòng | common words |
| frame (of a video) | khung hình | the common word for video |
| Share, Download, Download zip | Chia sẻ, Tải xuống, Tải tệp zip | the words of iOS and of browsers |

### Terms added for v2 ticket 32: final pictures (2026-12-25)

No Vietnamese source was checked: the user should review them.

| English | Tiếng Việt | Source |
|---|---|---|
| quality (of a picture); final, quick | chất lượng; hoàn thiện, nhanh | common words |
| light (of a picture) | ánh sáng | common word |
| soft box (a photo light) | đèn hộp | photographers' word (softbox); no source checked |
| window (light from a window), dramatic | cửa sổ, tương phản | plain words |
| finer cloth | vải mịn hơn | plain words for a finer mesh |
| shaded white (a background) | trắng chuyển sắc | plain words for a gradient |

### Terms added for v2 ticket 12: the collection (2026-12-22)

No Vietnamese source was checked: the user should review them. "Line sheet" stays "line sheet" (the word that brands and buyers use), as "mockup" does.

| English | Tiếng Việt | Source |
|---|---|---|
| design (one garment of a project) | thiết kế | the app's word since ticket 03 |
| collection (the designs of a project) | bộ sưu tập | the common word of fashion |
| line sheet | line sheet | the English word as it is used in Vietnamese; no source checked |
| move left, move right (a design in the strip) | chuyển sang trái, chuyển sang phải | plain words |

## In the code

- **A text for the person is never in a component or in Rust.** A component calls `t('key', values)` (`app/src/i18n/i18n.svelte.ts`); `@toile/ui` has its own few built-in texts (`ui/src/lib/i18n.ts`, "Close message") in the language of `ToileProvider`.
- **The engine gives a key and values** (`toile_engine::message`): errors, undo labels and the names of values in a sentence. The app shows them with `engineText()`. A new key goes into the engine's list and into both catalogs (the tests fail otherwise).
- **Plurals:** `{count|piece|pieces}` takes the first word when `count` is 1. Vietnamese has no plural forms and writes the word once.
- **Numbers:** `num()`, `plain()`, `formatLength()` write a decimal comma in Vietnamese; the number fields take a comma and a point. Never use these for files.

### Terms added for v2 ticket 08: edit on the 3D garment (2026-12-22)

No Vietnamese source was checked: the user should review them.

| English | Tiếng Việt | Source |
|---|---|---|
| Body (the part of a garment without its details) | Thân | the trade word for the front and back pieces; no source checked |
| Neckline; Sleeves; Hem; Waist | Cổ áo; Tay áo; Gấu; Eo | the words of the Details tab (ticket 05); "Eo" plain word |
| Style (the detail on a part) | Kiểu | plain word |
| {option} on the garment (the name of a handle) | {option} trên mẫu 3D | plain words; no source checked |


### Terms added for v2 ticket 13: the tech pack (2026-12-22)

No Vietnamese source was checked: the user should review them. "(?)" marks a term that is not sure.

| English | Tiếng Việt | Source |
|---|---|---|
| Tech pack | Tài liệu kỹ thuật | plain words; no source checked (?) |
| Flats (the technical drawings) | Hình vẽ phẳng | plain words (?) |
| Sample room | Phòng mẫu | trade word; no source checked |
| Points of measure; Letter (of a point) | Vị trí đo; Ký hiệu | plain words |
| Measurement chart | Bảng thông số | trade word; no source checked |
| Chest, waist, hip, hem width | Ngang ngực, ngang eo, ngang mông, ngang gấu | trade words |
| Shoulder width; Neck width; Neck drop | Rộng vai; Ngang cổ; Hạ cổ | trade words |
| Armhole, straight | Vòng nách, đo thẳng | trade word and plain words |
| Body length; Sleeve length; Skirt length | Dài áo; Dài tay; Dài váy | trade words |
| Yoke height | Cao đô | "đô" for a yoke is a shop word (?) |
| Upper sleeve width; Sleeve width at the hem | Rộng bắp tay; Rộng cửa tay | trade words (?) |
| Cuff height and length; Waistband height | Bản măng sét, dài măng sét; Bản lưng | "bản" for the height of a band, trade word |
| Collar stand; Collar leaf; Collar point | Chân cổ; Lá cổ; Đầu lá cổ | trade words (?) |
| Elastic relaxed, elastic stretched | Thun để tự nhiên, thun kéo giãn | plain words |
| Cutting line; Marker (the cutting layout) | Đường cắt; Sơ đồ cắt | trade words |
| On the fold; Mirrored pair | Xếp đôi vải; Cặp đối xứng | trade words (?) |
| Construction (notes) | Quy cách may | trade words; no source checked (?) |
| Closed with buttons, not sewn | Cài cúc, không may | plain words |
| Planned ease (of a seam) | Độ cầm định trước | "độ cầm" for ease in a seam (?) |
| Stitch line (its length) | Đường diễu | the word of the trims (ticket 17) |
| Ruffle included (in a length) | Tính cả bèo | plain words |
| Ruffle seam; position of a pocket | Đường may bèo; vị trí túi | plain words; "bèo" from ticket 18 |

### Terms added for v2 ticket 18: pockets, ruffles, pleats and slits (2026-12-22)

No Vietnamese source was checked: the user should review them.

| English | Tiếng Việt | Source |
|---|---|---|
| side slit; slit length | xẻ tà hai bên; dài xẻ tà | the trade word; no source checked |
| ruffle; ruffle neck; ruffle sleeve | bèo nhún; cổ bèo; tay bèo | the trade words; no source checked |
| ruffle height; ruffle fullness | cao bèo; độ nhún | plain words |
| patch pocket; in-seam pocket; chest pocket | túi đắp; túi sườn; túi ngực | the trade words; no source checked |
| pocket mouth; pocket bag | miệng túi; lót túi | the trade words; no source checked |
| knife pleat; box pleat; pleat depth; fold line | xếp ly một chiều; ly hộp; sâu ly; đường ly | the trade words; no source checked |

### Terms added for v2 ticket 26: sewing onto a line (2026-12-25)

No Vietnamese source was checked: the user should review them.

| English | Tiếng Việt | Source |
|---|---|---|
| sew an edge onto an inner line (of another piece) | may một cạnh lên đường nội vi (của chi tiết khác) | "đường nội vi" is the app's term for an internal line |
| topstitched pocket; stitched pocket top | diễu túi; diễu miệng túi | "diễu" is ticket 17's term |
| pocket line (where a pocket goes) | đường định vị túi | plain words |

### Terms added for v2 ticket 28: cut and join pieces (2026-12-24)

No Vietnamese source was checked: the user should review them.

| English | Tiếng Việt | Source |
|---|---|---|
| cut (a piece), cut line | cắt (chi tiết), đường cắt | the word of the glossary; "đường cắt" is also the cutting line of the seam allowance |
| join (two pieces) | ghép | plain words |
| rotate | xoay | plain words |
| mirror left to right, top to bottom | lật đối xứng trái phải, trên dưới | plain words |
| on the fold, to unfold | xếp đôi vải, mở xếp đôi | the words of the app |

### Terms added for v2 ticket 29: move a dart, slash and spread, princess seam (2026-12-25)

No Vietnamese source was checked: the user should review them.

| English | Tiếng Việt | Source |
|---|---|---|
| move a dart | chuyển pen | the ticket's "xoay pen" means the same; "chuyển" says what the person sees |
| slash and spread | cắt xoè | plain words (the ticket says "cắt và bung rập") |
| princess seam | đường may princess | the English name, as tailors use it; the ticket also says "đường decoup" |
| apex, bust point | đầu pen, đỉnh ngực | plain words of pattern making |
| cut line (of a slash), closed end, open end | đường cắt, đầu kín, đầu mở | plain words |
| smooth the edges | làm trơn cạnh | plain words |

### Terms added for v2 ticket 31: the pattern DXF (2026-12-25)

No Vietnamese source was checked: the user should review them. DXF, AAMA and ASTM D6673 are format names and stay.

| English | Tiếng Việt | Source |
|---|---|---|
| Export pattern (DXF); Make DXF | Xuất rập (DXF); Tạo DXF | as the pattern PDF |
| standard (AAMA or ASTM) | tiêu chuẩn | common word |
| pattern software | phần mềm rập | plain words |

### Terms added for v2 ticket 30: trace a new piece (2026-12-25)

No Vietnamese source was checked: the user should review them.

| English | Tiếng Việt | Source |
|---|---|---|
| trace a new piece | can rập chi tiết mới | "can" as tailors say "can rập" |
| facing (neck facing) | nẹp | plain words of sewing |
| yoke | decoup cầu vai, đô áo | not used in the app yet |
| pocket bag | lót túi | not used in the app yet |
| corner radius, round the corner | bán kính góc, bo tròn góc | plain words |
| sew to its source | may vào chi tiết gốc | plain words |

### Terms added for v2 ticket 33: sizes for your own pattern (2026-12-25)

No Vietnamese source was checked: the user should review them.

| English | Tiếng Việt | Source |
|---|---|---|
| grade, grading | nhảy mẫu | the word of the glossary; the ticket also says "nhảy cỡ" |
| step (of a size) | bước nhảy | the trade's word |
| size list, size table | bảng cỡ | plain words |
| base size | cỡ gốc | plain words |
| show all sizes (nest) | xem chồng các cỡ | plain words for the nest |
| grade by hand | nhảy mẫu bằng tay | plain words |

### Terms added for ticket 36 of v2: leather and thick fabrics (2026-12-25)

Common trade words; no Vietnamese source was checked: the user should review them.

| English | Tiếng Việt | Source |
|---|---|---|
| leather, faux leather | da thuộc, da giả | common words |
| quilted (cloth) | vải trần bông | the tailors' "trần bông" |
| quilt pattern, cell size | đường trần, cỡ ô | plain words |
| diamonds, squares, channels | ô trám, ô vuông, sọc ngang | plain words |
| the library's heading: Leather and quilted cloth | Da, vải trần bông | plain words |

### Terms added for v2 ticket 27: interfacing and lining (2026-12-25)

"Interfacing" and "lining" are technical names (the -ing forms are allowed). "keo dựng" and "lót" are the words of the ticket; no other Vietnamese source was checked: the user should review them.

| English | Tiếng Việt | Source |
|---|---|---|
| interfacing | keo dựng | the ticket's word |
| light, medium, firm (interfacing) | mỏng, vừa, cứng | plain words |
| edge interfacing, strip | keo dựng dọc cạnh, dải keo dựng | plain words |
| lining (the layer), lining fabric | lớp lót, vải lót | the ticket's word |
| above the hem | cao hơn gấu | plain words |

### Terms added for v2 ticket 37: stretch garments (2026-12-25)

No Vietnamese source was checked: the user should review them.

| English | Tiếng Việt | Source |
|---|---|---|
| elastic (the band) | chun | the sewing word (North); "thun" is the stretch cloth |
| stretch limit (where a knit gets stiffer) | giới hạn co giãn | plain words |
| swim knit (nylon–elastane) | thun đồ bơi | shop words; no source checked |
| leggings | quần legging | the English word as shops use it |
| briefs | quần lót | common word |

## Waistcoat (v2 ticket 35)

No Vietnamese source was checked: the user should review these words.

| English | Vietnamese | Note |
| --- | --- | --- |
| waistcoat | áo gi-lê | common word |
| welt pocket; welt | túi cơi; cơi túi | the trade words |
| princess seam | đường ráp dọc (princess) | the English name helps the search |
| plain front; side front; center front | thân trước trơn; thân trước sườn; thân trước giữa | plain words |
| front point (of the waistcoat) | vạt nhọn | plain words |
| lining fabric | vải lót | as in ticket 27 |

## Collarless jacket (v2 ticket 35)

No Vietnamese source was checked: the user should review these words.

| English | Vietnamese | Note |
| --- | --- | --- |
| collarless jacket | áo khoác không cổ | plain words; "áo vest" means the jacket with a lapel |
| two-piece sleeve | tay hai mang | the trade words |
| top sleeve; under sleeve | mang tay lớn; mang tay nhỏ | the trade words |
| back seam of the sleeve; front seam | đường sống tay; đường bụng tay | the trade words |
| lapel | ve | the trade word |

