# ToolRail

The vertical tool bar at the left edge of the 2D window; one tool is active at a time.

- Compact: 40 px wide, icon only, the name and shortcut in a Tooltip.
- Touch: 64 px wide, icon and label. On iPad, keep it at the left so the hand that holds the Pencil does not cover it.
- A label takes two short lines at most, balanced and broken between words, never inside one: "Đường / nội vi", not "Đường nội / vi".
- The active tool uses `surface-selected` with the icon in `accent-ink`.
- Group tools with a separator: drawing tools, then sewing tools, then simulation tools.
- Every tool has a single-key shortcut, shown in its tooltip.
- The library of the design editor (v2, ticket 03) is the same bar with `labels="always"`: the label shows at both densities, the bar is 80 px wide (the touch width plus `space-4`) and a target is 60 px high. With `toggle`, a tap on the active item clears the choice (the panel closes). Its items keep the arrow keys and `aria-checked` (a radio group).
