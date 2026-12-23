# 03: The new home and editor (the Canva layout)

**What to build:** The app opens on a home screen with the templates (cards with a 3D picture) and the recent projects. A template card starts a design. The editor has the v2 layout:
- the library on the left: Templates, Details, Fabrics, Prints, Model, Uploads (empty tabs say what comes later);
- the 3D view in the centre, with a 3D | Pattern switch (and a split on wide screens);
- a toolbar on top that shows the options of the selected part (for now: the design's options);
- the strip of designs at the bottom (one design until ticket 12);
- Export at the top right.

The MVP's panels and menus move to Advanced (ticket 15). Vietnamese is the default language. Use `@toile/ui` and the Toile de Jouy design system. Start from the layout of MVP ticket 62 (the UI/UX pass for the iPad) and its rules; the language catalogs of MVP 39 (`app/src/i18n/`). The first start is in Vietnamese (v2 decision).

**Blocked by:** 01 for the template cards (the layout can start before; use the sample bodice until 01 is merged)

**Status:** done

- [x] Home: the template cards and the recent projects (from the MVP's project store); a card makes a new design in a new project; Ecru and Nocturne; iPad portrait and landscape, and 1280 × 800.
- [x] Editor: the library, the 3D view with the 3D | Pattern switch, the top toolbar with the design's options, the strip, and Export (with the formats that exist; the others are not shown).
- [x] All text is in the catalogs (Vietnamese and English), written by the rules of MVP 39 and ASD-STE100.
- [x] Touch, pen and mouse follow the MVP's input rules; keyboard access and axe pass in both themes.
- [x] Browser checks: from home to a garment on the avatar to export, in Vietnamese and in English. (Met by the checks of later tickets: the T-shirt's card and its live cloth in 04 and 05, the shirt from its card to a PDF in English and the skirt in Vietnamese in 13.)

## Result

Branch `worktree-agent-a0a0d2d9b62bbb453`, on the previous agent's `wip/v2-03` (merged in, then checked: it needed one fix to a test and the docs).

**Met (1 to 4).**
- **Home** (`app/src/home/`): "Start a design" with the template cards (a flat picture each), "Recent projects" (the last 8 of the project store; All projects opens the Open project dialog). A card makes a new project and opens the design editor. Ecru and Nocturne; 1024 × 1366, 1366 × 1024 and 1280 × 800.
- **Editor** (`app/src/studio/`): the library (Templates, Details, Fabrics, Prints, Avatar, Uploads: Details, Fabrics, Prints and Uploads say what comes later), the 3D view with 3D | Pattern (and Both, side by side from 1200 px), the top toolbar (the options of the selection: now the design's fabric, or a selected piece's), the strip (one design), Export (the project file and the 3D model with or without the avatar; no format that does not exist is listed).
- **Text:** all in the catalogs (`en.ts`, `vi.ts`; both typed, tests pass). Vietnamese is the first-start language. The new terms are in the glossary (`01-writing.md` and MVP 39, "Terms added for v2 ticket 03"; no source checked, the user should review them).
- **Input and a11y:** the panes are the MVP's panes with their input policy. The checks cover a touch tap and a mouse and keyboard flow (Enter on a card, Esc clears the selection; the library bar is the MVP's ToolRail with its arrow keys); axe on each screen in both themes; touch targets 44 px and 8 px apart; no clipped text. A pen drag in the design editor has no check of its own (the panes are the same as in Advanced, whose pen checks still pass).

**Not met (box 5): from home to a T-shirt on the avatar to export.** The T-shirt does not exist until ticket 01 merges. The checks go from home to the *sample bodice* on the avatar to export, in Vietnamese (touch) and English (mouse and keyboard).

**What the merge with 01 must do (a small change):**
1. `app/src/home/templates.ts`: remove `soon: true` from the `tshirt` card; add a `newFromTemplate(id)` to `TemplateHost` (01's File > New from template) and a `case 'tshirt'` in `startTemplate`. The card list, the home screen and the Templates tab need nothing else. Decide if the Sample bodice card stays (it is a way to try the app) or goes.
2. `app/src/studio/options.ts`: the design's options are the project's fabric now (`studioSubject`); add the template's options (size, fit, lengths) from 01's design store in the same `ToolbarOption` shapes (`toolbar.ts`).
3. `app/src/studio/DesignStrip.svelte`: the strip gets its one design from the project; ticket 12 makes it a list.
4. `app/scripts/browser-test-home.mjs` and `app/src/tests/home.test.ts`: the T-shirt card is "Sắp có" and disabled in the Vietnamese check; change those lines, and run the flow with the T-shirt card to export (box 5).
5. `Studio.svelte` shows the 2D pane with Select only; 01's pieces come from the recipe, so Delete is off in the design editor (App.svelte `studioKeydown`).

**Notes.**
- The export check read the file name from Chromium's suggested name, which is `download` on this machine (names are not UTF-8): it now reads the link's `download` attribute (`browser-test-home.mjs`).
- Decision for the user: the first start is Vietnamese whatever the browser's language; a saved choice wins.
- The tab is called Avatar (Manơcanh); the brief says Model. Gender and more body parameters belong to ticket 02.

**Commands (all on this branch):** `npm ci`; `npm run build:deps`; svelte-check of `@toile/ui` and `@toile/app`: 0 errors, 0 warnings; vitest: ui 13 files / 63 tests, app 53 files / 434 tests, all pass; `npm run build -w @toile/app`; browser (`ONLY=`): "ticket 03" 5 passed; "ticket 62" 8 passed; "ticket 39" 5 passed; "install as an app", "service worker", "persistent storage" (4 checks) passed. The full browser test was not run (main runs it at the merge). No Rust was changed.
