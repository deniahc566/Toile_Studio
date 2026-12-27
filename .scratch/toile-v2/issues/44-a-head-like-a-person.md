# 44: A head that looks like a person

**Why:** The person still looks ugly beside a professional garment tool's (2026-12-27). After ticket 42 both sexes read as mannequins with one face; the woman's jaw is wide over a narrow V chin and her eyes small; triangles show in the outline of jaw, ears, hair and hands; the hairline is drawn on; the hair is a helmet with a hard edge; pale slivers show at the hairline and beside the bun.

**What:** Step 1: find what limits the look and where a better head could come from, and try one prototype. Step 2: the real build of the face (the hair is ticket 45).

**Done when**

- [x] The limits are ranked, with numbers and pictures; head sources and their licenses are known.
- [x] The head is split finer at run time: files do not grow, no cracks at borders.
- [x] Her front outline from ear lobe to chin is one convex curve (measured; his is not).
- [ ] A face that is clearly better: **her face is better, not yet good** (below); his is better.
- [ ] The live view shows the finer head: **no**, it does not fit the live triangle limit.
- [ ] Frame time and memory on an iPad: not measured.

**Status:** face built; live budget is an open decision; hair in ticket 45.

## Result (step 2)

**Built.**

- `crates/avatar/src/refine.rs`: one step of Loop subdivision of the head after the fit, for pictures and glTF. Rims and the border to the body are held. The files do not grow. Skin triangles about 23 000 to 47 000.
- `make-person.py`: new face targets; `jaw_warp` (front outline from ear lobe to chin mapped onto one convex curve, the under-chin lifted toward the back); `nose_warp` (his nose shorter and narrower); lids lower over the iris; brows with fine inner ends; lips with some depth; an even, faint shave. Person files and hair files are made again (the hair is laid on the head; `person_hair.py` is unchanged).

**Outline, measured on the fitted default bodies, mm** (widths at 50 / 70 / 85 / 95 mm under the eyes):

| | widths | chin under the eyes | width 8 mm above the chin |
| --- | --- | --- | --- |
| woman | 134 / 113 / 78 / 33 | 99 | 55 |
| man | 128 / 114 / 91 / 71 | 104 | 68 |

Her outline turns one way all along. His still turns the other way in places (up to 8 degrees, near the jaw's corner).

For scale: Du et al., "Head-and-Face Anthropometric Survey of Chinese Workers", Annals of Occupational Hygiene 52(8), 2008, table 5 (5th to 95th percentile). Woman: face width 131 to 148, jaw-corner width 101 to 129, face length 102 to 120. Man: face width 139 to 157, jaw-corner width 105 to 136. Those are caliper values between landmarks; ours are outline widths from the eyes, so the comparison is rough. Her face width and jaw width are inside the range. **His face width (128) is below it**, and her chin may be a little short.

**Looked at** (final pictures, 64 samples, front / three quarter / side; default, S, XL and plus; before above, after below): `pictures/44/women-face.jpg`, `women-half.jpg`, `women-sizes.jpg`, `men-face.jpg`, `men-half.jpg`. XL men are cut at the top in the close view (fixed camera height), not looked at above the brows.

- **Woman: better.** No bulge and pinch at the cheek, the jaw line rises from the chin in profile, smooth ears and nose, calmer brows. **Not good:** from the front the lower face still reads as a V more than a round line; a slight corner stays at mouth height at three quarter, and a small notch where the under-chin meets the neck; the eyes still look a little fixed; the lips are still flat.
- **Man: clearly better** (narrower jaw, shorter nose, no blotches). The jaw corners are still broad; the shave is now almost unseen.
- **Full length: hardly any difference.**

**Live view.** It keeps its 9 800 skin triangles; its vertices take the smoothed places. **The jaw, ear and nose outlines still show facets at half length.** Drawing the whole finer skin live (about 47 000) removes most of them (`pictures/44/live-now-and-full-list.jpg`, left now, right full), but the test `a_fitted_person_goes_to_bytes_and_back` holds the live list at 8 000 to 10 000, which was not changed. A head-only step does not fit that limit either (splitting only the most curved edges still needs more than 14 000).

Measured on SwiftShader (no real GPU), half length, device pixel ratio 2, median ms a frame:

| live list | frame |
| --- | --- |
| before (no finer head) | 316 |
| now (same list, smoothed places) | 319 |
| whole finer skin (not shipped; a later run, on a loaded machine) | 381 and 343, against 356 and 336 for "now" |

So the full list costs a few percent here at most; that says little about an iPad.

**Memory and time.** The fitted person grows by 883 kB (woman 1 861 092 to 2 744 196 bytes; man by 881 kB): about 12 300 vertices and 24 300 triangles more, held twice (the app's copy and the GPU buffers). The fit takes 130 to 170 ms natively with or without the split (noisy). First load 3 231 956 bytes after gzip (limit 3 309 000).

**Not done.** A normal map or a depth term in the skin. The hairline and pale slivers at the hair's edge (ticket 45). The skin tests (nothing outside the field, no folded triangle) run on the fit before the split, not on the split head; the split head is above the collar.

**To decide.** Raise the live limit (the test) to draw the finer skin, or keep the live view as it is.

**After merging ticket 45:** run `make-person.py` again; both tickets write the person and hair files.

## What limits the look, ranked (step 1, before the build)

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

## Checks

`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --release -p toile-avatar` (60 tests), `npm run build:deps`, `check`, `build`, `check:size` pass. `npm test -w @toile/app`: 644 pass, **1 fails by time-out** in both runs on the loaded machine (`Drafting.test.ts`, "every step of every template", about 5.5 s against 5 s; app sources are not changed by this ticket). That file alone with `--testTimeout=30000`: 12 of 12 pass.
Browser checks `ONLY="v2 ticket 22"`: 6 passed, 0 failed.
