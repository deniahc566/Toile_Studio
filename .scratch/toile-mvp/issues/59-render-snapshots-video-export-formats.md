# 59: Better render, snapshots, 360° video, Salon, more export formats

**What to build:** Presentation (gap list, item 10). The user asked for the whole gap list to be ticketed and queued (2026-12-17; `.scratch/toile-mvp/gap-list.md`).

**Blocked by:** See the queue in HANDOFF.md.

**Status:** replaced by v2 ticket 10 (`.scratch/toile-v2/issues/`, 2026-12-20). Read this ticket for its research; build the v2 ticket.

- [ ] Render: soft shadows (shadow map or SSAO: say which), a nicer light setup and fabric shading (sheen for satin, roughness), on WebGPU and WebGL2; the working view keeps its neutral gray (design system: Studio).
- [ ] Snapshot: save a PNG of the 3D view at a chosen size, without the UI; a 360° turntable as a video (WebM/MP4 where the browser can encode; Safari 17.5: say what works) or an image sequence.
- [ ] The Salon backdrop of the design system (a toile wall) as an option of the 3D view.
- [ ] Export OBJ (with MTL) and, if cheap, FBX or USDZ (iPad Quick Look); say which and why.

- [ ] UI text in both languages (ticket 39: keys in `en.ts` and `vi.ts`, its rules and glossary; a new term goes into the glossary's "Terms added" table with its source). Touch, Pencil and keyboard (tickets 06, 23; the draft buttons of 43). Every drag has a NumberField.
- [ ] A change of the project file goes with a new file version, a migration and fixture tests (only if the ticket saves something new).
- [ ] Tests (engine, UI) and browser checks; README section with what was chosen and measured. Tick boxes only when met; say plainly what is not.
