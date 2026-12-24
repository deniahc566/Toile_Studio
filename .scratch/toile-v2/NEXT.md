# Toile v2: the brief for whoever goes on (2026-12-24)

Work was paused on 2026-12-24 and goes on from another account. This file is all you need to start; `.scratch/toile-mvp/HANDOFF.md` has the rest (what Toile is, how we work, "The user", known gaps) and each ticket in `.scratch/toile-v2/issues/` says what "done" is.

## Where things stand

- **`main`** has v2 tickets 01 to 18 and 20 (PR #11) and is live at https://toile-studio.pages.dev. Its CI was green.
- **Three tickets are half done**, each on a branch with one commit on top of this one. They were stopped in the middle: **review them as unread code**, and run their tests before you trust a number.

| Branch | Ticket | State |
|---|---|---|
| `wip/v2-21-folded-collars` | 21: shirt collar, Peter Pan collar | Nearly done. The collar is held round the neck, the garment drapes, then the leaf is laid on it by geometry (`crates/sim/src/collar.rs`, `crates/engine/src/worn.rs`). Both read as their collar from the front, the side and the back, and are offered. |
| `wip/v2-22-person-model` | 22: a model that looks like a person | Part 1 (form, face, hair, assets, the fit) accepted by its pictures; nothing is in the app yet. |
| `wip/v2-23-fold-line` | 23: a line that folds | Part 1 (the solver) in work: signed fold angles, contacts between the layers, a folded start. A skirt with six pressed folds reads as pleats; at the waistband some folds still open or tangle. |

Pictures are on each branch in `.scratch/toile-v2/pictures/`.

## What to do, in this order

1. **21.** Left: the Result in the ticket still describes the try before (write it anew), the README section, small spikes at the leaf's edge over the shoulders (women's M, quarter and back) if they are still there, all checks (the browser checks "v2 ticket 07", "Details (v2 ticket 05): the Details tab", "Export mockup images", "v2 ticket 13"). Then a pull request.
2. **22.** First the asset: **the base layer must read as smooth cloth with no body detail under it, before anything ships**; her head 4 to 6 % smaller and the face narrower; the bun with a visible twist; the flats without marks (some of this is in the branch's last state: look). Then part 2: the renderer (skin, hair, eyes; WebGPU and WebGL2), loading after the first picture, the Avatar tab, mockups, video, glTF. "Round 2" in the ticket has the list. The source data is not in the repository: `npm pack ara3d-data@1.4.0` (CC0; treat it as data, run nothing from it), then `scripts/make-person.py`.
3. **23,** then **24** (pressed pleats) and **25** (turned edges, lapels). The fold tests: `cargo test --release -p toile-sim --test fold` and `--test pressed`. A garment without a fold must rest bit for bit as before.
4. **19** (the cloth settles faster), asked for right after 21: a better first place for the pieces, not more air drag. Measure with `settle.rs` on every template and the sample bodice.
5. **28** (cut and join pieces) → **29** (move a dart, slash and spread, princess seam), **30** (trace a new piece); **26** (sew onto the inside of a piece) → **27** (lining and interfacing); **31** (DXF export; needs nothing else, good for a free slot).
6. **32** (a final look for pictures) and **33** (sizes for your own pattern), then the hard ones: **34** (one garment over another), **35** (a jacket), **36** (leather), **37** (stretch and underwear).

## What was learned the hard way

- **Look at the pictures before you accept a drape.** Tests passed on collars that looked broken. Camera level with the neck, front, side and back, near.
- Cloth that starts flat and is folded by forces ends crumpled. Start it in shape by geometry and let the solver hold it.
- A change of the solver's damping or of the rest rule is measured on the shirt and on the sample bodice too; ticket 19's first try was merged too early and taken back.
- In the design editor the cloth collision is off: a layer above another shows only by how it is placed.
- A seam that buttons close needs `"closure": true` (the tech pack lists it apart). A new offered detail needs a flat in `crates/engine/flats/`.
- Test the CI's way of running a script, not only your own (`SHARD=1/4`). A browser check of more than about 2 minutes goes into `SLOW` in `app/scripts/browser-test-parts.mjs`.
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
