# 01: App shell that runs on iPad

**What to build:** A user opens the Toile URL in Chrome on a desktop or in Safari on an iPad and sees the Toile window, made from @toile/ui: menu bar, tool rail, 2D pane, 3D pane, inspector and status bar. "New project" sends a command to the Rust engine, which runs as WebAssembly, and the status bar shows the piece count from the engine snapshot. This ticket sets up the Rust workspace, the engine command and snapshot API, the web app that uses @toile/ui, and one command that runs all checks.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] The Rust workspace has an engine that takes commands and gives a snapshot. Its unit tests run natively.
- [ ] The engine compiles to WebAssembly and the web app loads it.
- [ ] The web app uses the @toile/ui components and tokens. It does not copy them.
- [ ] "New project" (menu, and Cmd/Ctrl+N) gives an empty project. The status bar shows "0 pieces", read from the engine snapshot.
- [ ] A browser test opens the built app, starts a new project and reads the status bar.
- [ ] One command runs the Rust tests, the Svelte type check, the unit tests and the browser test.
- [ ] The production build is a static folder that works from any static file server (correct MIME type for .wasm).
- [ ] The app is deployed to a static host over HTTPS and opened on a real iPad. (Needs a host account.)
