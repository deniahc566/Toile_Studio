# 04: Autosave and reopen a project

**What to build:** Each change is saved automatically in the browser's private storage (OPFS). When the user reloads the page, the project is there. The user can export a .toile file and open it again.

**Blocked by:** 03 Draw a piece with straight lines

**Status:** ready-for-agent

- [ ] Each change is saved automatically (debounced) to OPFS. A reload restores the project.
- [ ] The project file format has a version number. Engine tests do a save-and-load round trip.
- [ ] "Export project" gives a .toile file: a download on desktop, the share sheet on iPad (Web Share API), with a download as fallback.
- [ ] "Open project" reads a .toile file from the file picker (this also opens the Files app and iCloud Drive on iPad).
- [ ] A damaged file, or a file from a newer version, shows a clear error and the current project stays.
- [ ] An "Open project" dialog lists the projects in storage, and the user can rename and delete them.
