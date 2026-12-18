# @toile/ui

Toile interface components for Svelte 5. The components use the Toile design system tokens and the `tl-` component CSS, and Bits UI for menus, select, dialogs, tooltips, tabs, switches and toolbars.

## Use it

```sh
npm install @toile/ui   # peer: svelte ^5.33
```

```svelte
<script>
  import '@toile/ui/toile.css';          // tokens + components, once at the root
  import { ToileProvider, Button, toast } from '@toile/ui';
</script>

<ToileProvider theme="light" density="auto">
  <Button variant="primary" onclick={() => toast('Toile saved the pattern as tee-v3.dxf.', { tone: 'success' })}>
    Save pattern
  </Button>
</ToileProvider>
```

- Put one `ToileProvider` at the root. It sets `data-theme` and `data-density` on `<html>`, so menus and dialogs that open in a portal get them too. It also gives tooltips their timing and shows the messages from `toast()`.
- `density="auto"` uses touch density (44 pt controls, labels on the tool rail) when the device has a coarse pointer (`(any-pointer: coarse)`: a touch screen, also an iPad with a trackpad) and compact density (28 px) otherwise. People can set `compact` or `touch`.
- Load IBM Plex Sans (400, 500, 600), IBM Plex Mono (400, 500) and Fraunces (variable: weight 400 to 500, optical size; the family name `Fraunces`, for the splash, empty states and dialog titles) from your own server, for example with `@fontsource/ibm-plex-sans`, `@fontsource/ibm-plex-mono` and `@fontsource-variable/fraunces` (the app's `src/fonts.css`). The library does not load fonts.
- Put controls on `surface-panel` or `surface-raised`. On `surface-app` the control fill is the same as the ground in the light theme.

## Components

| Group | Component | Notes |
|---|---|---|
| Root | `ToileProvider` | `theme` (`light`: Ecru, the default; `dark`: Nocturne), `density` (`auto`, `compact`, `touch`), both bindable. `getToileSettings()` reads them. |
| Actions | `Button` | `variant`: `default`, `primary`, `ghost`, `quiet-danger` (a delete in a panel), `danger` (the confirm of a dialog); `size`: `default`, `dense` (less space at the sides, the same height); `icon`; `pressed` for a toggle command; `tooltip` and `shortcut` for a tooltip with the key. |
| | `IconButton` | Icon only. `label` is the accessible name and the tooltip; `shortcut` is shown in the tooltip. `caption`: short words under the icon at touch density (a part of `label`). Disabled, it is the muted icon without hatching. |
| | `SegmentedControl` | Two to five choices. Always one choice; a click on the current choice does not clear it. |
| | `Toggle` | On/off setting with its label. |
| Inputs | `NumberField` | Measurements. Expressions (`400+12`), length units (`16in`, `41.2cm` into mm), arrow keys (Shift × 10, Alt × 0.1), Page Up/Down, scrub on the label, Enter applies, Escape puts back. `axis` colors the dot: warp, weft, bias. |
| | `TextField` | `label`, `help`, `error` (marks the field, with an icon). |
| | `Select` | One choice from a long list. An item's `group` puts it under a small heading ("My fabrics"); over 12 items a search field. `action` (`{ label, icon }`) opens the list from a button: a choice runs `onchange` ("Add fabric"). |
| | `Slider` | Native range input with the value shown in mono. Use `NumberField` for measurements. |
| | `ColorSwatch` | Fabric or colorway color; the name is the tooltip and the accessible name. |
| Navigation | `Tabs` | `items` and a `panel(value)` snippet. `showAll`: no tab list, every panel shows (the panels stay mounted). |
| | `ToolRail` | Vertical toolbar, one active tool, arrow keys between tools, single-key shortcuts (not in text fields or dialogs). Touch density shows labels. |
| | `Menu`, `MenuItem`, `MenuGroup`, `MenuSeparator` | Dropdown commands. `MenuItem` has `icon`, `shortcut` (a hint), `danger`, `onSelect`. |
| | `ContextMenu` | Right click, long press 500 ms (finger, Apple Pencil; the `longPress` attachment is the one path, Bits UI's 700 ms press is off), Shift + F10 or the Menu key. Use the same `MenuItem`s. `longPress={false}` for an area that sends its own `contextmenu` for a long press (a canvas). |
| | `TreeList` | Pieces, seams, layers. Multi-select (Shift, Cmd/Ctrl), WAI-ARIA tree keys. `selected` and `expanded` are bindable. |
| Containers | `Inspector`, `InspectorSection`, `Prop` | Property panel (`sheet`: over the panes in a narrow window; `open`). The rows of a section share one label column. A field in a `Prop` gets the row label as its name. In a `pair`, give each field an `axis` and an `aria-label`, and put the unit in the row label: "Size (mm)". |
| | `Tooltip` | The name and shortcut of a control, on hover, focus, and a long press on touch (that press does not press the control). |
| | `Popover` | A small panel from a button, not modal: Settings. |
| | `Dialog` | A task in a window: title, description, fields, `footer`. `class` gives the window a size of its own (a wider dialog with a guide). |
| | `ConfirmDialog` | A question before a command that deletes. The confirm label repeats the command ("Delete piece"), never "OK". |
| Feedback | `toast()`, `Toaster` | Messages at the top centre (`--tl-toaster-top`: under the app's header). Danger messages stay until closed and are read out at once. Hover or focus stops the countdown. |
| | `Badge` | `neutral`, `danger`, `warning`, `success`. Status tones always show an icon. |
| | `StatusBar` | Drape state (a live region) and counts in mono. |
| | `MapLegend` | `continuous` (the perceptual map scale with numbers) or `fit` (three levels told apart by hatching and lightness). A `continuous` legend with `bins` shows both (the fit map); a bin's `range` puts its values at the end of its row. |
| Icons | `ToolIcon`, `SelectIcon`, `DrawIcon`, `DartIcon`, `NotchIcon`, `SewIcon`, … | Garment tool icons on the Lucide grid. Use `@lucide/svelte` for the other icons. |
| Helpers | `longPress()`, `evaluate()`, `format()`, `formatCount()`, `roundTo()` | The long-press attachment (with `onpress`, it calls that and sends no `contextmenu`: the Tooltip), the number parsing that the components use, and a whole count with its groups of three digits. |
| | `isShortcutBlocked(target)` | True when a shortcut must do nothing: text field, menu, list box or dialog. The ToolRail uses it; use it for app shortcuts too. |

The `tl-surface` class turns off the browser's touch defaults (pan, double-tap zoom, overscroll, text selection, loupe, callout, tap highlight) on your 2D and 3D canvases.

Layout classes: `tl-pane-header` (a pane's header: `__title` with its `__short` form, `__grow`, `__group`; in a narrow header the captions and each `tl-btn__label` go, then the title; under `[data-layout="tabs"]` the short title goes), `tl-section__actions` (an inspector section's button row: 8 px apart, a `quiet-danger` button at the end), `tl-steady` (a label that keeps the width of its longest form: the others in `data-alt1` and `data-alt2`, hidden) and `tl-sr-only` (for screen readers only). A button in `tl-statusbar` has a `--tl-hit` target.

## Writing

All text follows ASD-STE100 (see the design system's Writing section). Labels are verb + noun in sentence case ("Sew edges"). Errors say what is wrong, then what to do. No "OK", "Yes", "Please".

## Work on it

```sh
npm install            # at the repo root: ui/ is an npm workspace (one root lockfile)
npm run dev            # gallery: every component in a Toile-like window (src/gallery)
npm test               # vitest + Testing Library (jsdom)
npm run check          # svelte-check, warnings fail
npm run build          # dist/ with svelte-package, then publint
```

## Where the styles come from

| File | Source |
|---|---|
| `src/lib/styles/tokens.css` | Generated. `python3 ../scripts/build_tokens.py` writes `../build/toile.css`; `npm run sync` copies it here. Type styles are `.tl-text-<name>`. |
| `src/lib/styles/components.css` | The source of the component CSS. `npm run sync` copies it to the design system (`../design-system/project/components/bundle.css`), so the design system previews and the library always agree. |

Do not edit `tokens.css` or the design system's `bundle.css` by hand.
