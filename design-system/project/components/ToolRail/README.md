# ToolRail

The vertical tool bar at the left edge of the 2D window; one tool is active at a time.

- Compact: 40 px wide, icon only, the name and shortcut in a Tooltip.
- Touch: 64 px wide, icon and label. On iPad, keep it at the left so the hand that holds the Pencil does not cover it.
- A label takes two short lines at most, balanced and broken between words, never inside one: "Đường / nội vi", not "Đường nội / vi".
- The active tool uses `surface-selected` with the icon in `accent-ink`.
- Group tools with a separator: drawing tools, then sewing tools, then simulation tools.
- Every tool has a single-key shortcut, shown in its tooltip.
