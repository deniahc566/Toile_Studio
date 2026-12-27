# 44: A head that looks like a person

**Why:** The person still looks ugly beside a professional garment tool's (2026-12-27). After ticket 42 both sexes read as mannequins with one face; the woman's jaw is wide over a narrow V chin and her eyes small; triangles show in the outline of jaw, ears, hair and hands; the hairline is drawn on; the hair is a helmet with a hard edge; pale slivers show at the hairline and beside the bun.

**What:** Step 1 only: find what limits the look, find where a better head could come from, and try one prototype. No shipped change in this step.

**Done when**

- [x] The limits are ranked, with numbers and pictures.
- [x] Head sources and their licenses are known.
- [x] The costs in bytes are known.
- [ ] A prototype that is clearly better: **only in part** (below).
- [ ] Frame time and memory on an iPad: not measured.

**Status:** research done; the prototype is a patch kept outside the repository; a full build is not started.

## What limits the look, ranked (as seen)

1. **Shape of the face.** It is what shows at half length and close up. The wide jaw over a V chin comes from the targets used (less cheek volume, less chin width and bones, an inverted-triangle head), plus a step at the ear lobes. Head round and oval, a shorter chin, a younger head, larger eyes and the face warp do move the outline; several cheek targets and `chin-width-incr` hardly do.
2. **The hair's outline and hairline.** At full length the head is about 110 px of 1024: only the hair's silhouette and the face's contrast are seen there.
3. **Mesh density.** Seen close up and at three quarter (ears, nose, cheek, jaw). The head has 8 090 triangles (woman; man 8 088) in the final picture, median edge 3.9 mm, longest 35 mm; the live view has about 2 900, median 7.5 mm, longest 40 mm. The data holds no finer head: the MakeHuman base mesh (13 380 body vertices) is the finest, and its proxies are coarser. One Catmull-Clark level on the head gives 32 000 head triangles, median 1.9 mm, and takes most facets out of the final picture. **The live view does not change**: decimation to `LIVE_SKIN` 9 800 takes the detail away again.
4. **Eyes, brows, lips.** Little contrast; brows look drawn on.
5. **The shader.** No normal map and no depth in the skin: flat and waxy close up, minor farther off.
6. **Skin texture: not a limit.** The atlas is 2048 px, about 2.7 texels per mm on the face; a face close-up shows about 2.6 px per mm, half length about 1, full length about 0.5.

Arms and stance stand out more than the head at full length; that is another ticket.

## Sources for a head

| Source | License, where it is stated | Verdict |
| --- | --- | --- |
| MakeHuman data (npm `ara3d-data` 1.4.0), used now | `package.json`: `"license": "CC0-1.0"`. `assets/LICENSE.txt`: "The character assets in this folder (base mesh, morph targets, skeleton, skins, eyes, eyebrows, eyelashes, hair, clothes and proxy meshes) are derived from MakeHuman ... and were explicitly released under CC0 1.0 Universal (public domain dedication)". Its mocap has other terms and is not used. | Keep. Subdivide and reshape. Its card hairs (bun, short) are a candidate for the hair. |
| Blender Studio "Human Base Meshes" bundle 1.4.1 (download.blender.org, no account) | Text inside the `.blend`: "All provided assets are public domain under the CC0 license." The same file has a note that the Rain rig is CC BY 4.0: take no rig or script from it. | Not recommended: no skin texture, no hair, a different head shape; needs new topology joined to the neck and a new skin. |
| Free CC0 model library search ("woman head") | | No human head. |
| Marketplaces | Not CC0, or an account is needed | Rejected. |

No scan of a real person and no generated likeness was used or fetched.

## The prototype

`make-person.py` only: one Catmull-Clark level on the head's quads (border midpoints kept, so no cracks), new face targets, brow lines and face widths for each sex, a little more lip color and blush for her, a lighter jaw shade for him. Same CC0 data, no new asset.

Pictures, final picture at 64 samples, before above and after below: `pictures/44/women-face.jpg`, `women-half.jpg`, `women-full.jpg`, `men-face.jpg`, `men-half.jpg`.

**Honest verdict.**

- **Woman: better, not good.** Larger eyes, a slight smile, a shorter chin, smoother ears, nose and cheek; seen at half length too. But from the front the jaw bulges at the cheek and pinches in toward the chin: **not the round jaw line asked for**. The hairline is no better, and at the temples a flat brown zone with a hard border shows, **a little worse than before**.
- **Man: a little better.** Stronger brows, more form in the cheeks. The jaw is still wide with an angular outline, the nose tip is bulbous in profile. Still a mannequin.
- **Full length: hardly any difference.**

**Hair: tried and dropped** (six rounds). Fine hair ribbons at the hairline looked like a shaved, blotchy scalp; loose strands like cuts; drawing the cards' back faces opaque made black blocks; a softer scalp ramp made a flat brown band. Pale slivers at the far hair edge at three quarter and side remain (thin cap cards seen past the forehead). Painting and card tweaks on the generated cap do not get there: the hair needs to be built another way.

## Costs

| Bytes, woman / man | before | prototype |
| --- | --- | --- |
| `.person` file | 562 634 / 468 440 | 928 196 / 824 636 |
| the same, gzip -9 | 368 785 / 326 908 | 596 164 / 547 966 |
| all files of one body (person, skin, detail, default hair, hair texture) | 1 026 759 / 984 373 | 1 392 371 / 1 338 501 |

First load with the prototype's assets: 3 231 697 bytes after gzip (limit 3 309 000); the person's files are loaded only when the person is chosen. The final picture's skin goes from about 23 000 to 47 000 triangles; the live view stays at 9 800, so its frame time should not change (**assumed, not measured**). Memory and frame time on an iPad are not measured.

## Recommendation for a full build

1. **Subdivide the head in Rust after loading**, not in the file: the files stay as they are. The head must stay inside the existing tests (no skin outside the field, no folded triangle).
2. **Raise the live budget** for the head only (about 13 000 to 14 000 skin triangles in all; a guess, to be measured on an iPad). Without this the live view shows none of item 1.
3. **Shape the face by hand on the dense mesh** (a smooth warp of the jaw line from below the ear to the chin), not only by targets; the targets alone did not give a round jaw. Then the man: less jaw width, a smaller nose tip.
4. **Hair as its own ticket**: try MakeHuman's card hairs (CC0, same license file), or new strand-card clumps with their own alpha texture. Judge the hairline first, on a bald-to-hair close-up.
5. Later: a normal map or a simple skin depth term; darker, fuller brow cards.

**Checks of the prototype.** `cargo test --release -p toile-avatar` passes with its assets (59 tests, the person's fitted bodies included). `check:size` passes. Not run: clippy, app tests, browser checks, a real GPU, sizes other than the default.
