# Token pipeline

One source file feeds the web stylesheet and the Rust renderer, so the canvases and the chrome always agree.

## Files

| File | Role |
|---|---|
| `tokens/toile.tokens.json` | The source, in W3C DTCG format. Colors are OKLCH. People edit this file only. |
| `scripts/build_tokens.py` | Reads the source, resolves aliases, maps colors into sRGB and Display P3, checks contrast. |
| `build/toile.css` | Product stylesheet: CSS variables in sRGB plus a `@media (color-gamut: p3)` block. Type styles are `.tl-text-<name>`, so they cannot collide with app classes. |
| `build/tokens.rs` | Rust constants (linear sRGB, straight alpha) for wgpu: `dark::CANVAS_OUTLINE`, `shared::MAP_0` … |
| `build/contrast-report.md` | Every text and mark pair, per theme. The build fails if one pair is below its ratio. |
| this page's `tokens.json` and `tokens.css` | The same tokens in the list format this page reads. |
| `ui/src/lib/styles/components.css` | The component CSS (`tl-` classes). `npm run sync` in `ui/` copies it to this page's `components/bundle.css` and copies `build/toile.css` into the library. |

## Naming

- Source paths become names with `-`: `theme.dark.surface.panel` → `surface-panel`, `primitive.graphite.900` → `graphite-900`, `shared.map.2` → `map-2`.
- Three tiers: `primitive.*` (raw values), `theme.<dark|light>.*` (semantic and domain, same keys in each theme), `shared.*` (the same in every theme: viewport, maps, brand).
- A semantic token is an alias of a primitive where possible: `"{primitive.lime.400}"`.

## Change a token

1. Edit `tokens/toile.tokens.json`.
2. Run `python3 scripts/build_tokens.py`.
3. If the build fails, read `build/contrast-report.md` and fix the pair.
4. Run `npm run sync` in `ui/`, so the Svelte library gets the new tokens.
5. Commit the source and the build output together.

## Add a token

- Add it to both themes, or to `shared` if it never changes with the theme.
- Give it a `$description` that says where it is used and on which grounds it is legible.
- If it is text or a mark, add its pair to the checks in `build_tokens.py`.
