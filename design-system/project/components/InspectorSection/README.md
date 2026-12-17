# InspectorSection

A collapsible group of property rows in the right-hand inspector.

- The inspector is 280 px wide (compact) or 304 px (touch). In a window under 1200 px it is a sheet over the panes (`Inspector` `sheet`), with `shadow-pop`.

- Each row is a PropertyRow (`tl-prop`): label at the left in `ink-muted`, control at the right.
- Values with warp and weft use a pair (`tl-prop__pair`) with axis dots, warp first.
- Use real units on every value (N/m, g/m², mm). Do not use unitless 0–100 scales.
- Name values with industry terms, not other tools' terms: "Mesh edge length", not "Particle distance".
- Sections remember their open state per user.
