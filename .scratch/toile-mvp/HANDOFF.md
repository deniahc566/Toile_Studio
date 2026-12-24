# Hand-off: Toile MVP (2026-12-17, updated after tickets 41, 39 and 42; v2 state 2026-12-20)

**Pivot (2026-12-20):** Toile is now "Canva for clothing design": templates, details, a live 3D body, a sewable pattern and mockups. Read `docs/product-v2.md` and the v2 tickets in `.scratch/toile-v2/issues/` first. The MVP below is the engine under v2; its editor becomes the Advanced layer. The "Order of work" below is replaced by the v2 order.

Read this first in a new session. Then read `README.md` (the long technical notes) and the open tickets in `.scratch/toile-mvp/issues/`.

## What Toile is

Toile is a browser and iPad (PWA) app for clothing patterns, in the spirit of Clo3D:
- a 2D pattern editor;
- a 3D avatar;
- a cloth simulation.

The stack:
- Rust crates in `crates/`: engine, mesher, sim (VBD cloth, CPU `cpu.rs` and GPU `solver.wgsl`), render (wgpu), avatar, tokens and web (wasm-bindgen). They compile to WASM.
- A Svelte 5 app in `app/`.
- The `@toile/ui` component library in `ui/`.
- The design system in `design-system/project/`.

| | |
|---|---|
| Repo | https://github.com/deniahc566/Toile_Studio (branch `main`) |
| Live | https://toile-studio.pages.dev |
| Deploy | Every push to `main` runs GitHub Actions (`.github/workflows/ci.yml`): checks, deploy to Cloudflare Pages, browser test. The deploy does not wait for the browser test. The secrets are set. |

## State at hand-off (updated 2026-12-17, second session)

`main` = the merge of ticket 42 or later. All merged work passed `npm run check:all` (117 browser checks); CI on `main` passed in full at 09af630.

### Done

Tickets 01–21, 23–26 and 28–42 are done. The recent ones:

| Ticket | What it did |
|---|---|
| 42 | Solver stability: an energy check after each step (the kinetic energy pays for a gain; `limit_energy`, share 0.2) and an area term for triangles below 0.7 of their rest area, on the CPU and in `solver.wgsl` (a new `element_energy` pass). **Not met:** the GPU frame on SwiftShader is 10–30 % slower (budget 10 %); the area term's branch is the cost (SwiftShader runs both sides). The CPU path (ticket 41) is not slower. The user accepted it. Ticket 34's release test allows 90 frames (was 60) and a 10 % wider swing. The 5 mm lift passes but is chaotic (25.5 % stretch from another settled sheet). |
| 39 | Vietnamese UI: catalogs `app/src/i18n/en.ts` and `vi.ts` (by key), engine messages are key + values, language switch, decimal comma. About 21 glossary rows were added during the work without a checked source ("Terms added during the work" in the ticket and in `design-system/project/01-writing.md`): the user should review them. |
| 41 | The cloth on the CPU without WebGPU: the CPU solver in a Web Worker (`crates/web/src/cloth_worker.rs`, `cpu_cloth.rs`, `cloth_wire.rs`, `app/src/viewport/cloth-worker.ts`). WebAssembly SIMD is on (`.cargo/config.toml`). A slow CPU gets a larger mesh edge length proposed. The iPad numbers are for ticket 22. |
| 40 | Drawing without WebGPU: WebGL2 through wgpu's GL backend. The status bar shows "Graphics WebGL2". |
| 36 | Sewing on the mirrored half of a folded piece. Project files are now version 10. |

CI fix (2241f10): the browser job now gets `app/src/generated` (artifact `wasm-glue`; `node-engine.mjs` needs it), and a failed WebGL2-against-WebGPU pixel check prints its difference by bands and uploads both pictures (artifact `browser-test-failures`).

### Open

| Ticket | Notes |
|---|---|
| 27 Nonlinear stretch | Next. Read the ticket 27 notes in README (Mesh size advice, Solver stability): shear stiffening in folds; the area term's cost on the GPU. |
| 22 Verify the MVP on a real iPad | The user does it. Their iPad is an iPad Pro 12.9-inch (5th gen), iPadOS **17.5.1**, Safari 17.5, with no WebGPU. **The user keeps that version.** 40 and 41 are live: next try now, with the script in ticket 22 (record the frame time from the status bar, and memory). |

### Design-system artifact

The new design-system artifact "Toile" is slug `501ce70c-32e1-4584-b617-756708861445` (version 1797508585-3c8b, made 2026-12-17 from `design-system/project/` after ticket 39; the motifs uploaded again from `motifs.py`). The old one (`a034bfc1-…`) belonged to the old account and cannot be read. Next changes go to the new slug: `list_files`, then `publish_files` in patch mode, `project/design-system.json` last.

### Flaky checks (seen in this session)

- "the T-shirt at 20 mm on the CPU" (ticket 41): a long task of 150–160 ms under load (SwiftShader drawing). Run it alone with `ONLY="T-shirt at 20 mm"`.
- "Fabric (ticket 30): the sample bodice at rest goes on from its shape …" (since ticket 46): its first wait for rest (240 s) ran out in `check:all` at a load of about 40; alone it passed (Denim 43 s, Silk satin 46 s to the new rest). The cloth collision makes the bodice's SwiftShader frame about twice as long. Run it alone with `ONLY="Fabric (ticket 30)"`.
- The fit map's drag check needed its test hook to read positions and strains in one task (24be99c); a race like it can hide in other hooks that await two reads.
- "without WebGPU (no adapter): WebGL2 draws …": in CI the first variant gave 0.31–0.55 of 255 against WebGPU (limit 0.5); here it gives 0.07. If it fails again, look at the uploaded pictures.

## Order of work (v2, 2026-12-20)

**Paused by the user on 2026-12-24.** Read `.scratch/toile-v2/NEXT.md` first: the brief for whoever goes on. In this order:
- **21** (folded collars), branch `wip/v2-21-folded-collars`: both collars read on the avatar and are offered; left: the README section, the ticket's Result, the last checks.
- **22** (a model like a person), branch `wip/v2-22-person-model`: part 1 accepted; next: the base layer without body detail (a must before it ships), a smaller head, the bun and the flats; then part 2 (the app). The brief is in the ticket and in "Round 2" below it. Default hair: the low bun, the ponytail as a choice; the user has not chosen yet.
- **23** (a line that folds), branch `wip/v2-23-fold-line`: part 1 in work: signed fold angles, contacts between the layers and a folded start are written; garments without a fold rest bit for bit as before (the agent's report, not checked); no pictures seen yet.
- Then **19** (asked for after 21), 28, 31 and the rest of the list below.

1. Done and on `main` (PR #11, squash commit abc2ff4, 2026-12-23; the pull request keeps the single commits): v2 **01** (templates, T-shirt, designs; file version 14), **03** (home and design editor; the MVP window is `#/advanced`), **11** (fabric looks, prints, logos, colorways; file version 15), **09** (pattern PDF), **02** (the body's measurements, linking and sizes; file version **16**), **16** (the male body and the men's size chart; no new file version), **05** (necklines and sleeves as details; file version **17**), **15** (Advanced › Edit pattern, the question before a design leaves its template), **14** (Advanced › How it is drafted: the formula view), **04** (the live cloth: no Simulate button in the design editor, sliders), **10** (mockup images and the 360° video; poses are left), **17** (trims: buttons, zips, topstitch; file version **18**), **06** (A-line skirt and shift dress), **08** (edit on the 3D garment: tap a part, handles, drag a detail on), **12** (collection: the strip, the grid, the line sheet; file version **19**), **07** (the shirt with the mandarin collar and cuffs; its folded collars are not offered yet: ticket 21). The `wip/v2-*` branches are merged and can be deleted. **19** (the cloth settles faster) is open: more air drag was merged and taken back, because the sample bodice and the shirt got worse; its measuring tool stays. **20** (a smaller first load: 324 KB gzip less, a size limit in CI) is merged. **13** (tech pack: a PDF with flats, points of measure, trims, pieces and seams) and **18** (pockets, ruffles, side slits; pleats are drafted but not offered) are merged. In work on 2026-12-23: **21** (the folded collars): its work is on `wip/v2-21-folded-collars` (above). After it: **19** again (a better first place for the pieces). The next file version is 20.
2. Ticket 07 was too large: it is split into **07** (the shirt and its collars), **17** (trims: buttons, zips, topstitch) and **18** (pockets, ruffles, pleats, slits). After 21 all the v2 tickets but 19 are done; then the open points below. Every new detail needs a flat (`crates/engine/flats/`), and a seam that buttons close needs `"closure": true` (ticket 13).
3. **For a fashion student** (asked for on 2026-12-24, in this order): folds **23** (a line that folds) → **24** (pressed pleats), **25** (turned edges and lapels); pattern changes **28** (cut and join) → **29** (move a dart, slash and spread, princess seam), **30** (trace a new piece); layers **26** (sew onto the inside of a piece) → **27** (lining and interfacing); **31** (DXF export, free of the others). They take over MVP tickets 48 (export), 50, 52 (fold angle), 54 (fusing) and 56. Also **22** (a model that looks like a person) and **19**. File versions: 23 takes 20; 26 and 27 take the next free ones.
4. **Nearer to Clo3D** (asked for on 2026-12-24, after 3): **32** (a final look for pictures: fine cloth, better light), **33** (sizes for your own pattern), **34** (one garment over another), **35** (a tailored jacket), **36** (leather and thick fabrics), **37** (stretch and underwear). 32 and 33 are plain work; 34 to 37 are hard and may end with "not offered".
5. MVP 22 with the user (iPad, iPadOS 17.5.1): 40 and 41 are live.
6. Done on 2026-12-23: the user approved the added Vietnamese terms (`01-writing.md`) and accepted the assumed values of the sizes and the patterns as they are. No pattern maker has checked the values: they keep their `assumed` mark in the files, and the tech pack is not a promise of fit.

The MVP gap tickets 27, 48–52, 54, 56, 58 are parked; 53, 55, 57, 59, 60 are replaced by v2 tickets.

Run at most **3 agents at a time**. The machine has 4 CPUs; 4 agents crashed Chromium.

## v2 follow-ups (from the agents' Results, 2026-12-20)

- 01: no notches; 21 of 32 size values and the default mannequin's neck, shoulder, back length and arm length are assumed, and the sources were read only in search summaries: a pattern maker should check them (ticket 01's Result has the list).
- 05: 23 of the 24 values of the details, their ranges and the ease ranges are assumed (list in the ticket's Result); a T-shirt design saved by a build of this branch before 05 (file versions 14–16) opens detached (`main` wrote version 13 until PR #11, so no released file has such a design); a 70 cm sleeve on women's M rests with a seam 4 mm open; the sleeveless armhole has no binding; the terms need the user's review.
- 07: with the cloth collision off, each layer above 0 rests 2 mm farther from the body (`LAYER_LIFT`), also in the user's own projects; the men's shirt buttons on the women's side; the PDF draws the folds of the cuff and the placket as stitching lines; collar handles show from the back and the right only (one outward direction for each piece in `crates/web/src/garment.rs`).
- 20: a wasm without WebGL2 for browsers with WebGPU would take 694 KB gzip more off the first load (a large change: two modules, the service worker keeps one); JavaScript by need about 45 KB; both measured in the ticket.
- 13: no tolerances and no sewing order (no source); prints and sleeve logos are not drawn on the flats; the ways to measure and the Vietnamese terms are unchecked.
- 18: a pocket is a stitched outline in 3D, not a second layer of cloth (nothing can be sewn to the inside of a piece); pleats crumple under the waistband and wait for the fold angle (MVP ticket 52); no darts for the T-shirt and the shirt; heights, lengths and places are assumed.
- 12: the file does not keep the drapes (2.6 MB for 8 designs), so after a project opens the grid shows flat drawings until the user drapes them; the grid and the line sheet show the front only; at touch density the dress has three toolbar rows at 1280 px with the library open; "line sheet" stays English in Vietnamese: ask the user.
- 08: not tried on an iPad or with a Pencil (emulated events only); a logo cannot be dragged on the garment yet; a pair of sleeves has its handle on one side; a new number option gets a handle with `"handle": {"edge": "piece.edge", "at": 0..1}` in its template or detail file.
- 06: the sources were read only in search summaries; the user can allow thietkerap.com.vn and diendanmay.com in the environment's network settings to check them. The dress has no opening (a knit dress). The cutting line in the PDF goes into the darts. In a mockup without the avatar a sewn seam shows a white hairline where the cloth is half a millimetre open (the waistband of the skirt): close the sewn pairs for the picture.
- 17: the app has no control to add a zip (the skirt has one from its template), no buttonhole or overlap; the default color of a trim goes with the fabric of the piece, also in the mockup of another colorway; the first load grew by 56.5 KB gzip (54 KB of it wasm): the largest step of v2, look at it in the first-load ticket.
- 10: the video box is open: Safari was not run (it should give MP4), nor the share sheet of a real iPad: the user tries both on the live site. Poses are left (a rigged body, a field and a drape for each pose: a ticket of its own). WebM was only tested by its structure.
- A piece cut on the fold has one weave and one print across the fold line now (`uv_mirror` in `look.rs`); only a bias grain is mirrored, as MVP ticket 36 chose.
- 04: not met: short to long sleeves rest after 222 frames (3.7 s at 60 frames a second, 2 s asked; 13.7 s on the CPU path here, 6 s asked): a damped settle after a change, the same in `cpu.rs` and `solver.wgsl`, is the next step. Not measured: the frame rate of a slider on a real GPU (the user's Mac or iPad). Another detail, another kind of body and a remake that opens a seam 30 mm more start from the placement. In the design editor a browser check waits for the live cloth (`clothOf` in `browser-test-home.mjs`): no Simulate, `data-placed` is 0.
- Floating boxes of `@toile/ui` (tooltip, menu, popover, select) are `strategy="fixed"`: absolute ones made the page wider after a rotation.
- 14: every value, piece and edge of a template or a detail needs its text in both catalogs, and each source note a text in `app/src/drafting/notes.ts` (tests fail without); point names are not written on the pattern; the first load grew by 23.8 KB gzip. The first loads of 02, 09, 11 and 14 add up to about 130 KB gzip: look at what can load on demand (the drafting panel, its notes, the size charts) before the release.
- 15: Draw asks to leave the template too, although a remake would keep the new piece; a drag goes back at the release, then the app asks; `Engine::detaches_design` is also true for a command that deletes a live design (12 must not ask "Leave the template?" for a delete). Not tried on an iPad.
- 03: the new glossary rows ("Terms added for v2 ticket 03") have no checked source: review with the user.
- 11: prints and logos are not drawn in the 2D pattern; a logo is placed with number fields (drag: 08); a print's transparent parts are opaque in glTF; images live in the project file, so 15.6 MB of images make each autosave 105–220 ms; colorways are on the project (move to the design: 12); the first load grew by 66 KB gzip; on a flat piece seen from the front, poplin and satin differ mostly in brightness.
- 09: the first load grew by 10.8 KB gzip (its box said it does not grow); Safari not tested; "all sizes" in the dialog shows the women's chart's names (the men's are the same names, and a man's design is graded by the men's chart); pieces are laid out in rows, not nested.
- 02: a narrow shoulder with a large bust comes out wider than set (the tab shows what the body measures); the crotch height is a fixed landmark; the new chart rows (under-bust, upper arm, thigh, crotch height) are assumed; the first load grew by 29.5 KB gzip.
- 16: the men's hip, shoulder, back length, arm length, upper arm, thigh and crotch height are assumed, and the other values were read only in search summaries: a pattern maker should check them; the advanced editor cannot choose the kind; the fit map was not checked on its own on the male body.
- Drag: cloth pulled up along the torso can stay up after the release (17–92 mm lower after 3 s, of a pull of 93 mm, by the frame of the press; the same before and after 02 and 09). It folds and friction holds it. The browser check now pulls the cloth off the body, where nothing holds it. A user may see cloth stay lifted: look at it with 04 (live cloth).
- Merge of 01 and 11: a design's remake now keeps a piece's print (test `a_remake_keeps_the_print_and_the_logo_of_a_piece`).

## Model and effort (decided with the user, 2026-12-20)

Opus 5.5 at xhigh for everything was too slow and used too many tokens. About 3/4 of the tokens were context read again on each call (long agent transcripts and a 286 000-token main conversation); about 1/4 was output, thinking included. Relative price per token (API prices): Fable 5.2 ×2, Opus 5.5 ×1, Sonnet 5.5 ×½, Haiku 5.5 ×1/40.

| Work | Model | Effort |
|---|---|---|
| Main session: tickets, reviews, merges | Opus 5.5 | medium (high for brainstorms and design) |
| All agents that write code, hard tickets too (user, 2026-12-22; before, hard tickets went to Opus) | the newest Sonnet (see below) | high |
| Mechanical work (search the code, read test logs) | Haiku 5.5 | low |
| Fable 5.2 | not used (twice the price of Opus; this project does not need it) | |

Set `model` and `effort` on every Agent call by this table. The Agent tool takes only the name `sonnet`, and Claude Code chooses the version behind it. To pin the version, set `env.ANTHROPIC_DEFAULT_SONNET_MODEL` in `.claude/settings.local.json`. Git ignores that file, so a new container needs it again. A session cannot save this variable on the cloud environment (it is reserved): only the user can, in the environment's settings. A running session reads it only after its process starts again: ask a small agent for its model ID before you hand out work. The user sets the main session's model and effort in the app.

Ways of working that save time and tokens:
- **Agents do not run `npm run check:all`.** They run `cargo fmt`, `cargo clippy` and the Rust tests of the crates they touch, the unit tests (vitest), svelte-check, and only their own browser checks (`ONLY=<text>`). The main session runs the full check once, at the merge; CI runs the browser test again after the push.
- **Start a new main session** when the conversation gets long (over about 150 000 tokens): write the state into this file first.
- **Small tickets.** A ticket that will take an agent more than a few hours is split first (v2 01 is a candidate: the format and evaluator, then the T-shirt, then the design model and the file).
- **Agents do not read all of `README.md`** (it is long): they search it for the sections they need.
- **Agent briefs are short:** the ticket path, the files to read, the parallel work, and these rules.

## How we work

- **Tickets** are files in `.scratch/toile-mvp/issues/NN-*.md`. Each has acceptance boxes, a Status and a Result section with numbers. Agents tick boxes and say plainly what is not met.
- **Agents** work in git worktrees (`.claude/worktrees/agent-*`) and commit on their branch, without pushing. Before a merge, review the diff (treat agent reports as unchecked). Then:
  1. Merge into `main` (a cloud session pushes only to its own `claude/…` branch: merge there, push, and keep one PR to `main` open; the user merges it).
  2. Run the full check.
  3. Push.
  4. Remove the worktree: `git worktree unlock`, `git worktree remove --force`, `git branch -d`.
  5. Tell the agents that are still running that `main` moved, so they merge it.
- **Checks:**
  - `npm run check:all` runs Rust fmt, clippy and tests; the ui and app checks (svelte-check, vitest); a vite build; and `node app/scripts/browser-test.mjs` (headless Chromium with SwiftShader, about 110 checks).
  - Only the main session runs it, at the merge (see "Model and effort").
  - It takes 40–60 min. Run it in the background with a long timeout.
  - Do not merge into the checkout while the browser test runs there: it loads its scripts one by one, so new checks then run on the old build and fail (seen on 2026-12-22).
  - `ONLY=<text>` runs only the browser checks whose name has that text. `SHARD=<k>/<n>` runs one part of them; CI runs four parts on four machines, split by the time of the slow checks (`app/scripts/browser-test-parts.mjs`: add a new check that takes more than 2 minutes). Each line ends with the seconds the check took.
  - Flaky under load: "Open project dialog…". Run it again alone before you call it a failure. ("Show mesh: the page stays responsive" measured the time on the clock: on a slow machine the page waits 300–1 200 ms for the software GPU while it works for 3 ms. It measures the CPU time of each task now, by a trace. "drag the cloth (mouse)" was its pull up along the torso; both fixed on 2026-12-22. So look for the cause before you say "load".)
  - With three agents at work a drape check takes 5–15 minutes here (4 CPUs, load 18). Run only short checks in the main checkout and leave the drapes to CI (32 minutes for the whole run). "Target page, context or browser has been closed" after a round number of seconds is your own `timeout`, not a crash.
  - After a merge that changes `package-lock.json`, run `npm ci` in the main checkout before the browser test.
- **Solver rule:** the CPU solver (`crates/sim/src/cpu.rs`, `energy.rs`) and the GPU solver (`solver.wgsl`) match operation by operation. The browser test needs a maximum difference of 0 m between them.
- **Builds:**
  - The wasm uses the cargo profile `wasm` (fat LTO, `opt-level = "z"`, the solver crates at 3; see `Cargo.toml` and `app/scripts/build-wasm.mjs`).
  - The first-load size matters: README has the size table; `app/scripts/check-size.mjs` has the limit (CI).
- **Text:**
  - UI text is English in ASD-STE100 (simple technical English).
  - Vietnamese (ticket 39) follows the rules and the glossary in ticket 39.
  - Tone marks follow QĐ 1989 ("xoá, hoà, thuỷ"), text in NFC.
- **Project files:** version 10. Change the version only with a migration and fixture tests.

## The user

- Writes in Vietnamese. Reply in Vietnamese, short and direct.
- Likes speed: run tickets in parallel, merge as soon as checks pass, and report what is left.
- Wants Toile to run on their iPad on iPadOS 17.5.1 (no update).
- Do not repeat device serial numbers or network addresses from their screenshots.
