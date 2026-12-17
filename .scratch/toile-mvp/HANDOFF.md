# Hand-off: Toile MVP (2026-12-17)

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

## State at hand-off

`main` = the commit that adds this file, on top of f4e9e66. All merged work passed `npm run check:all`.

### Done

Tickets 01–21, 23–26, 28–38 and 40 are done. The recent ones:

| Ticket | What it did |
|---|---|
| 40 | Drawing without WebGPU: WebGL2 through wgpu's GL backend. Simulate is off there. The status bar shows "Graphics WebGL2". |
| 36 | Sewing on the mirrored half of a folded piece. Project files are now version 10. |
| 38 | Mesh size advice after the new bending. |
| 34 | Firmer drag: a patch of vertices with a force limit. |
| 35 | My fabrics. |
| 31 | Seam damper. |
| 32 | Hinge bending. |

The last commit before this file, f4e9e66, fixes a long press that a late timer turned into a tap.

### Open: unfinished work saved on `wip/*` branches

The three agents below were stopped mid-task when the usage limit ran low. Each branch is a snapshot of the agent's worktree:
- one commit on top of its base;
- it holds uncommitted, half-done work;
- it was **not checked** (it may not build).

Continue on the branch:
1. Read its ticket file and `git diff <base>..wip/ticket-NN`.
2. Finish the work.
3. Merge `main` into it.
4. Run the full check.
5. Merge into `main`.

| Branch | Base | Ticket | Where the agent stopped |
|---|---|---|---|
| `wip/ticket-41` | 75dcfd9 | 41: simulate the cloth without WebGPU. The CPU solver runs in a Web Worker, for Safari 17.5 on iPadOS 17.5.1. | Code mostly written: `app/src/viewport/cloth-worker.ts`, `cloth-solver.ts`, `cpu-speed.ts`, `app/scripts/browser-test-cpu.mjs`, and changes in `crates/web`. Next it was writing the README (Layout rows; the ticket 40 bullet "Off with WebGL2"; a new ticket 41 section). Its speed numbers and the check results are not recorded: measure again. |
| `wip/ticket-39` | 75dcfd9 | 39: Vietnamese UI in simple Vietnamese. Catalogs with keys; engine messages become key + values. | Mid-way. It was moving engine strings to keys (`crates/engine/src/message.rs`, new). Next: the name in `fabric.rs` `AddFabric`, and removing `name`, `source` and `assumed` from the presets. The glossary and the writing rules in the ticket are final (the user approved them). |
| `wip/ticket-42` | 2162260 (older `main`) | 42: a fold that does not crush, and a flap that does not gain energy (solver stability). | It had added an energy limit (`limit_energy`) and a probe test `crates/sim/tests/probe42.rs`. Next: fill in the doc numbers, build, run the lib tests, then the strip and the lift checks. It has **not** merged main: it needs `mirror: None` on its `ClothPiece` literals (ticket 36). The CPU solver and `solver.wgsl` must still match exactly. |

### Open: not started

| Ticket | Notes |
|---|---|
| 27 Nonlinear stretch | After 42. |
| 22 Verify the MVP on a real iPad | The user does it. Their iPad is an iPad Pro 12.9-inch (5th gen), iPadOS **17.5.1**, Safari 17.5, with no WebGPU. **The user keeps that version.** So 40 (done) and 41 must make Toile work there. Next try: after 41, with the script in ticket 22 (record frame rate and memory). |

### After ticket 39: update the design-system artifact

The design-system artifact "Toile" (slug `a034bfc1-a388-4bbb-b4d1-af52eceab513`, last version 1797475815-7cc9) belongs to the **old account**: a new account cannot edit it.
- Either the user shares it, or
- publish a new artifact from `design-system/project/` (send `design-system.json` last).

## Order of work

1. 41: the user waits for it, to test on the iPad.
2. 42, then 27.
3. 39, then the design-system artifact.
4. 22 with the user.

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
