# Hand-off: Toile MVP (2026-12-17, updated after tickets 41, 39 and 42)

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
- "without WebGPU (ticket 41): while the bodice simulates on the CPU, … the fit map …": in the CI of ticket 44 (2026-12-17) the fit map at rest read 0.0019 % against the CPU reference (limit 0). The test hook reads the positions and the strains one after the other on the CPU path, so a cloth that still moves a little between the two reads gives a difference. Ticket 63 (merged 2026-12-18) removed that race: the hook now compares the strains the map draws with the reference.
- "drag the cloth (mouse)" (ticket 47's full check, 2026-12-18): after the release the cloth fell 20 mm against a limit of about 23.5 mm under load; alone it passed twice (27 and 28 mm).
- "Fabric (ticket 30): the sample bodice at rest goes on from its shape …" (since ticket 46): its first wait for rest (240 s) ran out in `check:all` at a load of about 40; alone it passed (Denim 43 s, Silk satin 46 s to the new rest). The cloth collision made the bodice's SwiftShader frame about twice as long; it is off by default since the last commits of ticket 46, so this should go away. Run it alone with `ONLY="Fabric (ticket 30)"`.
- "Long press (finger, then pen) opens the context menu …" (main's CI after ticket 46, run 50226302898, 2026-12-18): `waitForStatus` timed out after 10 s at the check's start (browser-test.mjs:1174); on the same tree it passed alone twice.
- The fit map's drag check needed its test hook to read positions and strains in one task (24be99c); a race like it can hide in other hooks that await two reads.
- "without WebGPU (no adapter): WebGL2 draws …": in CI the first variant gave 0.31–0.55 of 255 against WebGPU (limit 0.5); here it gives 0.07. If it fails again, look at the uploaded pictures.

## Order of work

1. Done and live (2026-12-17/18): 43, 44, 45, 64, 63, 62, 47, 46, each through /simplify and its own PR (deniahc566/Toile_Studio #3–#10). 46 was squash merged without waiting for its CI, at the user's word ("Merge ngay không chờ CI"); its last local full check ran before its second /simplify round. Its open items: the CPU cost with the collision on (+24 % bodice, +50 % T-shirt; the next exact lever is SIMD boxes per patch, the cheapest is keeping the lists of unmoved patches, a physics change for the user to decide), and the GPU workgroup rewrite of `find_contacts`. The cloth collision is off by default (the user's decision, 2026-12-18).
2. Queue, as agents free up (at most 3 at a time), in this order: 63 (the /simplify fixes of 41, 39 and 42; it starts on the first free agent) → 62 (UI/UX pass for iPad: first, it changes the layout that every later ticket builds on) → 64 (the knits' bending from measured drapes; after 45) → 46 (self-collision and layers) → 47 (darts, pleats) → 48 (DXF-AAMA) → 49 (grading) → 50 (duplicate, rotate, mirror) → 51 (measure 2D and 3D) → 27 (nonlinear stretch) → 53 (buttons, zippers, topstitch) → 52 (tack, freeze, fold angle) → 55 (textures, prints, colorways) → 56 (advanced pattern tools) → 54 (elastic, shirring, fusing, shrinkage) → 57 (more mannequin measurements, bodies, poses) → 58 (stress and pressure maps) → 59 (render, snapshots, export formats) → 60 (tech pack, BOM, marker). 61 (cloud, sharing, API) is dropped: the user does not need it.
   **Paused (2026-12-18): the user asked to do 63, 62, 64, 46 and 47 and then stop; all five are merged.** Do not start 48 or later without their word.
   Rules for the queue:
   - The solver tickets never run at the same time (they change `cpu.rs`/`energy.rs`/`solver.wgsl`): 46 → 27 → 52 → 54. Start the next one only after the one before is merged.
   - 64 after 45; 57 after 44; 60 after 48, 49, 51, 53 and 55 (it prints their data); 58 after 27.
   - Skip a ticket whose blocker is not merged and take the next one.
   The gap list (`.scratch/toile-mvp/gap-list.md`) says where each ticket comes from.
3. 22 with the user (41 is live).
4. Review with the user: the glossary rows added in ticket 39.

Run at most **3 agents at a time**. The machine has 4 CPUs; 4 agents crashed Chromium.

## How we work

- **Tickets** are files in `.scratch/toile-mvp/issues/NN-*.md`. Each has acceptance boxes, a Status and a Result section with numbers. Agents tick boxes and say plainly what is not met.
- **Agents** work in git worktrees (`.claude/worktrees/agent-*`) and commit on their branch, without pushing. Before a merge, review the diff (treat agent reports as unchecked). Then:
  1. Merge into `main`.
  2. Run the full check.
  3. Push.
  4. Remove the worktree: `git worktree unlock`, `git worktree remove --force`, `git branch -d`.
  5. Tell the agents that are still running that `main` moved, so they merge it.
- **Checks:**
  - `npm run check:all` runs Rust fmt, clippy and tests; the ui and app checks (svelte-check, vitest); a vite build; and `node app/scripts/browser-test.mjs` (headless Chromium with SwiftShader, about 110 checks).
  - It takes 40–60 min. Run it in the background with a long timeout.
  - `ONLY=<text>` runs only the browser checks whose name has that text.
  - Flaky under load: "Show mesh: the page stays responsive", "drag the cloth (mouse)", "Open project dialog…". Run them again alone before you call them failures.
- **Solver rule:** the CPU solver (`crates/sim/src/cpu.rs`, `energy.rs`) and the GPU solver (`solver.wgsl`) match operation by operation. The browser test needs a maximum difference of 0 m between them.
- **Builds:**
  - The wasm uses the cargo profile `wasm` (fat LTO, `opt-level = "s"`, the solver crates at 3; see `Cargo.toml` and `app/scripts/build-wasm.mjs`).
  - The first-load size matters: README has the size table.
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
