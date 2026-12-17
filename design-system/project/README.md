Toile is a 3D garment design tool for pattern makers and designers in garment factories and small brands. People draft a pattern in 2D, sew the pieces, and drape them on an avatar in 3D, in a browser or on an iPad.

The name is the look. *Toile de Jouy* is the printed cotton of Jouy-en-Josas (from 1760): a copper engraving, one ink, on unbleached cotton, with scenes among flowers. Toile's interface is printed the same way: one ink on one paper. Its scenes are of the atelier: the dress form, the shears, the spool, the thimble and the tape measure, among roses. In the same years Diderot's *Encyclopédie* printed its plates of the tailor's workshop (*Tailleur d'habits*); they are the models for the motifs.

## Principles

1. **One ink on one paper.** Each theme has one ground and one ink, and every neutral is a tint of that ink: lines, muted text, grids, hatching. **Ecru** prints indigo on a cotton that is nearly white. **Nocturne** prints ecru on indigo, like a discharge print.
2. **Art at the margins, precision on the cutting table.** Motifs, the toile repeat, rules and plates are for brand surfaces only: the splash, empty states, onboarding, the export flow, the tech pack cover and the Salon backdrop. The pattern canvas, the 3D view, the inspector, menus and the tool rail stay plain and high in contrast.
3. **Fabric color is the truth.** The 3D ground is neutral gray (`viewport-top` to `viewport-bottom`) in every theme, and swatches sit in a `line-strong` ring, never on a hue. The Salon backdrop changes the wall, never the light on the garment.
4. **The ink acts, gilt points.** The primary action is a solid block of the ink (`accent-fill`). Gilt (`selection-line`, `selection-wash`, `focus-ring`, `viewport-selection`) marks what you work on: the selection and the keyboard focus. Do not use gilt for decoration.
5. **The grain has colors.** Warp is `axis-warp` (woad), weft is `axis-weft` (rust), bias is `axis-bias` (aubergine), everywhere: grainline, gizmo, inspector dots, directional maps. Nothing else uses these three colors.
6. **Write like a manual.** All text follows ASD-STE100 (see the Writing section). Short sentences, one instruction each, industry terms.
7. **Every drag has a number.** Anything the person drags on a canvas also has a NumberField in the inspector.

## Content fundamentals

- English only, US spelling everywhere: color, gray, center, meter.
- Sentence case for every label, title and menu item. No exclamation marks. No emoji.
- Address the person as "you" only in help text; labels and buttons are commands ("Sew edges").
- Numbers always carry units and use the `data` style: `412.5 mm`, `62 N/m`, `180 g/m²`, `+1.2 %`.
- Use industry terms (grainline, notch, seam allowance, dart, POM). Do not use other tools' private names: say "Mesh edge length", not "Particle distance".
- Real copy: "Sew edges" · "Use a value from 2 to 40 mm." · "The lengths of seam S2 are not equal. Difference: 3.4 mm." · "Delete the piece" · empty state: "No pieces. Draw a piece with the Draw piece tool (P)."

## Visual foundations

### Color
- Primitives are named for the inks of a print works: `ecru` (the paper), `indigo` (the ink, from a light tint at 100 to the full ink at 900), `nuit` (the indigo ground of Nocturne), `gilt`, `madder`, `vermilion`, `ochre`, `verdigris`, `woad`, `rust` and `aubergine`. **Semantic** tokens (`surface-*`, `ink`, `accent-*`, `status-*`, `line*`, `focus-ring`) are what components use. **Domain** tokens (`axis-*`, `canvas-*`, `seam-*`, `selection-*`, `viewport-*`, `map-*`, `salon-*`, `ornament-*`, `hatch-line`) carry garment and print meaning. Components never use primitives directly.
- One colorway, Indigo, in two themes. **Ecru** (light) is the default. **Nocturne** (dark) is for dark rooms; the app also follows the system setting when the person picks "Match system". Both are complete; check every change in both. Later colorways (Madder, Verdure, Aubergine) change the ink and keep every token name.
- Grounds, from back to front: `surface-app` → `surface-panel` → `surface-raised`. Controls rest on `surface-control` and hover on `surface-control-hover`. The selected segment and the active tool use `surface-selected`, a light tint of the ink, with `ink` text only.
- Text: `ink` on every surface; `ink-muted` for secondary text on `surface-app`, `surface-panel`, `surface-raised` and `surface-control`. Text on `accent-fill` is `on-accent` (the paper shows through the ink); on `status-danger` it is `on-danger`.
- Status: `status-danger` (vermilion), `status-warning` (ochre), `status-success` (verdigris) always come with an icon or a word. Danger and success are never a red and green pair.
- Maps: `map-0` to `map-4` are an ink ramp: ecru, ochre, madder, aubergine, indigo. Lightness falls at every stop, so the map reads in gray and for people with color vision deficiency. Low strain is bare paper; high strain is dense ink. Never a rainbow. Fit check uses hatching (see MapLegend).
- Brand: `brand-indigo`, `brand-madder`, `brand-ecru`, `brand-gilt` are for the cover, the splash, the app icon and the landing page. Madder never appears in the working UI, so it never meets `status-danger`.
- Ornament: `ornament-ink` draws motifs, rules and plates (3:1 on every ground); `ornament-tint` prints the faint toile repeat; `hatch-line` draws hatching.
- Wide gamut: the product stylesheet adds Display P3 values for screens that support them (iPad, Mac). The values on this page are the sRGB versions.

### Type
- IBM Plex Sans for the interface, IBM Plex Mono for every number (tabular figures, slashed zero).
- Fraunces, a soft display serif (OFL), for the voice of the brand: `brand` (56/56) for the splash and the landing page, `display` (32/36) for empty states, `title` (20/26) for dialog and page titles. Never Fraunces in panels, labels, menus or numbers.
- Compact density uses `body` (13/18) and `label` (12/16). Touch density uses `body-touch` (15/20) and `data-touch`. `heading` (15/20, Plex Sans 600) is for panel headers.
- The app ships all three families as files, so it works offline.

### Engraving
- The grammar of a copper plate: lines, not fills. Outlines, then details, then hatching for shade. Light comes from the upper left, so hatching sits on the right and underneath.
- **Hatching** (`stroke-hatch` 1 px every `size-hatch-gap` 5 px, at 45°, in `hatch-line`) means "not available" on disabled controls, "working" when it moves on a loading area, and "tight" in the fit map.
- **Rule**: two hairlines and a lozenge. **Plate**: a double rule around a plain ground; text on a brand surface always sits on a plate, never on the repeat.
- **Motifs**: the mark, a dress form, shears, a spool, a thimble, a tape measure, a rose sprig. See the Ornament section and the Brand cards.

### Spacing, size and density
- Spacing is on a 4 px grid: `space-1` (4) to `space-12` (48).
- Two densities. **Compact** (mouse, trackpad): controls `size-control-compact` (28 px), icons 16 px. **Touch** (finger): controls `size-control-touch` (44 px), icons 24 px, tool rail with labels. `(pointer: coarse)` selects touch; `data-density` overrides it.
- No touch target is smaller than `size-hit-min` (44 px) at touch density, and two targets are 8 px apart (see Density). The color swatches are 44 px at touch density.

### Shape, borders and depth
- Corners: `radius-sm` (4) on controls, `radius-md` (6) on panels, menus and dialogs, `radius-xs` (2) on badges and handles. Plates and the cover blocks are square, like a printed plate.
- Panels separate with 1 px `line`, not shadows. Only menus, popovers, tooltips, toasts and dialogs use `shadow-pop`, an indigo shadow.
- Field borders that identify a control use `line-strong` (3:1 on every surface).

### States
- Hover: one step darker or lighter fill (`surface-control` → `surface-control-hover`).
- Focus: a 2 px solid `focus-ring` (gilt) with a 2 px offset, on every focusable element, in both themes. It meets 3:1 on every surface.
- Selected: `selection-wash` fill with a 1 px `selection-line` ring in lists; `selection-line` at `stroke-selection` on the canvas.
- Disabled: `ink-muted` text on `surface-control` with hatching, no hover. Tell the person why in a tooltip. An icon button (the header, pane toolbars) that is disabled shows only its icon, in `ink-muted` at half strength, with no fill and no hatching: a block of hatching next to the menus is heavier than the commands that work. Keep the hatching for disabled controls with text.
- Loading: hatching that moves (`.tl-loading`), with a name for screen readers. It stands still with reduced motion.
- Invalid: `status-danger` border and one STE sentence under the field that gives the valid value.

### Motion
- Almost none: the fabric is what moves. `duration-fast` (120 ms) for hover, press and selection; `duration-base` (200 ms) for panels and dialogs; `easing-standard` for hover, selection and panels, `easing-out` for a press and for what opens from a trigger (below). No bounce, no spring.
- Press: a control answers at pointer down, within 100 ms, because a finger has no hover. Buttons, segments, tools and swatches shrink to 0.97 (`duration-fast`, `easing-out`; one rule, `transform: var(--tl-press)`); menu items and list rows take the pressed fill (`surface-control-hover`).
- Menus, popovers and tooltips open from their trigger (`transform-origin` at the trigger): from 0.96 and transparent, in `duration-fast` with `easing-out` (a strong ease-out: the first frames move most). They close faster than they open: `duration-exit` (80 ms). The inspector sheet slides in with `easing-out`.
- One exception: on the splash the mark draws itself like an engraving (1.6 s, once).
- With `prefers-reduced-motion`, remove all UI transitions and show the mark at once; a press darkens the fill instead of a change of size (`--tl-press: none` and `--tl-press-filter`). The simulation still runs.

### Layout
- The window: the header at the top, tool rail at the left, the 2D pattern canvas and the 3D viewport side by side (tabs in portrait), the inspector at the right, the 24 px status bar at the bottom.
- The header is one row in every window size: the menus, Undo and Redo, the project name (it gets the room that is left) and a Settings button (gear) at the right. Theme, language, density and the storage state are in the Settings popover, not in the header.
- The 2D canvas is drafting paper: `canvas-bg` with a `canvas-grid` of 10 mm and a `canvas-grid-major` of 100 mm, outlines in the full ink.
- On iPad in landscape, keep 2D and 3D side by side. In portrait, switch with a SegmentedControl. Support Split View and Stage Manager: any window width from 320 px works.
- The inspector is a column in a window of 1200 px or more; the person can hide it (a header button and ⌥⌘I). Under 1200 px it is a sheet over the panes at the right edge, closed until the person opens it, so the 2D and 3D panes keep their width. The 2D/3D split and the inspector's state are kept on the device.
- Zoom to fit leaves 16 px around the pattern: the pattern fills the pane.

## Iconography

- General icons come from Lucide (ISC license): 24 px grid, 1.5 px stroke, round caps and joins.
- Garment tool icons (draw, internal line, dart, pleat, notch, sew, fold line, grainline, seam allowance, drape, measure) are Toile's own, drawn on the same grid. See the ToolIcons card.
- Icons use `currentColor`. Size is `size-icon-compact` (16) or `size-icon-touch` (24). No emoji, no filled icons, no color icons except status icons.
- Motifs are not icons. Never use a motif in a button or at icon size.
- Every icon-only button has an `aria-label` and a tooltip with its name and shortcut.

## Accessibility

- WCAG 2.2 AA for all interface chrome, in both themes. Text pairs are 4.5:1 or more; marks, borders, focus rings and ornament lines are 3:1 or more.
- The canvases cannot meet every criterion, so: every drag has a NumberField, every command is in the menu bar with a shortcut, and the focus ring is always visible.
- Color never carries meaning alone: seams have tags (S1, S2), status has icons and words, the grainline has its arrow, fit check uses hatching and lightness.
- Motifs are decoration unless they carry meaning; then they have a name (`label`).

## Source of truth

The tokens on this page are generated. The source is `tokens/toile.tokens.json` (W3C DTCG format), built by `scripts/build_tokens.py` into this page's tokens, the product stylesheet with Display P3, and Rust constants for the wgpu renderer. The motifs come from `design-system/motifs/motifs.py`. A change made on this page is a proposal until it is in the source. See the Token pipeline and Ornament sections.
