#!/usr/bin/env python3
"""Makes app/src/pattern-pdf/fonts/plex-sans-vi.ttf: the font that the pattern PDF embeds
(v2 ticket 09).

IBM Plex Sans Regular (SIL OFL 1.1, IBM Corp.), from @fontsource/ibm-plex-sans: the `latin` and
`vietnamese` files (woff2) merged and cut to the characters that the PDF can show (ASCII, Latin-1,
every Vietnamese letter with its tone marks, a few signs), as a plain TrueType file without
hinting or layout tables (the PDF writer does no shaping: it writes the glyph of each NFC
character). Run it again only to change the characters:

    pip install fonttools brotli
    python3 scripts/build-pattern-font.py
"""
import pathlib
import tempfile

from fontTools import merge, subset
from fontTools.ttLib import TTFont

root = pathlib.Path(__file__).resolve().parent.parent
files = root / "node_modules/@fontsource/ibm-plex-sans/files"
out = root / "app/src/pattern-pdf/fonts/plex-sans-vi.ttf"

RANGES = [
    (0x20, 0x7E), (0xA0, 0xFF), (0x102, 0x103), (0x110, 0x111), (0x128, 0x129), (0x168, 0x169),
    (0x1A0, 0x1A1), (0x1AF, 0x1B0), (0x300, 0x301), (0x303, 0x303), (0x309, 0x309), (0x323, 0x323),
    (0x1EA0, 0x1EF9), (0x2013, 0x2014), (0x2018, 0x2019), (0x201C, 0x201D), (0x2022, 0x2022),
    (0x2026, 0x2026), (0x2191, 0x2191), (0x2193, 0x2193), (0x20AB, 0x20AB), (0x2212, 0x2212),
]
unicodes = [cp for low, high in RANGES for cp in range(low, high + 1)]

with tempfile.TemporaryDirectory() as tmp:
    parts = []
    for name in ("latin", "vietnamese"):
        font = TTFont(files / f"ibm-plex-sans-{name}-400-normal.woff2")
        font.flavor = None
        path = pathlib.Path(tmp) / f"{name}.ttf"
        font.save(path)
        parts.append(str(path))
    merged = merge.Merger().merge(parts)
    options = subset.Options()
    options.layout_features = []
    options.hinting = False
    options.notdef_outline = True
    options.drop_tables += ["GPOS", "GSUB", "GDEF", "gasp", "OS/2", "cvt ", "fpgm", "prep"]
    options.name_IDs = [0, 1, 2, 4, 6]
    subsetter = subset.Subsetter(options)
    subsetter.populate(unicodes=unicodes)
    subsetter.subset(merged)
    merged.save(out)

font = TTFont(out)
cmap = font.getBestCmap()
print(f"{out.relative_to(root)}: {out.stat().st_size} bytes, {len(font.getGlyphOrder())} glyphs, {len(cmap)} characters")
