# ColorSwatch

Shows one fabric or trim color and selects it.

- The swatch color is product data, never a token. Its 1 px inner ring uses `line-strong` so light colors stay visible.
- Selected: a 2 px `selection-line` ring with a 2 px gap.
- Always give the color name and code in `aria-label` and in the inspector. Do not rely on the color alone.
- Do not place swatches on a tinted ground. They sit on `surface-panel` only.
