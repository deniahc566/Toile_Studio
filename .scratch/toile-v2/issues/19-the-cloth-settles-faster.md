# 19: The cloth settles faster after a change

**What to build:** Ticket 04 left its first box open: after a change the cloth takes too long to rest. Split from it on 2026-12-22.

| Change on the T-shirt (WebGPU path) | Frames to rest now | At 60 frames a second |
|---|---|---|
| short → long sleeves (starts from the placement) | 222 | 3.7 s |
| body length 60 → 64 cm (from the drape) | 88 | 1.5 s |
| size M → L (from the drape) | 191 | 3.2 s |

The user watches the garment move for that time after each tap. The goal is a cloth that looks settled soon and stops, with the same final drape.

**Blocked by:** 04

**Status:** open: the second try makes the rest rule better (see Result); 2 s is not reached

- [ ] Short → long sleeves on the T-shirt: at rest in 120 frames or fewer (2 s at 60 frames a second), seams under 1 mm, no vertex inside the body; the size and the body length sooner than now. The numbers for the skirt and the dress too.
- [ ] The final drape is the same as today within the difference between two runs of today (say how it was measured), and the fabric lab (`lab`), the sewn bodice (`sew`), the sized bodies and the skirts pass with no limit changed.
- [x] The drag of the cloth (MVP tickets 17 and 34) feels as now: its tests pass; a damped settle does not slow a drag down.
- [x] The CPU and the GPU solver stay the same operation by operation (difference 0 m in the browser check).
- [ ] The time of a frame does not grow by more than 5 %.
- [ ] The rest watch does not stop a cloth that still moves in a way that a person sees.

## Review (2026-12-22): merged, then taken back

The air drag of 4/s was merged and taken back the same day. CI showed what the nine cases of the Result do not have: the sample bodice in the advanced editor rested after 685 frames (368 before). Measured again with three starts (README, "How long the cloth takes to settle"): the shirt and the sample bodice in four fabrics are not sooner (280 → 290 frames on average, one start 570), and after "at rest" the shirt's farthest vertex still moves 20 mm (6 mm before), which is box 6.

What stays: the measuring tool `crates/sim/tests/settle.rs`, now with the shirt and the sample bodice, and the list of what was tried. All boxes are open again except the ones that hold because nothing changed. The next idea to try first: a better first place for the pieces, because most of the time after a new template or detail is the fall and swing from the placement; then a rest rule on displacement over a window.

## Result

**The change.** Only the rest rule (README, "How long the cloth takes to settle"): at rest when no vertex has gone 4 mm from a mark in 0.5 s, or when calm for 0.5 s and no vertex has gone 12 mm in 1 s. The solver, the air drag and the first place did not change.

**Numbers** (CPU reference, `settle.rs`, three starts per case, frames as mean / worst):

| Case | At rest, before → now (mean / worst) | Looks settled (mean / worst) | Farthest vertex in 3 s after the rest (worst) |
|---|---|---|---|
| T-shirt, short → long sleeves (from the placement) | 216 / 216 → 214 / 216 | 189 / 199 → 191 / 199 | 7.2 → 7.2 mm |
| T-shirt, body length 60 → 64 cm (from the drape) | 94 / 96 → 66 / 66 | 62 / 67 → 58 / 60 | 3.8 → 4.3 mm |
| T-shirt, size M → L (from the drape) | 184 / 192 → 184 / 192 | 170 / 180 → 170 / 180 | 6.3 → 6.3 mm |
| T-shirt M from the placement | 178 / 186 → 176 / 186 | 150 / 162 → 154 / 162 | 5.3 → 5.3 mm |
| Skirt, zip | 282 / 294 → 276 / 288 | 267 / 280 → 261 / 276 | 9.9 → 11.5 mm |
| Skirt, elastic waist | 214 / 234 → 212 / 234 | 191 / 197 → 189 / 197 | 5.8 → 5.9 mm |
| Skirt, zip, M → L (from the drape) | 262 / 348 → 214 / 228 | 244 / 329 → 202 / 214 | **57.4 → 3.8 mm** |
| Shift dress | 276 / 300 → 236 / 246 | 242 / 263 → 225 / 239 | 5.6 → 5.6 mm |
| Shift dress, M → L (from the drape) | 192 / 204 → 194 / 210 | 170 / 179 → 173 / 178 | 5.1 → 6.1 mm |
| Shirt M with its collar | 970 / **2400** → 244 / 270 | 844 / 2058 → 235 / 252 | 7.7 → 7.8 mm |
| Sample bodice | 346 / 420 → 326 / 402 | 313 / 398 → 307 / 388 | 4.3 → 4.9 mm |
| Sample on fold lines | 304 / 354 → 240 / 264 | 273 / 311 → 225 / 253 | 9.8 → 9.8 mm |
| Sample, silk satin | 310 / 348 → 266 / 318 | 274 / 297 → 255 / 296 | 32.4 → 37.0 mm |
| Sample, denim | 244 / 252 → 226 / 246 | 217 / 232 → 206 / 217 | 4.9 → 6.6 mm |
| Sample, jersey | 226 / 234 → 204 / 204 | 200 / 207 → 194 / 196 | 3.4 → 4.2 mm |
| Mean of the cases / worst run | 287 / 2400 → 219 / 402 | 254 / 2058 → 203 / 388 | |

**The same drape.** Positions of the new rule against the old one from the same start, compared with old against old from starts 0.05 and 0.1 mm apart (table in the README): below it in every case but the body length (0.15 against 0.09 mm on average). Pictures: `../pictures/19/` (front, side and back, old left, new right); no difference seen.

**Boxes not ticked:**
- Box 1: short → long sleeves rests at 214 frames, not 120. Body length is sooner (94 → 66), the size is not (184 → 184). Skirt 282 → 276 and 214 → 212, dress 276 → 236. Seams under 1 mm and no vertex inside the body.
- Box 2: `lab`, `sew`, `sized_bodies` and `skirts` pass with no limit changed, and the drape is within the difference of two runs in 14 of 15 cases; the body length is 0.06 mm above it.
- Box 6: the skirt M → L no longer stops while it moves (57 → 4 mm), but the silk satin bodice still creeps 37 mm after one start's rest.

**Box 3 and 4.** A drag moves the cloth as before; the native `drag` tests pass. The three "drag the cloth" browser checks fail on the machine used here, with and without this change (the cloth is not found in the screenshot, or the drag is not taken): CI has to show them. GPU = CPU (difference 0) in the v2 04, 05 and 16 browser checks.

**Box 5.** One more pass over the slots every 6 frames; not measured on a real GPU.

**Not done.** A better first place (tried: geometric closing of the seams; not better everywhere), carrying the drape over a detail change (the neckline would gain 56 to 100 frames, but opens the neck seam first and gives another drape: needs a decision), a solver that converges the slow modes better.
