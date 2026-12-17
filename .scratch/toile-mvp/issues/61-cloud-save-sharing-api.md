# 61: Cloud save, sharing and an API

**What to build:** Projects live only on one device today (OPFS, ticket 04). Save to the cloud, open on another device, share a read-only view, and script the engine (gap list, item 12). The user asked for the whole gap list to be ticketed and queued (2026-12-17; `.scratch/toile-mvp/gap-list.md`).

**Blocked by:** See the queue in HANDOFF.md.

**Status:** dropped: the user does not need it ("Lưu đám mây, chia sẻ, api => không cần đâu", 2026-12-17)

- [ ] Design first (say what was chosen and why: the hosting, accounts, cost, privacy): projects stored in the cloud with sign-in, synced between devices, with conflict handling (the engine's commands make it possible to merge or to keep both).
- [ ] Share: a link that opens a project read-only in the browser (the 3D garment and the pattern).
- [ ] API: the engine's commands from a script (JavaScript in the page console first; a documented command list), so repeated work can be automated.
- [ ] Offline stays as it is today; the cloud is optional.

- [ ] UI text in both languages (ticket 39: keys in `en.ts` and `vi.ts`, its rules and glossary; a new term goes into the glossary's "Terms added" table with its source). Touch, Pencil and keyboard (tickets 06, 23; the draft buttons of 43). Every drag has a NumberField.
- [ ] A change of the project file goes with a new file version, a migration and fixture tests (only if the ticket saves something new).
- [ ] Tests (engine, UI) and browser checks; README section with what was chosen and measured. Tick boxes only when met; say plainly what is not.
