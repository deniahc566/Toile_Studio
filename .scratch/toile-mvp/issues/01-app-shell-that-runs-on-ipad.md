# 01: App shell that runs on iPad

**What to build:** A user opens the Toile URL in Chrome on a desktop or in Safari on an iPad and sees the Toile window, made from @toile/ui: menu bar, tool rail, 2D pane, 3D pane, inspector and status bar. "New project" sends a command to the Rust engine, which runs as WebAssembly, and the status bar shows the piece count from the engine snapshot. This ticket sets up the Rust workspace, the engine command and snapshot API, the web app that uses @toile/ui, and one command that runs all checks.

**Blocked by:** None (can start immediately)

**Status:** done (deploy to a real host and iPad check open)

- [x] The Rust workspace has an engine that takes commands and gives a snapshot. Its unit tests run natively.
- [x] The engine compiles to WebAssembly and the web app loads it.
- [x] The web app uses the @toile/ui components and tokens. It does not copy them.
- [x] "New project" (menu, and Cmd/Ctrl+N) gives an empty project. The status bar shows "0 pieces", read from the engine snapshot.
- [x] A browser test opens the built app, starts a new project and reads the status bar.
- [x] One command runs the Rust tests, the Svelte type check, the unit tests and the browser test.
- [x] The production build is a static folder that works from any static file server (correct MIME type for .wasm).
- [ ] The app is deployed to a static host over HTTPS and opened on a real iPad. (Needs a host account.)

## Notes

- Not done: deploy to a static host over HTTPS and a test on a real iPad. This container has no host account and no iPad. `npm run build` gives `app/dist/`, a static folder with relative URLs. The browser test serves it with a plain Node file server and also checks iPad sizes (1180x820, 820x1180) and a 320 px window with touch emulation.
- One command: `npm run check:all` at the repo root (Rust fmt, clippy and tests; ui check, tests and build; wasm build; app svelte-check, unit tests and build; browser test with axe WCAG 2.2 AA checks).
- MIME type: the browser test checks that `.wasm` comes as `application/wasm`. If a server sends another type, the wasm-bindgen glue uses a slower path and the app still works (the test checks this too).
- Cmd/Ctrl+N: in a normal Chrome tab, Chrome keeps Ctrl+N for "new window" and the page does not get the key. The page gets it in an installed app window (ticket 21) and in the test browser. The File menu and the "New project" button always work. Check Safari on iPad with a hardware keyboard in ticket 22.
- Decided: before the first "New project" there is no project (`project: null`), so the status bar shows "No project". After it, the status bar shows "0 pieces". Engine and app tests pin this.
- Decided: `isShortcutBlocked(target)` is now in `@toile/ui` (the ToolRail rule: no shortcuts in text fields, menus, list boxes and dialogs). Use it for every app shortcut.
- Decided: the app uses `@toile/ui` from `ui/dist` through the npm workspace. Run `npm run build:deps` after a change in `ui/` or `crates/`.
