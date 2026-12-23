# 19: The cloth settles faster after a change

**What to build:** Ticket 04 left its first box open: after a change the cloth takes too long to rest. Split from it on 2026-12-22.

| Change on the T-shirt (WebGPU path) | Frames to rest now | At 60 frames a second |
|---|---|---|
| short → long sleeves (starts from the placement) | 222 | 3.7 s |
| body length 60 → 64 cm (from the drape) | 88 | 1.5 s |
| size M → L (from the drape) | 191 | 3.2 s |

The user watches the garment move for that time after each tap. The goal is a cloth that looks settled soon and stops, with the same final drape.

**Blocked by:** 04

**Status:** open: the first try was taken back (see Review)

- [ ] Short → long sleeves on the T-shirt: at rest in 120 frames or fewer (2 s at 60 frames a second), seams under 1 mm, no vertex inside the body; the size and the body length sooner than now. The numbers for the skirt and the dress too.
- [ ] The final drape is the same as today within the difference between two runs of today (say how it was measured), and the fabric lab (`lab`), the sewn bodice (`sew`), the sized bodies and the skirts pass with no limit changed.
- [x] The drag of the cloth (MVP tickets 17 and 34) feels as now: its tests pass; a damped settle does not slow a drag down.
- [x] The CPU and the GPU solver stay the same operation by operation (difference 0 m in the browser check).
- [x] The time of a frame does not grow by more than 5 %.
- [ ] The rest watch does not stop a cloth that still moves in a way that a person sees.

## Review (2026-12-22): merged, then taken back

The air drag of 4/s was merged and taken back the same day. CI showed what the nine cases of the Result do not have: the sample bodice in the advanced editor rested after 685 frames (368 before). Measured again with three starts (README, "How long the cloth takes to settle"): the shirt and the sample bodice in four fabrics are not sooner (280 → 290 frames on average, one start 570), and after "at rest" the shirt's farthest vertex still moves 20 mm (6 mm before), which is box 6.

What stays: the measuring tool `crates/sim/tests/settle.rs`, now with the shirt and the sample bodice, and the list of what was tried. All boxes are open again except the ones that hold because nothing changed. The next idea to try first: a better first place for the pieces, because most of the time after a new template or detail is the fall and swing from the placement; then a rest rule on displacement over a window.

## Result (of the change that was taken back)

**The change.** The app's cloth has an air drag of 4/s instead of 2/s (`SimParams::LIVE`), and 2/s while a drag holds it. No shader change, no file format change. README: "The cloth settles faster (v2, ticket 19)".

**Before and after** (native CPU reference, `crates/sim/tests/settle.rs`; frames, mean of three starts 0–0.1 mm apart; "looks" = no vertex more than 2 mm from its final place). Seam and body are after.

| Case | Rest before → after | Looks before → after | Widest seam | Nearest to body |
|---|---|---|---|---|
| Short → long sleeves | 216 → 162 | 189 → 142 | 0.49 mm | 1.81 mm |
| Body length 60 → 64 cm | 94 → 132 | 62 → 91 | 0.48 mm | 1.91 mm |
| Size M → L | 184 → 166 | 170 → 132 | 0.49 mm | 1.88 mm |
| T-shirt from the placement | 178 → 132 | 150 → 108 | 0.50 mm | 1.91 mm |
| Skirt, zip | 282 → 282 | 267 → 251 | 0.50 mm | 1.97 mm |
| Skirt, elastic | 214 → 170 | 191 → 135 | 0.55 mm | 1.81 mm |
| Skirt, zip, M → L | 262 → 224 | 244 → 195 | 0.57 mm | 1.89 mm |
| Dress | 276 → 222 | 242 → 176 | 0.73 mm | 2.02 mm |
| Dress, M → L | 192 → 136 | 170 → 101 | 0.79 mm | 2.09 mm |
| Mean | 211 → 181 | 187 → 148 | | |

**Boxes not ticked:**
- Box 1: short → long sleeves rests at 162 frames, not 120. The size is a little sooner. The body length is not: 60 → 64 cm is slower (132 against 94); over five new lengths (56–72 cm) it is the same on average. Seams and body are as asked.
- Box 2: the tests pass with no limit changed, but the drape is not shown to be within the difference of two runs. Mean distance from the 2/s drape: 2.9–7.5 mm; between two 2/s runs: 0.1–5.9 mm; the mean is larger in six of nine cases. The farthest vertex: 19–69 mm against 3–75 mm.
- Box 6: the rest rule did not change. Run on for 3 s after the rest, the farthest vertex moves 5–11 mm (before 4–10 mm), but 42 mm on the skirt M → L (before 57 mm). So the rule stopped a visibly moving skirt before this ticket, and still does.

**What the tests run.** `lab`, `sew`, `drag`, `body` and the other physics tests keep `SimParams::INTERACTIVE` (2/s, unchanged behaviour), so they say nothing about 4/s. `follow`, `sized_bodies` and `skirts` now run with the app's `LIVE` settings and pass with no limit changed. With 4/s in `INTERACTIVE`, two tests of `body.rs` failed: the slide down a slope (its formula has 2/s) and the piece on the arm (4 mm of creep after rest, limit 2 mm). The lab was not run at 4/s.

**Why it stops here.** The seams close in about 40 frames. Then free parts swing, and gravity slowly slides a fold or a skirt (15–20 mm/s for up to 400 frames). More drag stops the swing sooner but slows the slide, so the worst cases get worse or the rest rule stops the slide on the way (another drape). The README lists what was tried: more drag (at once, late, for a time, by speed), less drag, kinetic damping, a longer step, long sleeves on the carried body drape. Next ideas, not tried: a better first place for the pieces, a rest rule on displacement over a window, a solver that converges the slow modes better within the frame's budget.

**Box 3 and 4.** A drag uses 2/s as before; the native drag tests and the three "drag the cloth" browser checks pass. GPU against CPU: 0 m (cloth on the body, sample bodice, drag).

**Box 5.** The shader is the same; the GPU writes one number when a drag starts or ends. The frame time was not measured on the loaded test machine.

