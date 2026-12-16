"""Write the design-system preview cards that show the motifs (Brand group, Salon, Cover art).

Run: python3 design-system/motifs/cards.py
The cards inline the SVG, so the ink follows the theme (currentColor).
"""
import re, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import motifs as M  # noqa: E402

PROJECT = HERE.parent / "project" / "components"
FONTS = ('<link rel="preconnect" href="https://fonts.googleapis.com">\n'
         '<link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>\n'
         '<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Fraunces:opsz,wght@9..144,400;9..144,500'
         '&family=IBM+Plex+Mono:wght@400;500&family=IBM+Plex+Sans:wght@400;500;600&display=swap">')

_cache = {}
def raw(name):
    if name not in _cache:
        _cache[name] = M.MOTIFS[name]()
    return _cache[name]

def prep(name, uid, label=None, engrave=False):
    svg = raw(name).replace('"m-', f'"{uid}-').replace("#m-", f"#{uid}-")
    if label:
        svg = re.sub(r' role="img" aria-label="[^"]*"><title>[^<]*</title>', f' role="img" aria-label="{label}"><title>{label}</title>', svg, count=1)
    else:
        svg = re.sub(r' role="img" aria-label="[^"]*"><title>[^<]*</title>', ' aria-hidden="true" focusable="false">', svg, count=1)
    if engrave:
        svg = re.sub(r"<(path|ellipse|circle)\b(?![^>]*stroke-dasharray)", r'<\1 pathLength="1"', svg)
    return svg

def motif(name, uid, cls="", label=None, engrave=False, style=""):
    st = f' style="{style}"' if style else ""
    return f'<span class="tl-motif{" tl-engrave" if engrave else ""} {cls}"{st}>{prep(name, uid, label, engrave)}</span>'

def toile_bg(uid, cls="", size=240, salon=False):
    svg = prep("repeat", uid)
    view = re.search(r'viewBox="([^"]+)"', svg).group(1)
    body = svg[svg.index(">") + 1: svg.rindex("</svg>")]
    return (f'<span class="tl-toile{" tl-toile--salon" if salon else ""} {cls}"><svg aria-hidden="true" focusable="false" width="100%" height="100%" '
            f'fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"><defs><pattern id="{uid}-p" '
            f'width="{size}" height="{size}" patternUnits="userSpaceOnUse" viewBox="{view}">{body}</pattern></defs>'
            f'<rect width="100%" height="100%" stroke="none" fill="url(#{uid}-p)"/></svg></span>')

def page(marker, title, body, style=""):
    st = f"\n<style>\n{style}\n</style>" if style else ""
    return (f"{marker}\n<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<title>{title}</title>\n{FONTS}{st}\n</head>\n"
            f"<body>\n{body}\n</body>\n</html>\n")

def write(comp, text, readme=None):
    d = PROJECT / comp
    d.mkdir(parents=True, exist_ok=True)
    (d / "preview.html").write_text(text)
    if readme:
        (d / "README.md").write_text(readme)

# ------------------------------------------------------------------ Motifs

def card_motifs():
    names = [("mark", "Mark", "the dress form in a cartouche"), ("dress-form", "Dress form", ""), ("shears", "Shears", ""),
             ("spool", "Spool", "with thread and needle"), ("thimble", "Thimble", ""), ("tape-measure", "Tape measure", ""),
             ("rose-sprig", "Rose sprig", "")]
    cells = "".join(
        f'<figure class="cell">{motif(n, f"mo{i}", "art", label=lab)}<figcaption><span>{lab}</span><code>{n}</code></figcaption></figure>'
        for i, (n, lab, _) in enumerate(names))
    style = (".grid{display:grid;grid-template-columns:repeat(4,1fr);gap:var(--space-4);padding:var(--space-4)}"
             ".cell{margin:0;display:grid;grid-template-rows:140px auto;gap:var(--space-2);justify-items:center}"
             ".art{height:140px;width:100%}.art>svg{height:100%;width:100%}"
             "figcaption{display:grid;justify-items:center;font-size:12px;line-height:16px;color:var(--ink)}"
             "figcaption code{font-family:var(--font-mono);font-size:11px;color:var(--ink-muted)}"
             ".rule{grid-column:1/-1;padding:0 var(--space-8)}")
    body = (f'<div id="root" class="grid">{cells}<figure class="cell"><div class="art" style="display:grid;place-items:center">'
            f'{motif("rule", "mor", "tl-rule")}</div><figcaption><span>Rule</span><code>rule</code></figcaption></figure></div>')
    readme = """# Motifs

The engraved pictures of the Toile repeat, one ink each: the mark, a dress form, shears, a spool, a thimble, a tape measure and a rose sprig, plus the rule.

- Render with `<Motif name="shears" />` from `@toile/ui`. The SVG draws in `currentColor`, which is `ornament-ink` by default, so it follows the theme.
- Give `label` only when the picture carries meaning (the mark on the About dialog). Without it the motif is decoration and is hidden from screen readers.
- Brand surfaces only: the splash, empty states, onboarding, the export flow, the tech pack cover. Never in the pattern canvas, the inspector, menus or the tool rail, and never at icon size: tools use the ToolIcons.
- Smallest size: 48 px high (the details close up below that). The mark: 64 px.
- Light comes from the upper left: hatching shades the right side and the underside. Keep this when you add a motif.
- Source: `design-system/motifs/motifs.py`. It writes the SVG files, the `@toile/ui` module and fixed-ink files for the Assets view. These are a first set; the full toile will be redrawn from the Encyclopédie plates (*Tailleur d'habits*, public domain) or by an illustrator, with the same names.
"""
    write("Motifs", page('<!-- @dsCard group="Brand" height=420 subtitle="Engraved, one ink" -->', "Motifs", body, style), readme)

# ------------------------------------------------------------------ EmptyState

def card_empty():
    body = f'''<div id="root" style="height:380px">
  <section class="tl-empty" aria-labelledby="es-t" style="height:380px">
    {toile_bg("es-bg", "tl-empty__toile")}
    <div class="tl-plate tl-empty__plate">
      {motif("dress-form", "es-art", "tl-empty__art")}
      <h2 class="tl-empty__title" id="es-t">No pieces</h2>
      <p class="tl-empty__text">Draw a piece with the Draw piece tool (P), or open a pattern file.</p>
      <div class="tl-row tl-empty__actions"><button class="tl-btn tl-btn--primary">Draw piece</button><button class="tl-btn">Open file</button></div>
    </div>
  </section>
</div>'''
    readme = """# EmptyState

What a pane shows before it has content: "No pieces", "No fabric", "No avatar", "No projects".

- A plate (`.tl-plate`, a double engraved rule on `surface-panel`) on the toile repeat (`ornament-tint`). Text never sits on the repeat, so it keeps 4.5:1.
- Inside the plate: one motif that names the subject (dress form for pieces, spool for fabric, shears for cutting), a `display` title in Fraunces, one or two STE sentences in `ink-muted` that say how to start, and at most two buttons. The first is the primary action.
- The title is a noun phrase: "No pieces". The text gives the tool and its shortcut: "Draw a piece with the Draw piece tool (P)."
- Turn the repeat off (`toile={false}`) in panes narrower than 320 px. The plate stays.
- `<EmptyState title="No pieces" motif="dress-form">` with the text as children and the buttons in the `actions` snippet. It is a region named by its title.
"""
    write("EmptyState", page('<!-- @dsCard group="Brand" height=380 subtitle="Plate on the toile repeat" -->', "EmptyState", body), readme)

# ------------------------------------------------------------------ Splash

def card_splash():
    body = f'''<div id="root" style="height:400px">
  <div class="tl-splash" role="status" aria-label="Opening Toile" style="height:400px">
    {motif("mark", "sp", "tl-splash__mark", engrave=True)}
    <p class="tl-splash__name" aria-hidden="true">Toile</p>
    {motif("rule", "spr", "tl-rule tl-splash__rule")}
    <p class="tl-splash__line" aria-hidden="true">Draft the pattern. Sew it. See it drape.</p>
  </div>
</div>'''
    readme = """# Splash

The first screen while the engine and the GPU start (usually under 2 s).

- The mark draws itself like an engraving, line after line (`engrave`, 1.6 s, once). This is the only decorative motion in Toile. With `prefers-reduced-motion` the mark shows at once.
- The name is `brand` (Fraunces 56/56) in `ink`; the rule; one line in `ink-muted`. No version number, no tips, no progress bar: if the start takes longer than 4 s, show the status text "Starting the 3D engine" under the line.
- It is one `status` region ("Opening Toile"), so a screen reader says it once.
- `<Splash />` from `@toile/ui`. The app icon and the iPad launch image use the same mark on `brand-ecru`.
"""
    write("Splash", page('<!-- @dsCard group="Brand" height=400 subtitle="The mark draws itself" -->', "Splash", body), readme)

# ------------------------------------------------------------------ Ornament (rule, plate, hatching)

def card_ornament():
    body = f'''<div id="root" class="tl-stack tl-pad" style="gap:var(--space-6)">
  <div class="tl-row" style="gap:var(--space-8);align-items:flex-start">
    <div class="tl-stack" style="width:280px">
      <span class="tl-caption">Rule</span>
      {motif("rule", "or", "tl-rule")}
    </div>
    <div class="tl-stack">
      <span class="tl-caption">Plate</span>
      <div class="tl-plate" style="padding:var(--space-4) var(--space-6);margin:4px"><span class="title">Export tech pack</span></div>
    </div>
  </div>
  <div class="tl-row" style="gap:var(--space-8);align-items:flex-start">
    <div class="tl-stack">
      <span class="tl-caption">Hatching: disabled</span>
      <div class="tl-row"><button class="tl-btn tl-btn--primary" disabled>Simulate</button><button class="tl-btn" disabled>Export</button></div>
    </div>
    <div class="tl-stack">
      <span class="tl-caption">Hatching: loading</span>
      <div class="tl-loading" role="progressbar" aria-label="Loading the avatar" style="width:220px;height:28px;border-radius:var(--radius-sm);box-shadow:inset 0 0 0 1px var(--line)"></div>
    </div>
  </div>
</div>'''
    readme = """# Ornament

The engraver's grammar, for brand surfaces: the rule, the plate and hatching.

- **Rule** (`<Rule />`): two hairlines and a lozenge in `ornament-ink`. It separates a title from text on the splash, empty states and the export flow. In panels, use a plain `line` divider.
- **Plate** (`.tl-plate`): a plain ground with a double engraved rule (1 px, a 3 px gap, 1 px). Text on a brand surface always sits on a plate, never on the repeat.
- **Hatching** (`.tl-hatch`, `--tl-hatch`): 45° lines of `stroke-hatch` (1 px) every `size-hatch-gap` (5 px) in `hatch-line`. It means "not available" on disabled controls, "working" when it moves (`.tl-loading`, still with reduced motion), and "tight" in the fit map. Do not use it as decoration.
- A loading area is a `progressbar` with a name ("Loading the avatar").
"""
    write("Ornament", page('<!-- @dsCard group="Brand" height=230 subtitle="Rule, plate, hatching" -->', "Ornament", body), readme)

# ------------------------------------------------------------------ Salon

def card_salon():
    body = f'''<div id="root" class="tl-viewport" data-backdrop="salon" style="height:340px">
  {toile_bg("sa-bg", salon=True, size=200)}
  <svg viewBox="0 0 720 340" width="100%" height="340" role="img" aria-label="Dress on the avatar in front of the Salon backdrop" style="position:absolute;inset:0">
    <ellipse cx="360" cy="318" rx="150" ry="14" style="fill:var(--viewport-bottom);opacity:.35"/>
    <path d="M330 52 Q360 70 390 52 L404 60 Q398 92 412 120 L438 300 Q360 318 282 300 L308 120 Q322 92 316 60 Z" style="fill:var(--map-4)"/>
    <path d="M330 52 Q360 70 390 52" style="fill:none;stroke:var(--ink-muted);stroke-width:1"/>
    <path d="M308 120 Q360 132 412 120" style="fill:none;stroke:rgba(0,0,0,.25);stroke-width:2"/>
  </svg>
  <div class="tl-overlay" style="top:12px;left:12px">
    <div class="tl-seg" role="radiogroup" aria-label="Backdrop" style="background:transparent">
      <button class="tl-seg__item" role="radio" aria-checked="false">Studio</button>
      <button class="tl-seg__item" role="radio" aria-checked="true">Salon</button>
    </div>
  </div>
</div>'''
    readme = """# Salon

The presentation backdrop of the 3D view: a toile wall behind the avatar, for buyer reviews and the tech pack cover.

- The default backdrop is Studio: the neutral gray ground (`viewport-top` to `viewport-bottom`). Fit work, color work and the maps always use Studio.
- Salon changes only the wall: `salon-ground` with the toile repeat in `salon-ink`, printed faint so the garment stays in front. The light on the garment and the floor shadow do not change, so the fabric color is still true.
- The person picks it in the View menu (Backdrop > Salon) or in the 3D view's overlay. A screenshot and a turntable video use the backdrop that is on.
- In the renderer, the repeat is a texture on a far plane; it does not move with the orbit (a wall, not a skybox).
"""
    write("Salon", page('<!-- @dsCard group="Canvas" height=340 subtitle="3D presentation backdrop" -->', "Salon", body), readme)

if __name__ == "__main__":
    card_motifs(); card_empty(); card_splash(); card_ornament(); card_salon()
    print("cards written")
