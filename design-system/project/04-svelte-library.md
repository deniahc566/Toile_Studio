# Svelte library

`@toile/ui` (folder `ui/`) builds these components for the product in Svelte 5. It uses the tokens and the `tl-` classes of this page, and Bits UI for the parts that need complex keyboard and screen reader behavior: menus, select, dialogs, tooltips, tabs, switches and the tool rail.

## Set up

```svelte
<script>
  import '@toile/ui/toile.css';
  import { ToileProvider } from '@toile/ui';
</script>

<ToileProvider theme="dark" density="auto">…</ToileProvider>
```

- Use one `ToileProvider` at the root. It puts `data-theme` and `data-density` on `<html>`, so menus and dialogs in a portal get the theme too.
- `density="auto"` gives touch density when the main pointer is a finger (iPad, phone) and compact density with a mouse or trackpad. People can choose either one.
- Load IBM Plex Sans 400, 500, 600 and IBM Plex Mono 400, 500 from the product's own server.
- Put controls on `surface-panel` or `surface-raised`, never on `surface-app`: in the light theme `surface-control` is the same color as `surface-app`.

## Components on this page and in the library

| On this page | In `@toile/ui` |
|---|---|
| Button | `Button`, `IconButton` (icon only, with tooltip and shortcut) |
| SegmentedControl | `SegmentedControl` (always one choice) |
| Toggle | `Toggle` |
| NumberField | `NumberField`: expressions (`400+12`), length units (`16in` → mm), arrow keys, scrub on the label, Enter, Escape |
| TextField, Select, Slider, ColorSwatch | `TextField`, `Select`, `Slider`, `ColorSwatch` |
| Tabs, ToolRail | `Tabs`, `ToolRail` (single-key shortcuts, labels in touch density) |
| Menu | `Menu`, `MenuItem`, `MenuGroup`, `MenuSeparator`, `ContextMenu` (right click, long press 500 ms, Shift + F10) |
| TreeList | `TreeList` (multi-select, tree keys) |
| InspectorSection | `Inspector`, `InspectorSection`, `Prop` (the row label names the field) |
| Tooltip, Dialog | `Tooltip`, `Dialog`, `ConfirmDialog` |
| Toast, Badge, StatusBar, MapLegend | `toast()` with `Toaster`, `Badge`, `StatusBar`, `MapLegend` |
| ToolIcons | `ToolIcon` and one component for each tool icon: `SelectIcon`, `DartIcon`, `SewIcon` … |
| PatternCanvas, Viewport | Not components. The app draws the canvases in wgpu with the same tokens (`build/tokens.rs`). Give the canvas element the `tl-surface` class. |

## Rules the library keeps

- In an inspector pair (W and H), each field has an axis dot and an `aria-label`; the unit is in the row label: "Size (mm)".
- Danger messages stay until the person closes them and are read out at once. Other messages go after 5 seconds; hover and focus stop the countdown.
- A single-key tool shortcut does nothing in a text field, a menu or a dialog.
- Typed values keep the shown precision; only the arrow keys and the scrub move in steps.
