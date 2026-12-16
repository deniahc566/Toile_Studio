# StatusBar

The 24 px bar at the bottom of the window that shows the simulation state and counts.

- States: Drape active (`accent-ink` dot), Drape settled (`status-success` dot), Drape paused (`ink-muted` dot), Drape stopped (`status-danger` dot, with the reason). The words always show next to the dot.
- STE: state names are adjectives or past participles, not -ing forms ("Drape active", not "Simulating").
- Numbers use `data` with tabular figures so they do not move.
- When the fabric is settled, the app stops the solver and says "Paused to save battery".
