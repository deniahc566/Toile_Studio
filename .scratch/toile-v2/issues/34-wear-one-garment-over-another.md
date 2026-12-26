# 34: Wear one garment over another

**Why:** The user wants Toile to come near Clo3D here too (2026-12-24: "still to be done"), for a fashion student and for pictures that sell.

**What to build:** An outfit: a jacket over a shirt, a dress over leggings. Several designs on the model at once, each in its layer.

**Blocked by:** 26, 27

**Status:** built on `claude/ticket-v2-34`; two boxes open (see the Result)

- [x] Choose which designs of the collection are worn together and which lies outside; the outer one drapes over the inner one at rest and is never pierced by it in a way that a person sees.
- [ ] The inner garment can be held still while the outer one drapes, so that the time stays near that of one garment; measured on SwiftShader and on the CPU path.
- [x] Mockups, video, line sheet and glTF can show the outfit.
- [x] CPU and GPU give the same cloth (0 m). Garments that do not use this drape bit for bit as before.
- [ ] UI text in both languages (new terms in `design-system/project/01-writing.md`); touch, Pencil, mouse and keyboard; each change is one undo step; axe passes.
- [x] README section and the Result: what was chosen, what was measured, how it looks (pictures from the front, the side and near), what is assumed, what is not met.

## Result (2026-12-26)

**Chosen.** Two garments, one underneath and one on top (`project.outfit`, file version 28, after ticket 37's 27). The inner one drapes alone and is held still. The space between the body and its cloth, plus 1.3 mm, becomes part of the body's distance field, so the solver and the shader do not change: a frame costs as one garment, and CPU and GPU stay equal. Where the outer garment will cover it, the inner one is first pressed to the body (without this a loose T-shirt held a fitted dress off and its seams stayed 5 mm open). Pictures and exports draw covered vertices under the outer cloth and leave out the triangles nobody can see. The outfit shows when the design on top is on screen.

**After a review (2026-12-26).** The inner drape counts only while its design is as it was (pieces, fabrics, seams, cloth collision). Export waits for the outfit and its menu items are off while the inner garment drapes. An inner garment that does not drape is named in a note; the outer one waits. A change, another design, Pause, or a touch or key on a view or in a field ends the automatic return. glTF leaves out the hidden triangles. The editor still goes to the inner design to drape it: draping it without showing it needs the engine to mesh a design that is not on screen, which was not made.

**Measured** (a shared 4-CPU machine under load).
- Native drape (`crates/sim/tests/outfit.rs`): dress over T-shirt, skirt over tucked T-shirt, T-shirt over skirt at S, M, XL, and shirt over T-shirt at M: all rest, seam gaps under 1 mm, no outer point under the inner one, no drawn inner point outside the outer one (shirt: 2 points of the pressed cloth, 0.7 mm, before the drawing trick). Building the field 71 to 91 ms, hiding 7 to 33 ms.
- App, CPU path, size M, frames to rest (alone / in the outfit): dress 232 / 218; skirt over the T-shirt 233 / 533. A frame takes the same time (about 50 to 70 ms in both). Skirt: about 13 s alone, 33 s over the draped T-shirt, 38 to 43 s from a fresh open (both drapes).
- App, SwiftShader WebGPU, dress M: 223 frames at 1.07 s alone, 235 frames at 1.11 s over the T-shirt (about 10 % longer).
- GPU against CPU over the T-shirt (skirt, 40 frames): 0 m.
- A project without an outfit drapes bit for bit as without this ticket: the T-shirt (2198 vertices) and the A-line skirt (1962) after 150 frames in the app on the CPU path, compared with `main` plus ticket 37: no word differs.
- With ticket 37: T-shirt over leggings on the plain mannequin, M: 175 frames alone, 169 in the outfit (`tshirt-over-leggings.jpg`). The leggings' seams show as a thin line, the same as for leggings alone in Final pictures (a kept drape has no seam covers).
- First load: 3 288 247 bytes (about 20 000 more than with ticket 37); the limit is now 3 303 000.

**Pictures** (final pictures, women's M, WebGL2 and the CPU path; front, side, back) in `.scratch/toile-v2/pictures/34/`: `dress-over-tshirt.jpg`, `skirt-over-tucked-tshirt.jpg`, `tshirt-over-skirt.jpg`, `shirt-over-tshirt.jpg`, `near.jpg`.

**Assumed.** 1.3 mm cloth distance, 3 mm drawing depth, the widths of the pressed and hidden areas. That a garment on top may press the one underneath to the body.

**Not met, and limits.**
- A skirt over a tucked T-shirt takes about twice the frames of the skirt alone (box 2 stays open). The first view of an outfit also waits for the inner drape.
- Box 5 stays open: Apple Pencil and a real touch device were not tried. Keyboard, mouse, touch targets and axe are checked.
- Two garments only; no third layer. No jacket exists as a template; a dress over leggings was not looked at.
- The inner garment does not react to the outer one.
- A buttoned shirt covers the T-shirt whole: the picture shows almost only the shirt. There is no open shirt.
- The live 3D view draws the whole pressed inner garment (no hiding); no show-through was seen at size M (dress: front, side, back; the others: front).
- In the app only women's M was looked at (XL underneath in the browser check, not looked at). No iPad, no Safari, no real GPU, no CI run of the new checks.
- Checks: engine 542 tests (1 ignored), web 64, `toile-sim` lib 59 and `--test outfit`, app 623; `ONLY="v2 ticket 34"` (about 3 and 4 min here); clippy, fmt, `check:size`. `check:all` and the other `toile-sim` test files were not run.
