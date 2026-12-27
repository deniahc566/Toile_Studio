# 43: A natural stance and round shoulders

**Why:** Beside a professional garment tool's model the two worst things at full length are arms held 40° out like a doll and square corners at the shoulders under every garment.

**What to build:**
1. The arms stand 25° from the body, in the collision body, the placing of the sleeves and the person.
2. The collision body loses the flat shelf and the knob at the shoulder point: one slope from the neck that turns down into the arm. Body measurements (shoulder width and the others) stay.

**Blocked by:** 40, 42; the contacts work of ticket 41 (both change drape numbers)

**Status:** step 1 (investigation and design) done; step 2 not started

## Done when

- [ ] Arms at 25°, the person posed to the same angle, women and men.
- [ ] No shelf at the shoulder point, with and without a garment; measurements unchanged.
- [ ] Every offered template and detail rests on S, M, XL and plus bodies: seams under 1 mm, nothing inside the body.
- [ ] Hands do not enter a garment or the hips on wide-hip bodies.
- [ ] CPU and GPU match (0 m difference).
- [ ] Pictures at 64 samples looked at; README and Result.

## Result (step 1, investigation only; no product code changed)

Prototype on the CPU solver: T-shirt, shirt and collarless jacket, size M, the chart's bodies. Pictures (app renderer, 64 samples): `pictures/43/arms-three-ways.jpg`, `shoulders-before-after.jpg`.

**Shoulder.** The corner is mostly the arm and the shape the garment has to follow, partly the collision body. With no garment the body has a nearly level shelf about 4 cm wide at the shoulder point (the trapezius' end, the armpit's top fold and the arm's round end all reach the same height) and then a knob. Largest turn of the draped outline over 5 cm, women, body 162.5 cm:

| | 40°, today | 40°, no shelf | 25° lowered, today's shoulder | 25°, no shelf |
|---|---|---|---|---|
| T-shirt | 23° | 17° | 28° | 27° |
| Jacket | 23° | 21° | | 25° |
| Shirt | 22° | | | 26° |

Lowering the arms makes the turn larger (as on a real shoulder). Removing the shelf makes the slope from the neck steeper (T-shirt 17° to 21°), which is what reads as less square. The gain in pictures is real but modest; a soft point stays where the sleeve is sewn on. How much of the rest is the sleeve cap was not isolated (patterns unchanged, not tried). The start of the drape does not matter (the same outline from 25° and lowered).

The shelf was removed by cutting the trapezius and the top fold under a roof line (slope 0.36 women, 0.32 men, turning down 2.5 cm inside the joint; the arm is not cut). Measurements on the 175 cm bodies: all the same, arm length within 0.4 mm.

**Arms: angle.**
- 20° is too close: under the armpit the arm and the side nearly meet. Lowered drapes never rest there, the shirt exploded once (36 m/s in the settling after the turn; the cause is not known), and draped from the start the shirt exploded and the T-shirt and jacket do not rest.
- 30° rests (T-shirt and shirt, lowered).
- 25° works on these cases.

**Arms: two ways at 25°** (chart bodies, size M):
- **B, drape at 25° from the start** (recommended). All six (two bodies, three garments): seams at most 0.50 mm, nothing inside. Men rest as fast as today (188 to 239 frames). Women are slow: the jacket rests at 703 frames (183 at 40°), the T-shirt and shirt are not at rest after 900 frames by the tests' rule (fastest vertex 10 and 2 mm/s).
- **A, drape at 40°, then turn the arms** (0.5° a step, 2 frames a step, cloth near the arm turned with it, then rest). Seams at most 0.50 mm, nothing inside; the jacket and the men's T-shirt rest (about 100 frames after the turn), the women's T-shirt and shirt are calm but not at rest after 900 frames (10 and 28 mm/s). Costs 60 extra frames and then the rest, about twice the CPU time of the drape, plus a new body field each step (0.3 to 0.4 s each natively), which the app cannot afford.
- The pictures of A and B are nearly the same.

Without the turning (only the field changing) 40° to 20° also did not rest; turning the cloth with the arm did not cure 20°.

**Design for step 2 (B).**
- `ARM_ANGLE` 25. The room that moves the shoulder joint out (`ARM_ROOM`) must stay computed with 40°, or the shoulder width changes.
- The roof line in `Shape::shoulder` and `folds` (also in the trunk field).
- No change to the solver, the GPU, the live view, saved drapes, fit maps or the plain mannequin's code: they read the shape. The person follows the shape's joints at run time (seen in the app; `make-person.py`'s own angle stays 40, the asset is warped from its frame).
- Garments without sleeves: nothing extra.
- To measure again: every drape test (limits were tuned at 40°), the collars, the arrangement points, the person's 148 bodies, the browser checks that click or read places on the body.
- If some drape cannot be made to rest at 25° from the start: try the armpit (more room under it, or a smoother fillet) before A.
- A, if ever needed: a separate arm field turned by a rigid transform (not a new field per step), its motion in the friction, CPU and GPU alike, a "lowering" state for the rest rule, the live view and saved drapes.

**Risks and not tried.** Only size M, three garments, no skirt, dress, trousers, waistcoat, outfit, lining or finer mesh; no S, XL or plus body (at 25° the hands come near the hips: likely trouble on wide hips); no GPU; cloth collision off; the arms are still straight and stiff (an elbow bend is not in this ticket).
