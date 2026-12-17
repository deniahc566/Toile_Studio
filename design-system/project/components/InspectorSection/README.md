# InspectorSection

A collapsible group of property rows in the right-hand inspector.

- The inspector is 280 px wide (compact) or 304 px (touch). In a window under 1200 px it is a sheet over the panes (`Inspector` `sheet`), with `shadow-pop`.

- Each row is a PropertyRow (`tl-prop`): label at the left in `ink-muted`, control at the right.
- The rows of a section share one label column, as wide as the longest label and at most 45 % of the section. A longer label goes on two lines, broken between words (in Vietnamese a word is a syllable). Never cut a label with an ellipsis. In an inspector under 260 px the label goes above its field.
- Values with warp and weft use a pair (`tl-prop__pair`) with axis dots, warp first.
- Use real units on every value (N/m, g/m², mm). Do not use unitless 0–100 scales.
- Name values with industry terms, not other tools' terms: "Mesh edge length", not "Particle distance".
- The buttons of a section are a `tl-section__actions` row: 8 px apart (`--tl-gap-target`), the delete (`tl-btn--quiet-danger`) at the end.
- Sections remember their open state per user.
