# 03: The new home and editor (the Canva layout)

**What to build:** The app opens on a home screen with the templates (cards with a 3D picture) and the recent projects. A template card starts a design. The editor has the v2 layout:
- the library on the left: Templates, Details, Fabrics, Prints, Model, Uploads (empty tabs say what comes later);
- the 3D view in the centre, with a 3D | Pattern switch (and a split on wide screens);
- a toolbar on top that shows the options of the selected part (for now: the design's options);
- the strip of designs at the bottom (one design until ticket 12);
- Export at the top right.

The MVP's panels and menus move to Advanced (ticket 15). Vietnamese is the default language. Use `@toile/ui` and the Toile de Jouy design system. Start from the layout of MVP ticket 62 (the UI/UX pass for the iPad) and its rules; the language catalogs of MVP 39 (`app/src/i18n/`). The first start is in Vietnamese (v2 decision).

**Blocked by:** 01 for the template cards (the layout can start before; use the sample bodice until 01 is merged)

**Status:** ready-for-agent

- [ ] Home: the template cards and the recent projects (from the MVP's project store); a card makes a new design in a new project; Ecru and Nocturne; iPad portrait and landscape, and 1280 × 800.
- [ ] Editor: the library, the 3D view with the 3D | Pattern switch, the top toolbar with the design's options, the strip, and Export (with the formats that exist; the others are not shown).
- [ ] All text is in the catalogs (Vietnamese and English), written by the rules of MVP 39 and ASD-STE100.
- [ ] Touch, pen and mouse follow the MVP's input rules; keyboard access and axe pass in both themes.
- [ ] Browser checks: from home to a T-shirt on the avatar to export, in Vietnamese and in English.
