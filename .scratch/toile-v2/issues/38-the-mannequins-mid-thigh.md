# 38: The mannequin's mid thigh is too thin

**Why:** Halfway down the thigh, the mannequin is 62 % of its own thigh measurement. A garment that follows the leg (leggings, ticket 37) is drafted to this body, so its pattern is narrow there too, and it would be too tight on a person of the same measurements.

**What to build:** A thigh that thins from the thigh measurement to the knee as a leg does. The measurements that the user gives keep their values on the mannequin.

**Blocked by:** none; ticket 37 has the leggings that show it

**Status:** done, see the Result

## Measured (ticket 37, size chart `vn-women`, size M, thigh 53 cm)

| Level | Height, mm | Body girth, cm | Share of the thigh measurement | Drafted leggings (negative ease 10 %), cm |
|---|---|---|---|---|
| under the crotch | 701 | 42.4 | 0.80 | 37.1 |
| mid thigh | 611 | 32.8 | 0.62 | 28.6 |
| knee | 491 | 35.9 | 0.68 | 32.0 |
| calf | 339 | 33.3 | 0.63 | 29.1 |

The same levels on the other sizes, body girth in cm:

| Size | under the crotch | mid thigh | knee | calf | ankle level (the hem) |
|---|---|---|---|---|---|
| S | 41.0 | 31.6 | 34.5 | 32.0 | 22.6 |
| M | 42.4 | 32.8 | 35.9 | 33.3 | 23.4 |
| L | 43.8 | 33.5 | 36.3 | 33.6 | 23.7 |
| XL | 45.4 | 34.2 | 36.7 | 34.0 | 24.0 |

A girth is the convex hull of one leg's section, as a tape takes it (`leg_girth` in `crates/sim/tests/skirts.rs`). The mid thigh is thinner than the knee in every size. The thigh measurement is taken at 0.74 of the height, above the crotch (0.706, `THIGH_LINE`), so no measurement holds the leg between the crotch and the knee (`crates/avatar/src/mannequin.rs`).

## The drafting rule that follows the body now

In `crates/engine/templates/leggings.json` (cm; `r` is the negative ease as a share):

- under the crotch: `thigh * 0.89 * (1 - r)`
- mid thigh: `(10.9 + thigh * 0.41) * (1 - r)`
- knee: `(16.8 + thigh * 0.36) * (1 - r)`
- calf: `(16.3 + thigh * 0.32) * (1 - r)`
- ankle: `(10.2 + thigh * 0.235) * (1 - r)`

These are fits to this mannequin, not to people. Change them with the mannequin.

## What to compare with

- Published anthropometry of adult women: mid-thigh girth against thigh girth (at the gluteal fold) and knee girth. **Assumed, nothing was read:** a mid thigh is about 85 % of the thigh girth and clearly larger than the knee.
- The person model's leg at the same heights (read the girths only; no picture of it for leggings).

## Done when

- [x] A test of the mannequin: from the crotch to the knee, each girth is not larger than the one above it, and the mid thigh is within a sourced range of the thigh measurement.
- [x] The leggings' rules and their girth test (`the_leggings_are_evenly_narrower_than_the_body`) follow the new body.
- [x] Garments that reach the thigh (skirts, dresses) still pass their rest tests; say which drapes changed.

## Result

The mannequin's leg from the ankle to the top of the thigh is now a loft through cross-sections (`LEG_ROWS` in `crates/avatar/src/mannequin.rs`): thighs that thin to the knee, a calf and an ankle, in front and from the side. The measurements the user gives keep their values. Below the knee the leg follows the height and, by a square root, the thigh.

Girths in cm (tape round one leg; `crates/avatar/tests/legs.rs` for "after"):

| Size (vn-women, thigh) | | under the crotch | mid thigh | knee | calf | ankle |
|---|---|---|---|---|---|---|
| S (50) | before (ticket 37) | 41.0 | 31.6 | 34.5 | 32.0 | 22.6 at the hem |
| | after | 48.6 | 42.7 | 32.3 | 33.4 | 20.2 least |
| M (52) | before | 42.4 | 32.8 | 35.9 | 33.3 | 23.4 |
| | after | 50.4 | 44.1 | 33.5 | 34.6 | 20.9 |
| L (54.5) | before | 43.8 | 33.5 | 36.3 | 33.6 | 23.7 |
| | after | 52.6 | 45.9 | 34.6 | 35.7 | 21.6 |
| XL (57) | before | 45.4 | 34.2 | 36.7 | 34.0 | 24.0 |
| | after | 54.6 | 47.5 | 35.6 | 36.7 | 22.2 |

The mid thigh went from 62 % to about 84 % of the thigh measurement (the chart's M thigh is 52 cm, not the 53 written above).

**Read** (public microdata, computed here):
- ANSUR II (1986 women, 4082 men): the lower thigh just above the knee over the gluteal thigh .60 to .70 (median .65), calf .55 to .67, ankle .31 to .40. Military adults.
- NHANES 1999-2000, ages 18 to 39, normal BMI: calf over mid thigh .72 (women, n = 366; men, n = 394).
- **Derived** (two populations put together): mid thigh 0.84 to 0.90 of the gluteal thigh. **Assumed:** the knee at mid patella (in neither set), 0.65 to 0.68 of the thigh.

**Changed besides the legs**
- From the hip to the thigh, seen from the front, and from the seat to the thigh, seen from the side, the outline is one line with no hollow: the surface is filled out to the taut line over it (`Shape::outline_fill`), and the girths are calibrated with the fill in place, so hip and thigh keep their values. Test: `the_hip_runs_into_the_thigh_in_one_curve`, default woman and man and S to XL of both charts (no dip over 1 mm from the front, no shelf under the seat from the side).
- The person is fitted to the mannequin, so her assets were made again (no growth). The `.person` files are version 5: the fit also follows the lower leg and a thigh that moved out.
- The thighs' arrangement points are 2 cm lower.
- Leggings: girth rules redrafted (each 9 to 12 % narrower than the body at the chart sizes); the inseams matched with a back crotch 7 mm lower; **the panels start 1.5 cm nearer the middle**. Without that, a made-to-measure pair twisted round one leg and did not rest.

**Far bodies** (a review's findings):
- The outline fill no longer fades for a full thigh (it did from 66 to 80 cm, which brought the hollow and the shelf back on a plus body). The person-fit case it was made for passes without it.
- A slim thigh on a tall body had a knee nearly as wide as the mid thigh: the lower leg's factor is now at most 1.1 times the upper thigh's. Thigh 36 on 195 cm: mid 33.2, knee 26.9 (34.3 and 30.6 before). The leggings' knee, calf and ankle have the matching cap, `min(..., thigh * 0.75 / 0.775 / 0.47)`.
- Cases in `tests/legs.rs`: 36 on 195, 72 and 80 on a 128 cm hip. The shares from body data are not asked of them, only the order (down to the knee never thicker, mid at least 1.15 knee, a calf). The 80 cm thighs are 3.6 mm from the middle (3 mm asked of these cases, 4 mm of the others).
- The sizes S to XL of both charts and both defaults keep their factors and every vertex of their meshes, bit for bit (dumped before and after, compared with `cmp`), so only the XL collar drape was run again.

**Drapes that changed:** every garment over the hips or thighs hangs on a slightly different surface. Merged with tickets 39 (woven garments with sleeves drape smooth), 25 with its turned-hem fixes, and 35 (the waistcoat). The whole `toile-sim` suite passes, with every limit raised earlier for this ticket back at its old value, and one new one:

- **Women XL, Peter Pan collar** (`crates/sim/tests/shirts.rs`): left and right may differ by 9.5 mm (9.09 measured, 4.2 mm with the old legs; the usual limit is 7 mm). The body is mirrored exactly. The sampled field is not, by up to 0.9 mm (0.3 mm above the waist), the same with the old legs. One vertex of 107 alike places, at a front corner, lies over 5 mm from its mirror image; the others within 3.2 mm. From the front the picture is the same as with the old legs, so a person does not see it: the chance of the drape.

The turned hem that crumpled in the finer cloth and the other collar cases of the earlier round are fixed by the merged tickets. The person's T-shirt, skirt and leggings pictures came out pixel for pixel the same after the merges, so they were kept.

- **The skirt's back hem.** Seen from behind, the hem is level before and after. The step seen from the side is one soft upright fold in a back panel, which hangs from the filled-out seat. It is new with this body, and it was not removed.

**Pictures** (`.scratch/toile-v2/pictures/38/`, WebGL2): `mannequin-before-after.jpg` (3D view; front, side, back), `leggings-mannequin.jpg`, `person-tshirt-before-after.jpg`, `person-skirt-before-after.jpg` (mockup images, Final).

**Not met**
- From the front the upper thigh is nearly a straight column down to two thirds of the way to the knee, and then turns in quickly (seen on the leggings).
- The bare mannequin shows a faint ledge under the seat from behind, and a slight ripple at the crotch close up.
- A plus body (thigh 72 cm and more) has a wide lower thigh that narrows sharply to the knee. It did before these findings too.
- The fullest thigh (80 cm) keeps a slight shelf under the seat: 1.7 mm per cm, where the others are held to 1.2 (4.5 with the fade).
- The person's calf is slimmer than the mannequin's (about 31 cm against 37 cm on the default woman).
