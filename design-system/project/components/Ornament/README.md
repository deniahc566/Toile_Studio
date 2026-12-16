# Ornament

The engraver's grammar, for brand surfaces: the rule, the plate and hatching.

- **Rule** (`<Rule />`): two hairlines and a lozenge in `ornament-ink`. It separates a title from text on the splash, empty states and the export flow. In panels, use a plain `line` divider.
- **Plate** (`.tl-plate`): a plain ground with a double engraved rule (1 px, a 3 px gap, 1 px). Text on a brand surface always sits on a plate, never on the repeat.
- **Hatching** (`.tl-hatch`, `--tl-hatch`): 45° lines of `stroke-hatch` (1 px) every `size-hatch-gap` (5 px) in `hatch-line`. It means "not available" on disabled controls, "working" when it moves (`.tl-loading`, still with reduced motion), and "tight" in the fit map. Do not use it as decoration.
- A loading area is a `progressbar` with a name ("Loading the avatar").
