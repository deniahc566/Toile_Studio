# 44: A head that looks like a person

**Why:** The person still looks ugly beside a professional garment tool's (2026-12-27). After ticket 42 both sexes read as mannequins with one face; the woman's jaw is wide over a narrow V chin and her eyes small; triangles show in the outline of jaw, ears, hair and hands; the hairline is drawn on; the hair is a helmet with a hard edge; pale slivers show at the hairline and beside the bun.

**What:** Step 1: find what limits the look and where a better head could come from, and try one prototype. Step 2: the real build of the face (the hair is ticket 45).

**Done when**

- [x] The limits are ranked, with numbers and pictures; head sources and their licenses are known.
- [x] The head is split finer at run time: no cracks at borders, in the live view and in pictures.
- [ ] Her front outline from ear lobe to chin as one convex curve: **nearly**, not exactly (below).
- [x] A face that is clearly better than before the ticket (both sexes); hers is still not good.
- [x] The live view shows the finer head; the live limit in the test is raised (below).
- [ ] Frame time and memory on an iPad: not measured.

**Status:** face built in two rounds (step 2, then a second round on the woman and the live view); hair in ticket 45.

## Result

**Live limit raised: 10,000 to 40,000 skin triangles** (`crates/avatar/tests/person.rs`, `LIVE_MOST`). Reason: the live view now draws the head split finer, as the pictures do; before, jaw, ear and nose outlines showed facets at half length. It draws 39,452 (woman) and 39,388 (man), against 9,800 before; 40,000 is the smallest round number that holds this. The body below the head is as dense as before. A second assertion changed with it: the full list was "more than twice the live one", now "at least 7,000 triangles more" (it is 47,360 against 39,452).

**Built.**

- `refine.rs`: one step of Loop subdivision of the head after the fit, for the live view, pictures and glTF. Rims and the border to the body are held. A triangle whose pieces would fold over (lid corners, ear) is cut flat.
- `Person::lighten`: the live list keeps every head triangle and lightens only the rest; the head's rim is locked.
- `make-person.py`: new face targets; `taper` (her face narrower at the cheekbones and jaw); `eye_grow` (her eyes and lids 1.05 times); `jaw_warp` and `nose_warp`; lids lower over the iris and a little darker; upper lashes lying forward; flatter brows; a narrower mouth with a fuller lower lip and corners slightly up; an even shave. Person, skin, detail and hair files are made again (`person_hair.py`, the scalp code and the hair cards are unchanged).

**The pale strokes on the upper lids** were not a wrong card color: with the lash cards painted red they stayed between the red hairs. They were the light lid skin seen between long upper lashes standing up over it. The lashes now lie forward and the lid is a little darker. Both sexes.

**Outline, measured on the fitted default bodies, mm** (outline widths in front of the ears, at heights under the eyes):

| woman | 0 | 20 | 40 | 50 | 70 | 90 | head girth 3.0 cm above the eyes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| before this round | 155 | 150 | 140 | 132 | 113 | 79 | 541 |
| now | 148 | 139 | 128 | 122 | 107 | 78 | 540 |

For scale: Du et al., "Head-and-Face Anthropometric Survey of Chinese Workers", Annals of Occupational Hygiene 52(8), 2008, table 5 (5th to 95th percentile). Woman: face width 131 to 148 (mean 139.9), jaw-corner width 101 to 129 (mean 114.2), face length 102 to 120. Those are caliper values between landmarks; ours are outline widths, so the comparison is rough: her face width is about 139 at the cheekbones (lower half of the range, at the mean rather than in the lowest quarter), her jaw about 107 (lowest quarter). The man's shape is the same as after step 2 (face width below the female mean, under his 5th percentile of 139).

Her front outline from ear to chin turns the other way in three short places (1 degree at most), so it is convex to the eye but not exactly.

**Looked at** (64 samples, front / three quarter / side; default, S, XL and plus of each sex; the live view at half length): `pictures/44/women-face.jpg` (step 2 above, now below), `women-sizes.jpg`, `women-half.jpg`, `men-face.jpg`, `men-half.jpg`, `live-before-and-now.jpg`. XL men are cut at the top in the close view (fixed camera height).

- **Woman: better, not finished.** A narrower, longer-looking face that tapers to the chin, larger eyes, flat soft brows, a fuller lower lip, no notch under the chin from the front, no pale strokes. **Not met:** a slight corner remains at mouth height in some views; in profile a shallow bend stays where the under-chin meets the neck; the upper lids still read as a light, heavy fold; the lashes are now short; the brows are faint from a distance; the eyes were reduced after review (1.09 to 1.05, the upper lid a little lower, a lighter lash rim) and the brows made darker; calmer, but the look is still a little fixed.
- **Man:** the same face as after step 2, with the lid fix.
- **Full length: hardly any difference.**

**Live view cost**, SwiftShader (no real GPU), half length, device pixel ratio 2, median ms a frame, three runs each on a loaded machine: before 325, 322, 328; now 364, 329, 364. So up to about 12 % slower here. Not measured on an iPad.

**Memory.** The fitted person is 3.1 MB for the woman (1.86 MB before the ticket) and 2.7 MB for the man. It is held at least three times: the app's JavaScript cache, the wasm side (`ViewportCanvas.person`) and the GPU buffers (vertices and both index lists). The JavaScript cache keeps up to two persons for each avatar it holds (the last four avatars and the default), so after many changes of size and hair it can hold about ten of them, some 31 MB. The `.person` files grow by about 31 kB each (the live list has the whole head); they are not part of the first load.

**Tests on the split head.** The fit tests now also split the head of every body: no piece is folded over against the triangle it was cut from. The "no covered skin outside the shape" rule is checked there too, but **no head triangle is covered skin**, and the test now asserts that. Other tests: the live list holds every piece of the split head; no crack in either list, both sexes; two fits give the same bytes; at most two more triangles turned against their normals than before the split.

**Not done.** A normal map or a depth term in the skin. The hairline and pale slivers at the hair's edge (ticket 45).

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

After the review fixes: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --release -p toile-avatar` (60 tests), `npm run build:deps`, `check`, `build`, `check:size` (3 231 846 of 3 309 000 bytes after gzip) pass. Browser checks `ONLY="v2 ticket 22"`: 6 passed, 0 failed. `npm test -w @toile/app` was not run again (app sources are not changed); in the round before, 643 passed and 2 in `Drafting.test.ts` timed out on the loaded machine, and that file alone with `--testTimeout=30000` passed 12 of 12.
