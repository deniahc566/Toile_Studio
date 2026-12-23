# 20: A smaller first load

**What to build:** The first load grew with each ticket of v2, by about 240 KB after gzip (the tickets' Results have the parts: 11 +66, 02 +30, 14 +24, 08 +16, 17 +57, 12 +34 and smaller ones). On a phone network a visitor waits for it before the first design shows. Make it smaller without taking anything away.

**Blocked by:** nothing. Ticket 07, 13 and 18 add more later: leave a check that holds the line.

**Status:** done

- [x] A table of the first load now (gzip and brotli): the wasm by crate and by the biggest functions and data, the JavaScript by part, the CSS, the fonts, the avatar; and what the first screen needs of it.
- [x] The first load is smaller by 200 KB gzip or more against 33c3b1f, or the Result says plainly what stops it.
- [x] Nothing gets slower that a person feels: the time to the first design, the time of a cloth frame on the CPU path, the meshing, the shape of the body; measured before and after.
- [x] CPU = GPU difference 0 m still holds (the browser check), on WebGPU and on the CPU path.
- [x] A check in CI fails when the first load passes a limit that is written in one place, with the size in its message.

## Result

The first load is every file that the service worker keeps (a first visit downloads all of them), as
gzip -9 and brotli 11 of the files in `app/dist`. "Before" is 271639f (33c3b1f with tickets 07 and 19
merged: 07 added 18 KB gzip to 33c3b1f's 3 093 133).

| | gzip | brotli |
|---|---|---|
| Before (271639f) | 3 111 385 | 2 511 760 |
| After | 2 787 238 | 2 281 434 |
| Smaller by | **324 147** | **230 326** |

### The first load before (box 1)

| Part | raw | gzip | brotli |
|---|---|---|---|
| Engine `.wasm` | 5 352 783 | 1 792 796 | 1 312 425 |
| JavaScript (13 files) | 1 433 417 | 389 465 | 312 392 |
| CSS (4) | 93 761 | 17 357 | 15 163 |
| Fonts (32: Fraunces 3, Plex Sans 18, Plex Mono 10, the PDF font) | 526 744 | 516 219 | 514 399 |
| Avatar `.glb` | 266 500 | 231 909 | 194 799 |
| Icons, manifests, HTML | 173 814 | 163 639 | 162 582 |

After, the same parts: wasm 5 051 481 / 1 681 310 / 1 252 042, JavaScript (11 files) 1 261 432 /
348 517 / 276 998, CSS 95 621 / 17 385 / 15 208, fonts unchanged, avatar (now `.bin`) 166 120 /
166 193 / 166 125, icons, manifests and HTML 66 568 / 57 614 / 56 662.

The wasm: 4 562 KB of code (1 544 KB gzip), 717 KB of data (217 KB gzip: error messages and tables of
naga and wgpu-core, the WGSL, 30 KB gzip of it, and the templates', details' and size charts' JSON,
about 12 KB gzip), 40 KB of import names (12 KB gzip). Code by crate, KB raw / KB gzip of its
functions alone: toile-engine 590/200, naga 567/192, core 528/164, alloc 516/124, wgpu-core 417/163,
serde 354/45, toile-sim 180/79, serde_json 165/36, toile-web 158/64, hashbrown 129/21, toile-render
82/34, wgpu-hal 81/35, toile-avatar 79/33, toile-mesher 64/27, serde_wasm_bindgen 62/10,
wasm-bindgen 60/11, spade 57/22. About 1.15 MB of the code is for WebGL2 only (naga, wgpu-core,
wgpu-hal, wgpu-types, glow). The biggest functions, KB: `Project::apply` 62, wgpu-core
`encode_commands` 47 and `encode_render_pass` 33, naga `call_builtin` 32 and the GLSL writer 24,
`Command`'s serializer 22, naga's validator 22 and 18, `ClothSetup::sewn` 21, `incircleadapt` 19,
`GpuCloth::new` 17.

The main JavaScript file, by part (minified, KB raw / KB gzip of the part alone): bits-ui and
floating-ui 208/53, pieces of the app (stores, input, viewport, pattern) 114/37, engraved motifs
113/27, the wasm-bindgen glue 90/21, the English catalog 75/21, the Vietnamese one 73/22, Svelte
66/25, the advanced editor's shell, panes and panels 51/15, home and design editor 41/14, How it is
drafted 35/11, `@toile/ui` 31/11, fabric, look and export dialogs 28/9, icons 21/6. Each of the three
engine workers had the glue again (87 KB raw, 21 KB gzip each). Already loaded on demand: the PDF
export, the mockups, the line sheet, the collection (26 KB gzip together).

What the first screen needs: the HTML, the main JavaScript and CSS, the storage worker, the wasm and a
few fonts (4 in English, 8 in Vietnamese). The first design adds the avatar, the engine worker and a
mono font. Everything else is only for the offline copy or for later. Counted in headless Chromium
(requests and bytes of the files; no service worker):

| | before: requests, gzip, brotli | after |
|---|---|---|
| Home, Vietnamese | 16, 2 386 929, 1 838 128 | 13, 2 183 924, 1 686 059 |
| First design (T-shirt), Vietnamese, with the home files | 21, 2 691 869, 2 100 064 | 16, 2 386 157, 1 885 266 |
| Home, English | 9, 2 249 953, 1 701 322 | 9, 2 138 935, 1 641 156 |
| First design, English | 13, 2 538 411, 1 946 808 | 12, 2 341 168, 1 840 363 |
| First visit with the service worker, all requests | 62, 3 113 839, 2 513 889 | 60, 2 789 670, 2 283 541 |

### What was done

| Change | gzip less | brotli less |
|---|---|---|
| The `wasm` profile: `opt-level = "z"` for all but the hot crates (the mannequin stays `"s"`) | 99 KB | 51 KB |
| The WGSL goes into the wasm without comments and indentation (`build.rs`; line numbers stay) | 12 KB | 9 KB |
| One script for the mesh, avatar and cloth workers (`engine-worker.ts`): the glue once | 41 KB | 36 KB |
| The avatar mesh packed (`mesh-pack.ts`: differences and byte planes, then gzip in the file): the same `.glb` bytes, bit for bit | 66 KB | 29 KB |
| The five PNG icons with a palette (`optimize-png.mjs`; no pixel differs by more than 1 of 255) | 106 KB | 106 KB |

(Each line measured on 33c3b1f or on the files alone; the total above is measured.) Also, for the first
screen only (the files stay in the offline copy): in Vietnamese, đ, ă, ơ and ư now come from the
Vietnamese font files, so no latin-ext file is downloaded (on the home screen Fraunces 59 KB and IBM
Plex 32 KB less).

The check (box 5): `app/scripts/check-size.mjs`, `npm run check:size -w @toile/app`, a step of CI's
`check` job after the build. The limit is 2 860 000 bytes of gzip, written only in that file (73 KB
above today, for tickets 18 and 21). It was run here and with a lower limit (it fails and names the
largest files); it has not run on GitHub yet.

### Speed (box 3)

On the same 4-CPU machine, shared with other agents (load 4 to 80): times on the clock vary by a factor of 3,
so before and after were run in turn.

| | before | after |
|---|---|---|
| Tap on the T-shirt card to the draped cloth, WebGPU (median of 5) | 2.64 s | 1.95 s |
| The same without WebGPU (median of 5) | 3.53 s | 2.42 s |
| One cloth frame on the CPU path, 2 198 vertices (median of 5) | 100 ms | 65 ms |
| CPU time of the main thread for that tap, WebGPU / CPU path (median of 5) | 334 / 430 ms | 352 / 446 ms |
| Meshing the T-shirt / the dress (node, best of 3 × 5) | 27 / 18 ms | 29 / 17 ms |
| Body shape / avatar mesh / collision field, male (node, CPU time, best of 48) | 27 / 95 / 122 ms | 27 / 95 / 123 ms |
| A new T-shirt / a change of size / a snapshot (node, best of 3) | 7.1 / 7.5 / 1.1 ms | 8.7 / 9.1 / 1.3 ms |

No time on the clock got worse (the lower "after" values are the machine's noise as much as anything).
What is slower is the engine's model code at `"z"`: commands and snapshots take 20 to 30 % more, 0.2 to
2 ms each, and the main thread uses about 17 ms (4 to 5 %) more CPU for the first design. The meshes and the
avatar are the same bytes.

### Tried and not kept

- `wasm-opt` (binaryen 132, from npm), on the module of 33c3b1f: `-O1` 17 KB less with gzip and 5 KB
  with brotli; `-Os`, `-O2`, `-O3`, `-O4`, `-Oz` 74 to 89 KB **more** with gzip. After the `"z"` profile:
  `-O1` 14 KB less with gzip, 6 KB brotli. Not worth a 104 MB dev dependency, 25 to 150 s of build and a
  tool that rewrites the solver's code. (So no one-bit question arose.)
- `toile-avatar` at `"z"`: 11 KB gzip less; kept at `"s"` (its work is a second that a person waits for).
- The templates' notes out of the wasm: all the JSON is about 12 KB gzip and 5 KB without the notes.
- Size by crate: without `toile-engine` at `"z"` the profile gives only 20 of its 99 KB.

### Not done, proposals

1. **A wasm without WebGL2 for browsers with WebGPU** (the largest gain). Measured: without wgpu's
   `webgl` feature the module is 3 046 510 bytes, 986 193 gzip, 736 608 brotli, against 1 679 825 and
   1 251 398 with it (same profile, before the WGSL change): **694 KB gzip, 515 KB brotli less**, about
   a quarter of the first load. It is a large change: a second fat-LTO build (some 2 minutes more here);
   two different JS glues, while the app imports the glue's classes directly in many files; the page
   must ask for a WebGPU adapter before it picks the module; the service worker must keep the variant
   that the page uses (keeping both makes the first load about 1 MB larger); and a device that fails
   after the adapter, or a browser that loses WebGPU while offline, needs the other module and a reload.
   Worth a ticket of its own.
2. **JavaScript by need**: the advanced editor (15 KB gzip), How it is drafted (11 KB) and the second
   language (21 KB) could load when asked for. About 45 KB less before the home screen; nothing less in
   the offline copy, which keeps every part. It means splitting `App.svelte` and making `t()` wait for a
   catalog.
3. **Cyrillic and Greek fonts out of the offline copy** (about 140 KB gzip): a name in those scripts,
   offline and never seen online, would show in the system font. A change of what a user sees, so not
   made here.
4. Shorter import names in the wasm (12 KB gzip of import section): the glue would have to be rewritten
   after wasm-bindgen.

### Checks

On this branch with 271639f merged, one browser check at a time:

- Pass: "install as an app", "service worker", "a new version"; the two GPU against CPU checks
  (426 and 1 509 vertices, 40 frames: max difference **0 m**, box 4), and the CPU worker against the
  CPU reference 0 m in the "without WebGPU" group; "(ticket 29)"; "ticket 03)" 5 of 5; "without WebGPU"
  10 of 11; "How it is drafted" 4 of 4; "Export glTF" 3 of 3; "starts in Ecru"; "Export project
  downloads". Before the merge also "Export mockup images and 360" and the Vietnamese "Export pattern".
- **Fails, also without this ticket:** "without WebGPU (ticket 41): Simulate runs the CPU solver": the
  bodice rests after 685 frames, the check wants fewer than 600. 271639f alone gives the same 685
  frames, seam gap and nearest point. It passed here before 07 and 19 were merged, so it is probably
  ticket 19's air drag. Not changed here.
- Fails under load: "ticket 39) ... iPad landscape 1180x820" (a 10 s wait; also failed once on 271639f,
  passes alone) and "The cloth follows each change, without WebGPU" (once a frame asked at rest; passed
  alone and in the next group run).
- `cargo fmt --check`, `cargo clippy -D warnings` (toile-sim, toile-render, toile-web), the library
  tests of toile-sim (45) and toile-render (72), vitest 566 of 566, svelte-check 0 errors. Not run:
  `check:all`, the long simulation tests (the CPU solver's code did not change).

Tests changed because the files changed (same assertions): the PWA check looks for `mannequin-*.bin`,
the three checks that knew a worker by its file name now use the worker's name, and the manifest test
reads palette PNGs.

## Later

- 2026-12-22, tickets 13 and 18: the limit is 2 920 000 bytes. The tech pack takes 66 KB (its drawing code is Rust, in the engine's wasm) and the pockets, ruffles and slits with their flats 25 KB. Both are features of the first load's engine; the total (2 877 935) is still 233 KB below what it was before this ticket.
