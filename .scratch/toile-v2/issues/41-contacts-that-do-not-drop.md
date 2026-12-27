# 41: Contacts that do not drop

**Why:** With the body of ticket 40, a facing on layer 1 never came to rest: short bursts at the neckline, up to 0.38 m/s. Main had the same weakness: its facing rested only as its test placed it. And the free end of a T-shirt's neck facing came to rest outside the front, over one shoulder.

**What to build:** Cloth that lies on cloth comes to rest from any start near the one a garment gets, with its seams closed, and a facing stays inside.

**Blocked by:** 40 (both ship in one change)

**Status:** in review

## Result

**Cause of the bursts.** A slot keeps its 8 nearest contacts. Where layers lie on each other it has many more, mostly edge against edge. Its list was full, so another slot of the same contact kept it and this one did not: 264 of 403 contacts a frame were one-sided (290 of 428 in the bursting frames), almost all of them dropped from a full list. A one-sided force adds energy.

**Tried, one at a time, on the facing from five starts** (as built, 12 sweeps a step, the facing 5 mm higher and lower, mirrored):

| Change | At rest | A seam open, mm |
|---|---|---|
| 8 contacts (before) | 3 of 5 | 0.8 to 1.1; 5.7 with 12 sweeps |
| only contacts that all their slots keep, 8 | 3 of 5 | 0.5 to 0.7 (three quarters of the contacts lost) |
| only contacts that all their slots keep, 16 | 3 of 5 | 0.7 to 1.0 |
| edge contacts only at a piece's rim, 16 | 5 of 5 | 0.8 to 1.2 |
| contacts of the last frame preferred, 8 | 2 of 5 | up to 5.6 |
| 16 contacts | 5 of 5 | 0.7 to 1.9 |
| **16 contacts, edge contacts at a quarter** | **5 of 5** | **0.8 to 1.0; 1.8 with 12 sweeps** |

**Chosen.** 16 contacts a slot (`collide.rs` `MAX_CONTACTS`), and an edge–edge contact pushes with a quarter of the fabric's stiffness (`EDGE_SHARE`): where layers lie flat, their edge crossings hold the gap that the vertex contacts hold already, and counted whole they pushed a seam open.

**The facing's free end.** Not the cloth contacts (that drape runs without them). The contact that holds a facing inside the front acts only within 15 mm beside its point. While the garment wrapped round the shoulder the free end slid 22 to 34 mm, was let go and came to rest outside. A contact of a free edge now acts within 25 mm (`fold.rs` `SLIDE_BETWEEN`). Given to every contact between two pieces, it kept the men's blazer S from rest; given to free edges only, that blazer rests sooner than before (frame 959, before 2477 of 3000).

**Cost.** CPU: the facing drape (1591 vertices) takes 54.3 ms a frame, before 55.5 (same machine, quiet). GPU: a slot's list is 784 bytes, before 400. GPU step time was not measured (no GPU here; the software one gives no useful time). The GPU gives the CPU's cloth (0 m) in the browser checks.

**The blazer (PR 35) on the new body and contacts.** At rest with every seam closed and nothing inside the body: women S, M, XL, men S, M, XL, an own body with waist 70 and hip 122, and the finer cloth of the final picture; the GPU gives the CPU's cloth. M on the person looks as it did before: `pictures/41/jacket-person-M.jpg`, beside `pictures/35/jacket-lapel-M.jpg`.

**Checks.** Every `toile-sim` file passes, no limit raised; avatar, engine, mesher, render and web tests 839 passed; clippy and fmt clean; first load 3 232 367 of 3 309 000 bytes. App: 645 tests; a few that build every template pass their 5 s limit on a loaded machine and pass with more time. Browser checks of the person, avatar measurements, leggings, blazer, shirt, outfit, facing and pocket pass; one shirt check failed once with a browser storage error and passed alone.

**Not met.**

- The facing on layer 1 rests, but it does not look good: the satin band is crumpled at the center front and stands up to 15 mm off the front. It was crumpled on main too. Picture: `pictures/41/facing-on-layer-1.jpg`.
- The cloth still moves in short bursts before it rests (13 to 177 frames of the 20 s after the first 10), and a contact can still be one-sided: a list of 16 fills too.
- These drapes are on a knife edge: a small change of the body or the contacts moves them. A choice of contacts that is the same for all four slots, in a second pass, would take that away; it did not by itself bring the facing to rest.
