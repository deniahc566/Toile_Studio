# 04: Autosave and reopen a project

**What to build:** Each change is saved automatically in the browser's private storage (OPFS). When the user reloads the page, the project is there. The user can export a .toile file and open it again.

**Blocked by:** 03 Draw a piece with straight lines

**Status:** done (iPad share sheet and Files picker check open)

- [x] Each change is saved automatically (debounced) to OPFS. A reload restores the project.
- [x] The project file format has a version number. Engine tests do a save-and-load round trip.
- [x] "Export project" gives a .toile file: a download on desktop, the share sheet on iPad (Web Share API), with a download as fallback.
- [x] "Open project" reads a .toile file from the file picker (this also opens the Files app and iCloud Drive on iPad).
- [x] A damaged file, or a file from a newer version, shows a clear error and the current project stays.
- [x] An "Open project" dialog lists the projects in storage, and the user can rename and delete them.

## Notes

- File format: the engine owns it (`crates/engine/src/document.rs`). JSON `{ format: "toile", version: 1, nextId, project }`; `project` is the serde shape of `Project`/`Piece`. No UI state, no undo history. Older versions go through `MIGRATIONS` (none yet; the hook is tested with fake steps); a newer version is refused. The README says how a later ticket adds saved data (serde default + version + migration step + load check + fixture test).
- `Engine::load(bytes)` is a method, not a `Command`: it replaces the project, clears the history (like `newProject`), sets the ID counter from `nextId` (at least the largest ID + 1) and increases `revision`. New command `renameProject { name }` (an undo step) for Rename in the dialog.
- Storage: OPFS in a dedicated module worker with sync access handles. Two slot files per project (header line with seq, name, time, length, CRC-32 over the header fields and the bytes); a save never writes over the newest good slot. The project list comes from the slot headers, so there is no separate index file. `last-project` has the project to reopen.
- Autosave: 500 ms after the last change (key: engine revision), and at once on `visibilitychange` (hidden) and `pagehide`; Mod+S saves at once. "Saving" / "Saved" / "Not saved" at the right end of the status bar.
- File menu: New project, Open project (Mod+O, the dialog), Open file, Export project. Open file makes a new stored project. Deleting the open project opens the last saved one, else a new project.
- To check on a real iPad (ticket 22): the share sheet for Export (touch device + `canShare`), `accept=".toile"` in the Files picker (Safari can grey out unknown extensions), `click()` on a `hidden` file input, and OPFS directory iteration in Safari's worker.
- Not done: two tabs that change the same project (the last write wins); persistent storage (`navigator.storage.persist()`) is ticket 21.

