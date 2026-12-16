Toile is a 3D garment design tool for pattern makers and designers in garment factories and small brands. People draft a pattern in 2D, sew the pieces, and drape them on an avatar in 3D, in a browser or on an iPad. The interface is a precise instrument around one thing that must stay true: the color and shape of the fabric.

## Principles

1. **Fabric color is the truth.** Keep the chrome neutral. Never put a hue behind or around the fabric. The 3D ground is `viewport-top` to `viewport-bottom` in every theme.
2. **Lime means "this one".** `accent-fill` marks the one primary action; `selection-line` and `viewport-selection` mark what is selected. Do not use lime for decoration.
3. **The grain has colors.** Warp is `axis-warp`, weft is `axis-weft`, bias is `axis-bias`, everywhere: grainline, gizmo, inspector dots, directional maps. Do not use these three colors for anything else.
4. **Write like a manual.** All text follows ASD-STE100 (see the Writing section). Short sentences, one instruction each, industry terms.
5. **Every drag has a number.** Anything the person drags on a canvas also has a NumberField in the inspector.

## Content fundamentals

- English only, US spelling everywhere: color, gray, center, meter.
- Sentence case for every label, title and menu item. No exclamation marks. No emoji.
- Address the person as "you" only in help text; labels and buttons are commands ("Sew edges").
- Numbers always carry units and use the `data` style: `412.5 mm`, `62 N/m`, `180 g/m²`, `+1.2 %`.
- Use industry terms (grainline, notch, seam allowance, dart, POM). Do not use other tools' private names: say "Mesh edge length", not "Particle distance".
- Real copy: "Sew edges" · "Use a value from 2 to 40 mm." · "The lengths of seam S2 are not equal. Difference: 3.4 mm." · "Delete the piece".

## Visual foundations

### Color
- Tokens have three tiers. **Primitives** (`graphite-*`, `lime-*`, `cobalt-*` …) hold raw values. **Semantic** tokens (`surface-*`, `ink`, `accent-*`, `status-*`, `line*`, `focus-ring`) are what components use. **Domain** tokens (`axis-*`, `canvas-*`, `seam-*`, `selection-*`, `viewport-*`, `map-*`) carry garment meaning. Components never use primitives directly.
- Two themes. **Dark** is the default; **Light** is for bright rooms and iPads near windows. Both are complete; check a change in both.
- Grounds, from back to front: `surface-app` → `surface-panel` → `surface-raised`. Controls rest on `surface-control` and hover on `surface-control-hover`. Selected segments and the active tool use `surface-selected`, with `ink` text only.
- Text: `ink` on every surface; `ink-muted` for secondary text on `surface-app`, `surface-panel`, `surface-raised` and `surface-control`. Text on `accent-fill` is `on-accent`; on `status-danger` it is `on-danger`.
- Status: `status-danger`, `status-warning`, `status-success` always come with an icon or a word. Success is teal, so it never pairs with danger as red and green.
- Maps: `map-0` to `map-4` (inferno, 0.2 to 1.0), dark is low and bright is high. Never a rainbow.
- Brand: `brand-indigo`, `brand-selvedge`, `brand-ecru` are for the landing page, the splash screen and the app icon only. They never appear in the working UI.
- Wide gamut: the product stylesheet adds Display P3 values for screens that support them (iPad, Mac). The values on this page are the sRGB versions.

### Type
- IBM Plex Sans for the interface, IBM Plex Mono for every number (tabular figures, slashed zero). The app ships the fonts as files so it works offline.
- Compact density uses `body` (13/18) and `label` (12/16). Touch density uses `body-touch` (15/20) and `data-touch`.
- `heading` (15/20, 600) for panel headers, `title` (20/26) for dialogs, `display` (32/36) for empty states and splash only.

### Spacing, size and density
- Spacing is on a 4 px grid: `space-1` (4) to `space-12` (48).
- Two densities. **Compact** (mouse, trackpad): controls `size-control-compact` (28 px), icons 16 px. **Touch** (finger): controls `size-control-touch` (44 px), icons 24 px, tool rail with labels. `(pointer: coarse)` selects touch; `data-density` overrides it.
- No touch target is smaller than `size-hit-min` (44 px) at touch density.

### Shape, borders and depth
- Corners: `radius-sm` (4) on controls, `radius-md` (6) on panels, menus and dialogs, `radius-xs` (2) on badges and handles.
- Panels separate with 1 px `line`, not shadows. Only menus, popovers, tooltips, toasts and dialogs use `shadow-pop`.
- Field borders that identify a control use `line-strong` (3:1 on every surface).

### States
- Hover: one step lighter fill (`surface-control` → `surface-control-hover`).
- Focus: a 2 px solid `focus-ring` with a 2 px offset, on every focusable element, in both themes. It meets 3:1 on every surface.
- Selected: `selection-wash` fill with a 1 px `selection-line` ring in lists; `selection-line` at `stroke-selection` on the canvas.
- Disabled: `ink-muted` text on `surface-control`, no hover. Tell the person why in a tooltip.
- Invalid: `status-danger` border and one STE sentence under the field that gives the valid value.

### Motion
- Almost none: the fabric is what moves. `duration-fast` (120 ms) for hover, press and selection; `duration-base` (200 ms) for panels and dialogs; `easing-standard` for both. No bounce, no spring.
- With `prefers-reduced-motion`, remove all UI transitions. The simulation still runs.

### Layout
- The window: tool rail at the left, the 2D pattern canvas and the 3D viewport side by side (tabs in portrait), the inspector at the right, the 24 px status bar at the bottom.
- On iPad in landscape, keep 2D and 3D side by side. In portrait, switch with a SegmentedControl. Support Split View and Stage Manager: any window width from 320 px works.

## Iconography

- General icons come from Lucide (ISC license): 24 px grid, 1.5 px stroke, round caps and joins.
- Garment tool icons (draw, internal line, dart, pleat, notch, sew, fold line, grainline, seam allowance, drape, measure) are Toile's own, drawn on the same grid. See the ToolIcons card.
- Icons use `currentColor`. Size is `size-icon-compact` (16) or `size-icon-touch` (24). No emoji, no filled icons, no color icons except status icons.
- Every icon-only button has an `aria-label` and a tooltip with its name and shortcut.

## Accessibility

- WCAG 2.2 AA for all interface chrome, in both themes. Text pairs are 4.5:1 or more; marks, borders and focus rings are 3:1 or more.
- The canvases cannot meet every criterion, so: every drag has a NumberField, every command is in the menu bar with a shortcut, and the focus ring is always visible.
- Color never carries meaning alone: seams have tags (S1, S2), status has icons and words, fit check uses hatching and lightness.

## Source of truth

The tokens on this page are generated. The source is `tokens/toile.tokens.json` (W3C DTCG format), built by `scripts/build_tokens.py` into this page's tokens, the product stylesheet with Display P3, and Rust constants for the wgpu renderer. A change made on this page is a proposal until it is in the source. See the Token pipeline section.
