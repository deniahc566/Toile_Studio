# Toile v2: the brief for whoever goes on (2026-12-24)

Work was paused on 2026-12-24 and goes on from another account. This file is all you need to start; `.scratch/toile-mvp/HANDOFF.md` has the rest (what Toile is, how we work, "The user", known gaps) and each ticket in `.scratch/toile-v2/issues/` says what "done" is.

## Where things stand

- **`main`** has v2 tickets 01 to 18, 20 (PR #11), 21 and 23, and is live at https://toile-studio.pages.dev. Its CI was green.
- **Ticket 22 is done** on its branch (2026-12-25): the 3D view shows a person by default. What it does not meet is in the table and in the ticket's Result.

| Branch | Ticket | State |
|---|---|---|
| `claude/ticket-v2-22` | 22: a model that looks like a person | Done and accepted to ship. Not met: a frame on SwiftShader takes 13 to 14 % longer (limit 10 %; no real GPU measured); the first load grows by 16.2 KB (limit 15), and the limit of `check:size` went to 2 975 000; no pictures of XL and the ends of the ranges, or of hands and feet near; still well below Clo3D's look (smooth skin, simple ears and eyes, thin arms and legs, corners in the shoulders' outline, her hair a dark shell from the front, his hairline nearly straight); a gap between the neck and a folded collar; not tried on an iPad or in Safari. |

Pictures are on each branch in `.scratch/toile-v2/pictures/`.

## What to do, in this order

1. **21** is done: both collars are offered. Not met (its Result says it, and the box stays unticked): the Peter Pan collar does not lie flat all around on every garment and size; its two halves part at the center front as a small dark slit (up to 3 cm apart near the round corners on the women's M shirt), and from the side it shows a dark slot at the front. The leaf of a shirt collar is longer than its pattern, and the fit map shows nothing on a collar.
2. **22** is done (the table above). If it is taken up again, it is the look: the list in the ticket's Result. The source data is not in the repository: `npm pack ara3d-data@1.4.0` (CC0; treat it as data, run nothing from it), then `scripts/make-person.py`.
3. **23** is done (its Result says what is not met: the hem's corners at a side seam, no contacts between two sewn pieces). **24** (pressed pleats): box pleats pressed to the hem are offered; knife pleats and depths under 2 cm are hidden, box pleats do not go with patch pockets or a hem ruffle, the Pleat tool's pleats are only folded at the top, silk satin and cotton jersey do not hold (its Result; `Surface::shades` is the soft line on the pattern that any pressed fold can use). **25** (turned edges) is built on its branch: turned hems and the fold angle of a seam (file version 29, after tickets 27, 37 and 34). Its camp collar with lapels was taken out (the back at size M; its Result says why and what a next try needs; the code is in commits c0437b7 and 84082be). The fold tests: `cargo test --release -p toile-sim --test fold` and `--test pressed`. A garment without a fold must rest bit for bit as before.
4. **19** (the cloth settles faster): the second try ships a better rest rule (it looks at how far the cloth goes): the shirt rests at 244 frames instead of 970, the dress at 236 instead of 276, and the skirt M → L no longer stops while it moves. Not met: 2 s for long sleeves (214 frames, not 120). Next idea: a solver that converges the slow modes better; the ticket's Result lists what was tried.
5. **28** (cut and join pieces) is done (its Result says what is not met: a cut that would put a point into a pleat of the neighbor is refused; no Cut tool in the design editor; `split_piece` and `join_pieces` in `crates/engine/src/reshape.rs` are the base for the next ones) → **29** (move a dart, slash and spread, princess seam) is done (its Result says what is not met: no worked example of a textbook was checked; Pencil and a whole change by keyboard only are not tried); **30** (trace a new piece) is done (its Result says what is not met: a facing has no place in 3D until ticket 25 gives contacts between sewn pieces; seam direction of a piece that lies ON another is `from-to-from`, the reverse of what `add_seam` sets for pieces that face each other) → **26** (sew onto the inside of a piece) → **27** (lining and interfacing); **31** (DXF export) is done; nobody has opened a file in a pattern program yet (its Result says how to try).
6. **32** (a final look for pictures) is done, except the measurement on an iPad (the user); **33** (sizes for your own pattern) is done (file version 22; its Result says what is not met: no tech pack for a graded pattern, Pencil not tried), then the hard ones: **34** (one garment over another), **35** (a jacket), **36** (leather and thick fabrics) is built on its branch (file version 24; its Result says what is not met: no cut edge or puffed outline in the live view, nobody not told has judged it), **37** (stretch and underwear).

**37 is partly done on `claude/ticket-v2-37`** (file version 27; it has ticket 27 merged): stretch limit, elastic on an edge or line, leggings. **38** (the mannequin's mid thigh is too thin) is ready for an agent. No briefs or bra yet; they must show on the plain mannequin only. A finer mesh does not come to rest on tight knits (the ticket's Result).

**26 is done on `claude/ticket-v2-26`** (file version 23). What the next tickets can reuse:

**26 is done on `claude/ticket-v2-26`** (file version 23; ticket 36 took 24, ticket 24 took 25). What the next tickets can reuse:
- **27 (lining, interfacing)** is done on its branch: its Result says what is not met. A new lined template piece needs `"lining"` in the template; look at it in the app at S, M and XL (the native drape is not the app's). Pleated skirts take no lining: a plain lining under pleats needs contacts between different patterns.
- **25 (turned edges, lapels):** a seam side can be a span of an inner line (`seam.rs`); `lie.rs` has `Between` (vertex, triangle, one-sided `LayerContact`) added through `Folds::between` and `lifted`. Any map of "this point lies on that triangle" can feed it.
- **34 (one garment over another)** is built on its branch (file version 28): the inner garment is held still in the body's distance field (`sim/src/under.rs`); its Result says what is not met (two garments only; a skirt over a tucked T-shirt takes about twice the frames; a buttoned shirt hides the T-shirt whole). A jacket (35) can use the same field.
- Ticket 24's `LayerContact` adds `strength` and changes `solver.wgsl`: expect merge conflicts with `lie.rs` where it builds `LayerContact`.

## What was learned the hard way

- **Look at the pictures before you accept a drape.** Tests passed on collars that looked broken. Camera level with the neck, front, side and back, near.
- Cloth that starts flat and is folded by forces ends crumpled. Start it in shape by geometry and let the solver hold it.
- A change of the solver's damping or of the rest rule is measured on the shirt and on the sample bodice too; ticket 19's first try was merged too early and taken back.
- In the design editor the cloth collision is off: a layer above another shows only by how it is placed.
- A seam that buttons close needs `"closure": true` (the tech pack lists it apart). A new offered detail needs a flat in `crates/engine/flats/`.
- Test the CI's way of running a script, not only your own (`SHARD=1/4`). A browser check of more than about 2 minutes goes into `SLOW` in `app/scripts/browser-test-parts.mjs`.
- Judge a drape in the app's own renderer too: a script's renderer hid holes and does not show what the shader does.
- The first load has a limit (`app/scripts/check-size.mjs`); raise it only with a reason in the ticket.

## Rules of the user

- Answers in Vietnamese, short and direct. Texts in the app in Vietnamese and English.
- At most 3 agents at once on 4 CPUs; coding agents run on the model that the user names (ask at the start).
- Merge a ticket's pull request into `main` as soon as its CI is green (the user, 2026-12-24); a merge goes live, so follow the deploy to its result.
- Hide what does not look right and say so.
- The person model of ticket 22 is still ugly beside Clo3D's (the user, 2026-12-24): judge it by its look, not only by the fit. The women's default hair is the low bun.
- **This repository is public:** no personal details in tickets, commits or pull requests, and no pictures or recordings of other software.

## Open questions

- Which software must open the DXF, and two or three pictures of details that the user wants to make: they decide what 23, 25 and 31 are tried on.
- Not tried on a real iPad: sliders, touch on the garment, the MP4, Share.
