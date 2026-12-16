# Motifs

The engraved pictures of the Toile repeat, one ink each: the mark, a dress form, shears, a spool, a thimble, a tape measure and a rose sprig, plus the rule.

- Render with `<Motif name="shears" />` from `@toile/ui`. The SVG draws in `currentColor`, which is `ornament-ink` by default, so it follows the theme.
- Give `label` only when the picture carries meaning (the mark on the About dialog). Without it the motif is decoration and is hidden from screen readers.
- Brand surfaces only: the splash, empty states, onboarding, the export flow, the tech pack cover. Never in the pattern canvas, the inspector, menus or the tool rail, and never at icon size: tools use the ToolIcons.
- Smallest size: 48 px high (the details close up below that). The mark: 64 px.
- Light comes from the upper left: hatching shades the right side and the underside. Keep this when you add a motif.
- Source: `design-system/motifs/motifs.py`. It writes the SVG files, the `@toile/ui` module and fixed-ink files for the Assets view. These are a first set; the full toile will be redrawn from the Encyclopédie plates (*Tailleur d'habits*, public domain) or by an illustrator, with the same names.
