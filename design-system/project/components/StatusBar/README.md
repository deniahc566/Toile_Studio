# StatusBar

The 24 px bar at the bottom of the window that shows the simulation state and counts.

- States: Drape active (`accent-ink` dot), Drape settled (`status-success` dot), Drape paused (`ink-muted` dot), Drape stopped (`status-danger` dot, with the reason). The words always show next to the dot.
- STE: state names are adjectives or past participles, not -ing forms ("Drape active", not "Simulating").
- Numbers use `data` with tabular figures so they do not move, and the language's number format: a decimal comma in Vietnamese, and a narrow space between groups of three digits in both languages ("1 509 vertices", "1 509 đỉnh").
- Each item is one short phrase, parts joined by " · ": "Cloth active · 796 ms per frame · 1 509 vertices", "Vải đang mô phỏng · 796 ms mỗi khung · 1 509 đỉnh". A state after a noun is lowercase ("Vải đang mô phỏng", not "Vải Đang mô phỏng").
- The bar is one line: in a narrow window it scrolls sideways; an item never breaks over two lines.
- A button in the bar (Stop pen mode) is 24 px high, but its target is `--tl-hit` (44 px at touch density).
- A state that changes its words keeps the width of its longest words (`tl-steady`), so the items after it do not move.
- When the fabric is settled, the app stops the solver and says "Paused to save battery".
