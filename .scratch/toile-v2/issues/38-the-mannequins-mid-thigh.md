# 38: The mannequin's mid thigh is too thin

**Why:** Halfway down the thigh, the mannequin is 62 % of its own thigh measurement. A garment that follows the leg (leggings, ticket 37) is drafted to this body, so its pattern is narrow there too, and it would be too tight on a person of the same measurements.

**What to build:** A thigh that thins from the thigh measurement to the knee as a leg does. The measurements that the user gives keep their values on the mannequin.

**Blocked by:** none; ticket 37 has the leggings that show it

**Status:** ready-for-agent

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

- [ ] A test of the mannequin: from the crotch to the knee, each girth is not larger than the one above it, and the mid thigh is within a sourced range of the thigh measurement.
- [ ] The leggings' rules and their girth test (`the_leggings_are_evenly_narrower_than_the_body`) follow the new body.
- [ ] Garments that reach the thigh (skirts, dresses) still pass their rest tests; say which drapes changed.
