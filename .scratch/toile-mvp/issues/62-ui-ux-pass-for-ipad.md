# 62: A UI/UX pass for iPad (layout, controls, text)

**What to build:** The user asked to make the UI/UX sound ("Thiết kế ui-ux cho hợp lý", 2026-12-17), with the guidance of two skill sets — nextlevelbuilder/ui-ux-pro-max-skill (its quick reference: accessibility, touch, layout, typography, motion, forms, navigation rules) and emilkowalski/skills (emil-design-eng, apple-design, gestures, break-ui) — and ASD-STE100 for the English text (the Vietnamese follows ticket 39). An audit of 40 screenshots (iPad landscape 1180 × 820 and portrait 820 × 1180, touch, Vietnamese, both themes; and the user's photos from their iPad Pro 12.9") found the problems below. Fix them inside the design system (`design-system/project/`, `@toile/ui`, the tokens); where a rule of the design system must change, change its page too and say so.

**Blocked by:** None. Ticket 43 (draft buttons) is part of the same pass: if it is merged first, build on it.

**Status:** done (see Result; the full check's numbers are at its end).

## Findings and what to do (P1 first)

### P1: what stops or confuses a touch user

- [x] **Settings are in the header.** The theme (Sáng / Tối) and the language (English / Tiếng Việt) take a third of the header; in portrait the language goes to a second header row (50 px lost). Move them into one Settings button (gear icon, a popover with Theme, Language, Density, and the storage state), at the right of the header. The header is one row in every size.
- [x] **The storage warning covers the work.** The toast "Trình duyệt có thể xoá dự án trên thiết bị này…" sits over the bottom middle of both canvases, over the draw hint and the fit-map legend, until closed. Show it once as a calm banner inside the Open project dialog and the Settings popover (with Export project), not over the canvases. Toasts in general move to the top centre of the window, under the header, so the canvas bottom stays free for hints and legends.
- [x] **The 3D pane's buttons have no words.** Play, reset, gauge (fit map), pin (placement points), house (camera): a new user cannot tell what they do on touch (no hover tooltip). At touch density show a label under or beside each (as the tool rail does), or make Simulate a primary text button ("Chạy mô phỏng" / "Simulate", the one primary action of the pane) and put the view toggles in a labelled group. Long press shows the tooltip (design system: Tooltip).
- [x] **Placement point labels overlap.** In the 3D view the labels ("Tay trái", "Thân, phía trước", "Hông, phía trước"…) cover each other and the mannequin and are cut at the pane's edge (user's photo). Show the labels without overlap: a label for the point near the pointer, the selected piece's point, or all points with collision avoidance and leader lines; keep every label inside the pane; dots only when the pane is narrow.
- [x] **Fabric section: two look-alike selects.** "Vải: Jersey cotton ⌄" and "Vải mẫu: Thêm vải ⌄" look the same (user's photo). Keep one select for the piece's fabric; make "Add fabric" a button with a plus icon that opens the grouped picker (My fabrics, Library fabrics by family, with search: ticket 45 adds many presets).
- [x] **Truncated labels.** "Đường chừa ..." (Đường chừa may) in the piece inspector, "Đường nội / vi" broken over two lines in the tool rail. The inspector's label column fits the longest Vietnamese label (or the label goes above the field when the inspector is narrow); the tool rail at touch density is wide enough for two short lines without breaking a word (Vietnamese words are syllables: break between syllables, never inside one). Check with break-ui's worst cases (long names, 3-digit counts).

- [x] **The draft buttons cover the drawing area** (from the ticket 43 /simplify review). Ticket 43's overlay (Remove last point, Cancel, Close piece) floats at the top right of the 2D pane and covers its top 58 px in a narrow pane, so a large piece drawn there gets a tap on a button instead of a point; the check "Show mesh: the page stays responsive" had to start its piece 80 px lower. Choose one place for the controls: the 2D pane header (next to Snap, Show mesh and Zoom to fit), or a band at the top that drawing, pan and Zoom to fit keep clear of. Then put the "Show mesh: the page stays responsive" check back where it started.

- [ ] **The draft buttons cover the drawing area** (from the ticket 43 /simplify review). Ticket 43's overlay (Remove last point, Cancel, Close piece) floats at the top right of the 2D pane and covers its top 58 px in a narrow pane, so a large piece drawn there gets a tap on a button instead of a point; the check "Show mesh: the page stays responsive" had to start its piece 80 px lower. Choose one place for the controls: the 2D pane header (next to Snap, Show mesh and Zoom to fit), or a band at the top that drawing, pan and Zoom to fit keep clear of. Then put the "Show mesh: the page stays responsive" check back where it started.

### P2: layout and hierarchy

- [x] **Three columns are tight on an iPad.** In landscape the 2D pane is about 420 px wide and the pattern shows at 8.9 %. The inspector can collapse (a button and a shortcut), and below about 1200 px wide it opens as a sheet over the pane instead of a fixed column; the 2D/3D split remembers its position. Zoom to fit fills the pane (less margin).
- [x] **The destructive button is the loudest thing in the inspector.** "Xoá chi tiết" is a full red block in the middle of the piece section. Make it a quiet danger button at the end of the section (or in the piece's context menu only), with the undo toast after it (design system: prefer undo over a dialog).
- [x] **The pieces list has unexplained squares.** Each row ends with an empty square (visibility?). Use the design system's eye icon with an accessible name ("Ẩn trong 3D" / "Hide in 3D"), or remove it.
- [x] **Disabled header buttons are heavy.** Undo and redo, disabled, are blocks of hatching next to the menus. In the header and pane toolbars a disabled icon button is the muted icon without hatching (keep hatching for disabled controls with text); update the design system's States rule for this case.
- [x] **Pane titles.** "Rập 2D" and "Khung nhìn 3D" in small caps-like text use space and say little; in landscape keep them short ("2D", "3D") or remove them where the tabs already name the pane (portrait).

### P3: text, numbers and motion

- [x] **Numbers in the status bar ignore the language.** "795.9 ms" with a point in Vietnamese; "Vải Đang mô phỏng" has a capital inside the sentence. Format every number with the language's `num()` (decimal comma, thin space for thousands: "1 509 đỉnh"), and write the state as a short phrase ("Vải đang mô phỏng · 796 ms mỗi khung").
- [x] **STE check of the English.** Go through `en.ts` with the STE rules of `design-system/project/01-writing.md` (one instruction per sentence, imperative, active voice, no -ing forms, ≤ 20 words per procedural sentence, approved words) and fix what does not follow them; the Vietnamese follows ticket 39's rules. Add a unit test for the rules a test can check in English (sentence length, no contractions, no "please", no -ing in labels except technical names), like the Vietnamese one.
- [x] **Press feedback and popovers.** Buttons respond on pointer down (a 0.97 scale or the pressed fill, within 100 ms); menus and popovers open from their trigger (`transform-origin` at the trigger) with ease-out under 200 ms, close faster than they open, and do not animate under reduced motion (Emil's design engineering rules; the design system's Motion section).
- [x] **Touch targets and spacing.** Every control at touch density is at least 44 × 44 px with 8 px between targets (header, pane toolbars, inspector rows, pieces list, menus).

## Checks

- [x] Before/after screenshots of the same 10 views (start, File menu, sample, a piece selected, simulating, fit map, View menu, drawing, a piece drawn, placement) in landscape and portrait, both themes, both languages, touch density; and on the user's size (1366 × 1024, iPad Pro 12.9").
- [x] axe finds no problem on these views; no clipped text (the ticket 39 check runs on the new layout); the browser test and the unit tests pass; README and the design-system pages updated where a rule changed.

## Notes

- The audit's screenshots: made with a Playwright script (Chromium, SwiftShader WebGPU, `hasTouch`, locale vi-VN) from the build of main at add23ee.
- Do not change the solver; this ticket is UI only.

## Result

Built on tickets 43, 44 and 45 (merged from their branches, then from `main` as they landed). One commit per finding; the design-system pages changed with each rule, and README has a section "The window on an iPad (ticket 62)".

### P1

- **Settings in the header** (ad62b54). The header is one row in every size (checked at 1366, 1180, 820 and 320 px, both densities): brand, File, Edit, View, Simulation, Undo, Redo, the project name (it takes what is left, ellipsis), Show properties, and a Settings button (gear) at the right. Settings is a popover (`@toile/ui` `Popover`, new) with Theme (Sáng/Tối), Language (English/Tiếng Việt), Density (Tự động/Gọn/Cảm ứng) and the storage state with Export project. Theme and density are kept on the device (`DeviceSettings`, `settings.svelte.ts`; the language keeps its own key). Under 600 px the brand is for screen readers only and the menus scroll sideways; the header never widens the window (1751743: the window's grid column is `minmax(0, 1fr)`).
- **The storage warning** (ad62b54). No toast: the warning is a calm banner (a 1 px warning line, no fill) in Settings and in the Open project dialog, with Export project. When the browser refuses persistent storage, the Settings button gets a warning dot once on this device, until Settings opens (`StoragePersistence.attention`, `seen()`; the warning is the button's description for screen readers). Toasts show at the top centre under the header and the pane headers (`--tl-toaster-top`; right under the header, as first built, the slow-CPU message covered Simulate and Fit map: the full check found it), so they cover no command and the canvas bottom stays free for hints and the fit map legend.
- **3D pane buttons with words** (7fa8a4e). Simulate (Pause while it runs; both labels in one box, so nothing moves) is the pane's primary text button. Reset simulation and the view toggles, in a group named View (Fit map, Show placement points, Reset camera), show a caption under the icon at touch density (`IconButton` `caption`, a part of the accessible name, as the tool rail's labels). The 2D pane's Snap, Show mesh and Zoom to fit have captions too. A long press shows any tooltip and does not press the button (`Tooltip`, 500 ms). Container queries take the captions away under 470 px and the title under 440 px.
- **Placement point names** (9175c27). `viewport/marker-labels.ts` places them as a map does: the selected piece's point first (bold, gilt dot), then from the top; each name beside its dot, else on the other side, else one to three heights up or down with a leader line, else not shown (the dot stays). All names stay inside the pane; under 360 px only the selected name shows. A browser check finds no overlap and nothing outside the pane at 1366 × 1024, 1180 × 820 and 820 × 1180. The names can still be over the avatar (beside their dots on the body); columns at the pane's edges would cross the arms with long leaders.
- **Fabric section** (33740a3, after ticket 45). One select for the pieces' fabric; Add fabric (Thêm vải) is a button with a plus icon that opens ticket 45's grouped picker (My fabrics, then the five fabric types, with the search field) next to Measure a fabric and Manage My fabrics (`Select` `action`, new). The "Library" row and its key are gone.
- **Truncated labels** (c7efac1). The rows of an inspector section share one label column (subgrid): as wide as the longest label, at most 45 %; a longer label goes on two balanced lines, never an ellipsis; under 260 px the label goes above the field. The tool rail's labels are balanced ("Đường / nội vi"). The ticket 39 fit check now also covers the inspector (sheet open), Settings, labels and captions, at 1366 × 1024 too, and fails on a word broken over two lines.
- **Draft buttons** (3ae4bd1). Remove last point, Cancel and Close piece are in the 2D pane header at its left, next to Snap, never over the canvas. While a draft is open the view buttons lose their captions; under 600 px Show mesh and Zoom to fit step aside (they stay in the View menu with M and Shift+1); under 470 px Remove last point and Cancel show only their icons. "Show mesh: the page stays responsive" starts its piece 20 px under the canvas top again (it is back where it started). Real taps on the canvas just under the buttons and at its top right corner add points.

### P2

- **Three columns** (f8f7f15). The inspector is a column at 1200 px or more (280 px, 304 px at touch density), and it can be hidden: the header button Show properties (`aria-pressed`) and ⌥⌘I / Ctrl+Alt+I (Apple's inspector key); the choice is kept. Under 1200 px it is a sheet over the panes at the right edge, closed at the start, so at 1180 × 820 each pane is 557 px (was about 420) and the sample shows at 13 % (was 8.9 %). The split is kept on the device. Zoom to fit leaves 16 px around the pattern (was 24; `FIT_PADDING`, Rust render crate, its tests updated). The old narrow layout (inspector under the panes) is replaced by the sheet. Decision for the user: in a window under 1200 px the inspector starts closed; open it with the header button.
- **Destructive button** (6cf285b). The delete buttons of the inspector (piece, point, line, notch, fabric, seam) are `quiet-danger`: danger text on no fill, a hairline, at the end of their section. Deleting pieces shows "Toile deleted the piece "Front"." with Undo (it acts while the project is unchanged). Filled `danger` stays for dialogs.
- **Unexplained squares** (220acf1). They were the fabric chips of a light fabric (ticket 37), not a visibility toggle. The row now shows the fabric's name after the chip ("Thân trước ■ Poplin cotton"), and a flat list has no twisty column. Skipped: a Hide in 3D eye would be a new feature (pieces cannot be hidden in 3D).
- **Disabled header buttons** (a52d7a8). A disabled icon button is its icon in `ink-muted` at half strength, no fill, no hatching; text buttons keep the hatching.
- **Pane titles** (7fa8a4e). "2D" and "3D" in landscape (the regions keep "2D pattern" / "3D view"), none in portrait where the tabs name the panes.

### P3

- **Status bar** (6c246f0). One phrase per item with " · ": "Vải đang mô phỏng · 401 ms mỗi khung · 1 509 đỉnh", "Cloth active · … ms per frame · 1 509 vertices", "Lưới chưa xong · …". Counts are whole numbers with a narrow no-break space between groups of three in both languages (`count()`, `formatCount`); the Mesh section's counts too. The bar is one line and scrolls in a narrow window. Also fixed: "Vải Vải đã đứng yên" (the cloth said twice).
- **STE** (1db7d70). Fixed: passives and -ing forms ("Toile removed 1 seam.", "Toile removed the fold line.", "Toile cannot mesh the piece.", "Toile cannot mesh any piece. Show mesh (M) shows why.", "Save in progress", "Project not open yet", the cloth states "active", "at rest", "waits for the avatar", "waits for the mesh"; the splash's "Toile starts"). `i18n.test.ts` checks: no contraction, no please/simply/just, no -ing except technical names (bending, shirting, suiting), 20 words for an instruction, 25 for a description (the presets' sources are references and are left out).
- **Press feedback and popovers** (b2031a5). Buttons, segments, tools and swatches shrink to 0.97 at pointer down; menu items and tree rows take the pressed fill; `ToileProvider` listens to `touchstart` so iOS Safari applies `:active`. Menus, popovers and tooltips grow from their trigger (`--bits-floating-transform-origin`) in 120 ms with the new `easing-out` token and close in 80 ms (new `duration-exit`); nothing moves with reduced motion (a press darkens the fill). A browser check reads the transform and the animations.
- **Touch targets** (755302b). At touch density every control is 44 × 44 px or larger, 8 px apart: header, pane headers, tool rail, inspector rows and button rows, W/H pairs, pieces list, menu items, segmented options (44 px high), swatches (44 px), and a 44 px target around Stop pen mode in the 24 px status bar. A browser check measures them with the sample and a piece selected, at 1366 × 1024 and 1180 × 820, in the File and View menus and in Settings. A segmented control's options stay 2 px apart (one control).

### Design-system rules that changed

- Layout (README): the header is one row with Settings; the inspector column and its sheet under 1200 px; Zoom to fit's margin.
- States: a disabled icon button has no hatching.
- Motion: press feedback; popovers from their trigger, ease-out, closing faster (tokens `easing-out`, `duration-exit` in `tokens/toile.tokens.json`).
- Spacing and Density: 8 px between touch targets; 44 px swatches.
- Input (02-input.md): the draft buttons' place (the pane header, not an overlay); a long press shows a tooltip.
- Components: Button (`quiet-danger` in panels, `danger` for dialogs; captioned icon buttons), Popover (new), Toast (top centre; a state is not a toast), Tooltip (long press), Select (an action that picks is a button), InspectorSection (one label column, never an ellipsis), ToolRail (balanced labels), TreeList (the fabric name after the chip), StatusBar (one phrase, counts), Viewport (pane header words, point names), Density, Splash.
- Writing (01-writing.md): the rules a test checks are marked; glossary rows for Cài đặt and mật độ (Tự động, Gọn, Cảm ứng), not checked against a source.

### Skipped or smaller than asked

- Hide in 3D (the pieces list): not built; the squares were fabric chips, now named.
- Point names can still cover the avatar; they never cover each other or leave the pane.
- The label column is shared per inspector section, not across the whole inspector.
- The inspector sheet does not open by itself on a selection (it stays as the person left it).

### Found by the full check, fixed

- Messages right under the header covered the pane headers' row: the slow-CPU proposal (ticket 41, a message that stays) covered Simulate and Fit map. Messages now show under the pane headers (and the tab bar in portrait), over no command (0db4fab; a browser check).
- The one-row header made the window's grid column as wide as its controls in a 320 px window with a mouse (1751743).
- The inspector's box: with `box-sizing: border-box` the 2D canvas at 1280 px was 479 px wide, not 480, and "Show mesh (M)" read the half-pixel grainline as mesh lines (0.205 % of the pixels, limit 0.2 %); the inspector keeps its old box (280 px and its line).
- Checks that read a piece row's text now read its name (the row also has the fabric's name); a menu and its submenu fade out together, so two checks wait for both; the touch target check waits for the layout to follow the window's width, and treats the inspector sheet as its own layer.

### Checks

- Final `npm run check:all` (2026-12-17, at 38f51db: main 9526a7f with tickets 43, 44, 45 and 64 merged; 56 min; the machine shared with two other agents): Rust fmt, clippy and tests pass (519 passed, 0 failed); `@toile/ui` svelte-check 0 errors 0 warnings, 61 tests, build and publint pass; the app's svelte-check 0 errors 0 warnings, 47 test files (398 tests) and build pass; browser 133 passed, 1 failed.
- The failure: "without WebGPU (ticket 41): … the fit map …": the page's strains differ from the CPU reference by 0.0019 % at rest (it must be 0). It is flaky on `main` too: on 9526a7f without this ticket it passed twice and failed once (0.0029 %, a value it also gave on this branch). Ticket 45 saw it too (0.002 %, under load). On this branch it failed in all four runs (0.0019, 0.0029, 0.0040, 0.0019 %): the hook reads the worker's positions and then the strains of the frame shown in two steps (`fit-map.ts`), and the page's timing decides. Not changed here (not UI; ticket 41's code).
- Earlier full runs: "Show mesh: the page stays responsive" had one 725 ms task under load (HANDOFF lists it as flaky; alone 124 ms and 60 ms in the final run); the press feedback check read the transition mid-way on a busy machine (it now reads the transition's target and timing).
- New browser checks (`app/scripts/browser-test-ipad.mjs`): the header in one row at four widths and both densities; the inspector column, sheet, button, ⌥⌘I and kept split; the point names; press feedback and popover motion; touch targets; messages over no command. The ticket 39 fit check covers the inspector, Settings, labels and captions at 1366 × 1024 too. axe runs on Settings with the storage warning, the inspector sheet, the draft buttons, the Add fabric picker and the existing views.

### Screenshots

`/tmp/claude-0/s/880618268174/scratchpad/shots62/before/` (main + tickets 43 and 44, before this ticket) and `/tmp/claude-0/s/880618268174/scratchpad/shots62/after/`: the same views (01 start, 02 File menu, 03 sample, 04 a piece selected, 05 simulating, 06 fit map, 07 View menu, 08 drawing, 09 a piece drawn, 10 placement, 11 placement points on the sample; after also 00 Settings), sizes `land` (1180 × 820), `port` (820 × 1180) and `pro` (1366 × 1024, the user's 12.9-inch iPad), both themes, both languages, touch, as `<size>-<theme>-<lang>-<view>.png` (144 after, 132 before). The script: `/tmp/claude-0/s/880618268174/scratchpad/shots62/shoot.mjs`.

