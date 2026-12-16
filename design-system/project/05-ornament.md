# Ornament

How Toile uses the engraving: where art may appear, how it is drawn, and how to add to it.

## Where art may appear

| Surface | Art | Plain |
|---|---|---|
| Splash, launch image, app icon | The mark, drawn by the engraving animation; the name in `brand` | |
| Empty states (no pieces, no fabric, no avatar, no projects) | A plate on the toile repeat, one motif, `display` title | |
| Onboarding and the About dialog | Motifs, rules, plates | |
| Export flow (tech pack, pattern files) | A rule under the dialog title; the tech pack cover with the mark | The export settings themselves |
| 3D view, presentation | The Salon backdrop (a toile wall) | Studio: the neutral ground for all fit and color work |
| Pattern canvas, inspector, tool rail, menus, status bar, toasts | | Always plain |

If a surface is not in this table, it is plain.

## How the engraving is drawn

- One ink per motif: `ornament-ink` (on the theme's ground) or `ornament-tint` (the faint repeat). Never two inks in one motif, never a fill except the ink of a small detail.
- Line weights at the motif's own scale: outlines 1.1 to 1.4, details 0.6, hatching 0.4 to 0.5 at a pitch of 1.5 to 2.4.
- Light comes from the upper left. Hatching shades the right side and the underside; dense shade gets a second, crossing set of lines.
- Contour lines (princess seams on the dress form, the bevel of a blade, the thread on a spool) show the form before any hatching does.
- Keep the motif's subject in the atelier or the garden of the toile: tools of the trade, the dress form, cloth, roses, leaves and sprays. No people's faces, no text inside a motif.

## The toile repeat

- A tile of 240 units: a rose sprig, shears, a spool with its needle, a thimble and a tape measure, with small sprays and dots between them. Motifs near an edge continue on the opposite edge, so the tile repeats without a seam.
- Behind an empty state it is `ornament-tint` at 70 % opacity; on the Salon wall it is `salon-ink` on `salon-ground`. Text never sits on the repeat: use a plate.
- In panes narrower than 320 px, show the plate without the repeat.

## Status of the art

The motifs on this page are a first set drawn for the system. The full toile, with atelier scenes (the cutter at the table, the fitting, the bolts of cloth), will be redrawn from the *Tailleur d'habits* plates of the *Encyclopédie* (public domain) or by an illustrator. It will keep the motif names, the tokens and the rules of this section.

## Add a motif

1. Draw it in `design-system/motifs/motifs.py` as a function that returns `svg(viewBox, body, title)`. Use `stroke`, `hatch` and `leaf`; give every clip path an id from `uid()`.
2. Add it to `MOTIFS`.
3. Run `python3 design-system/motifs/motifs.py <dir> --ts ui/src/lib/motifs/motifs.ts`, then `python3 design-system/motifs/cards.py`.
4. Look at it at 48 px and at 160 px, on Ecru and on Nocturne.
