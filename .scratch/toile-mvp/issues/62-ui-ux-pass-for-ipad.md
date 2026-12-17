# 62: A UI/UX pass for iPad (layout, controls, text)

**What to build:** The user asked to make the UI/UX sound ("Thiết kế ui-ux cho hợp lý", 2026-12-17), with the guidance of two skill sets — nextlevelbuilder/ui-ux-pro-max-skill (its quick reference: accessibility, touch, layout, typography, motion, forms, navigation rules) and emilkowalski/skills (emil-design-eng, apple-design, gestures, break-ui) — and ASD-STE100 for the English text (the Vietnamese follows ticket 39). An audit of 40 screenshots (iPad landscape 1180 × 820 and portrait 820 × 1180, touch, Vietnamese, both themes; and the user's photos from their iPad Pro 12.9") found the problems below. Fix them inside the design system (`design-system/project/`, `@toile/ui`, the tokens); where a rule of the design system must change, change its page too and say so.

**Blocked by:** None. Ticket 43 (draft buttons) is part of the same pass: if it is merged first, build on it.

**Status:** ready-for-agent (first in the queue after the running tickets)

## Findings and what to do (P1 first)

### P1: what stops or confuses a touch user

- [ ] **Settings are in the header.** The theme (Sáng / Tối) and the language (English / Tiếng Việt) take a third of the header; in portrait the language goes to a second header row (50 px lost). Move them into one Settings button (gear icon, a popover with Theme, Language, Density, and the storage state), at the right of the header. The header is one row in every size.
- [ ] **The storage warning covers the work.** The toast "Trình duyệt có thể xoá dự án trên thiết bị này…" sits over the bottom middle of both canvases, over the draw hint and the fit-map legend, until closed. Show it once as a calm banner inside the Open project dialog and the Settings popover (with Export project), not over the canvases. Toasts in general move to the top centre of the window, under the header, so the canvas bottom stays free for hints and legends.
- [ ] **The 3D pane's buttons have no words.** Play, reset, gauge (fit map), pin (placement points), house (camera): a new user cannot tell what they do on touch (no hover tooltip). At touch density show a label under or beside each (as the tool rail does), or make Simulate a primary text button ("Chạy mô phỏng" / "Simulate", the one primary action of the pane) and put the view toggles in a labelled group. Long press shows the tooltip (design system: Tooltip).
- [ ] **Placement point labels overlap.** In the 3D view the labels ("Tay trái", "Thân, phía trước", "Hông, phía trước"…) cover each other and the mannequin and are cut at the pane's edge (user's photo). Show the labels without overlap: a label for the point near the pointer, the selected piece's point, or all points with collision avoidance and leader lines; keep every label inside the pane; dots only when the pane is narrow.
- [ ] **Fabric section: two look-alike selects.** "Vải: Jersey cotton ⌄" and "Vải mẫu: Thêm vải ⌄" look the same (user's photo). Keep one select for the piece's fabric; make "Add fabric" a button with a plus icon that opens the grouped picker (My fabrics, Library fabrics by family, with search: ticket 45 adds many presets).
- [ ] **Truncated labels.** "Đường chừa ..." (Đường chừa may) in the piece inspector, "Đường nội / vi" broken over two lines in the tool rail. The inspector's label column fits the longest Vietnamese label (or the label goes above the field when the inspector is narrow); the tool rail at touch density is wide enough for two short lines without breaking a word (Vietnamese words are syllables: break between syllables, never inside one). Check with break-ui's worst cases (long names, 3-digit counts).

- [ ] **The draft buttons cover the drawing area** (from the ticket 43 /simplify review). Ticket 43's overlay (Remove last point, Cancel, Close piece) floats at the top right of the 2D pane and covers its top 58 px in a narrow pane, so a large piece drawn there gets a tap on a button instead of a point; the check "Show mesh: the page stays responsive" had to start its piece 80 px lower. Choose one place for the controls: the 2D pane header (next to Snap, Show mesh and Zoom to fit), or a band at the top that drawing, pan and Zoom to fit keep clear of. Then put the "Show mesh: the page stays responsive" check back where it started.

### P2: layout and hierarchy

- [ ] **Three columns are tight on an iPad.** In landscape the 2D pane is about 420 px wide and the pattern shows at 8.9 %. The inspector can collapse (a button and a shortcut), and below about 1200 px wide it opens as a sheet over the pane instead of a fixed column; the 2D/3D split remembers its position. Zoom to fit fills the pane (less margin).
- [ ] **The destructive button is the loudest thing in the inspector.** "Xoá chi tiết" is a full red block in the middle of the piece section. Make it a quiet danger button at the end of the section (or in the piece's context menu only), with the undo toast after it (design system: prefer undo over a dialog).
- [ ] **The pieces list has unexplained squares.** Each row ends with an empty square (visibility?). Use the design system's eye icon with an accessible name ("Ẩn trong 3D" / "Hide in 3D"), or remove it.
- [ ] **Disabled header buttons are heavy.** Undo and redo, disabled, are blocks of hatching next to the menus. In the header and pane toolbars a disabled icon button is the muted icon without hatching (keep hatching for disabled controls with text); update the design system's States rule for this case.
- [ ] **Pane titles.** "Rập 2D" and "Khung nhìn 3D" in small caps-like text use space and say little; in landscape keep them short ("2D", "3D") or remove them where the tabs already name the pane (portrait).

### P3: text, numbers and motion

- [ ] **Numbers in the status bar ignore the language.** "795.9 ms" with a point in Vietnamese; "Vải Đang mô phỏng" has a capital inside the sentence. Format every number with the language's `num()` (decimal comma, thin space for thousands: "1 509 đỉnh"), and write the state as a short phrase ("Vải đang mô phỏng · 796 ms mỗi khung").
- [ ] **STE check of the English.** Go through `en.ts` with the STE rules of `design-system/project/01-writing.md` (one instruction per sentence, imperative, active voice, no -ing forms, ≤ 20 words per procedural sentence, approved words) and fix what does not follow them; the Vietnamese follows ticket 39's rules. Add a unit test for the rules a test can check in English (sentence length, no contractions, no "please", no -ing in labels except technical names), like the Vietnamese one.
- [ ] **Press feedback and popovers.** Buttons respond on pointer down (a 0.97 scale or the pressed fill, within 100 ms); menus and popovers open from their trigger (`transform-origin` at the trigger) with ease-out under 200 ms, close faster than they open, and do not animate under reduced motion (Emil's design engineering rules; the design system's Motion section).
- [ ] **Touch targets and spacing.** Every control at touch density is at least 44 × 44 px with 8 px between targets (header, pane toolbars, inspector rows, pieces list, menus).

## Checks

- [ ] Before/after screenshots of the same 10 views (start, File menu, sample, a piece selected, simulating, fit map, View menu, drawing, a piece drawn, placement) in landscape and portrait, both themes, both languages, touch density; and on the user's size (1366 × 1024, iPad Pro 12.9").
- [ ] axe finds no problem on these views; no clipped text (the ticket 39 check runs on the new layout); the browser test and the unit tests pass; README and the design-system pages updated where a rule changed.

## Notes

- The audit's screenshots: made with a Playwright script (Chromium, SwiftShader WebGPU, `hasTouch`, locale vi-VN) from the build of main at add23ee.
- Do not change the solver; this ticket is UI only.
