#!/usr/bin/env python3
"""Build Toile tokens from the single DTCG source.

Input:  tokens/toile.tokens.json   (DTCG; the only file people edit)
Output: design-system/project/tokens.json   (list format the design-system page reads)
        design-system/project/tokens.css    (compiled layout the page and previews load)
        build/toile.css                      (product CSS: sRGB values + Display P3 overrides)
        build/tokens.rs                      (Rust constants, linear sRGB, for wgpu)
        build/contrast-report.md             (WCAG checks; exits 1 if any pair fails)

Usage: python3 scripts/build_tokens.py [project_root]
"""
import json, math, sys
from pathlib import Path

ROOT = Path(sys.argv[1] if len(sys.argv) > 1 else Path(__file__).resolve().parent.parent)
SRC = ROOT / "tokens" / "toile.tokens.json"
TITLE = "Toile"
THEMES = ["light", "dark"]  # first = default
THEME_NAMES = {"light": "Ecru", "dark": "Nocturne"}  # the Indigo colorway

# ---------- color maths (OKLCH -> sRGB / Display P3, gamut-mapped by chroma reduction) ----------

def oklch_to_lin_srgb(L, C, H):
    a, b = C * math.cos(math.radians(H)), C * math.sin(math.radians(H))
    l_ = L + 0.3963377774 * a + 0.2158037573 * b
    m_ = L - 0.1055613458 * a - 0.0638541728 * b
    s_ = L - 0.0894841775 * a - 1.2914855480 * b
    l, m, s = l_ ** 3, m_ ** 3, s_ ** 3
    return (4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
            -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
            -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s)

def lin_srgb_to_lin_p3(rgb):
    r, g, b = rgb
    x = 0.4123908 * r + 0.3575843 * g + 0.1804808 * b
    y = 0.2126390 * r + 0.7151687 * g + 0.0721923 * b
    z = 0.0193308 * r + 0.1191948 * g + 0.9505322 * b
    return (2.4934969 * x - 0.9313836 * y - 0.4027108 * z,
            -0.8294890 * x + 1.7626641 * y + 0.0236247 * z,
            0.0358458 * x - 0.0761724 * y + 0.9568845 * z)

def in_gamut(rgb, eps=1e-4):
    return all(-eps <= c <= 1 + eps for c in rgb)

def map_to_gamut(L, C, H, to_space):
    """Keep lightness and hue, reduce chroma until the color fits. Returns (linear rgb, clipped?)."""
    rgb = to_space(oklch_to_lin_srgb(L, C, H))
    if in_gamut(rgb):
        return tuple(min(1, max(0, c)) for c in rgb), False
    lo, hi = 0.0, C
    for _ in range(40):
        mid = (lo + hi) / 2
        if in_gamut(to_space(oklch_to_lin_srgb(L, mid, H))):
            lo = mid
        else:
            hi = mid
    rgb = to_space(oklch_to_lin_srgb(L, lo, H))
    return tuple(min(1, max(0, c)) for c in rgb), True

def encode(c):  # sRGB / P3 transfer function
    return 12.92 * c if c <= 0.0031308 else 1.055 * c ** (1 / 2.4) - 0.055

def decode(c):
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4

class Color:
    def __init__(self, value):
        self.alpha = value.get("alpha", 1)
        space = value["colorSpace"]
        if space == "oklch":
            L, C, H = value["components"]
            self.lin, self.clipped = map_to_gamut(L, C, H, lambda x: x)
            self.lin_p3, _ = map_to_gamut(L, C, H, lin_srgb_to_lin_p3)
            self.oklch = (L, C, H)
        elif space == "srgb":
            self.lin = tuple(decode(c) for c in value["components"])
            self.lin_p3 = lin_srgb_to_lin_p3(self.lin)
            self.clipped, self.oklch = False, None
        else:
            raise ValueError(f"unsupported colorSpace {space}")

    def hex(self):
        h = "#" + "".join(f"{round(encode(c) * 255):02x}" for c in self.lin)
        if self.alpha < 1:
            h += f"{round(self.alpha * 255):02x}"
        return h

    def p3(self):
        r, g, b = (round(encode(c), 4) for c in self.lin_p3)
        a = "" if self.alpha >= 1 else f" / {self.alpha}"
        return f"color(display-p3 {r} {g} {b}{a})"

    def luminance(self):
        r, g, b = self.lin
        return 0.2126 * r + 0.7152 * g + 0.0722 * b

def contrast(a, b):
    la, lb = sorted((a.luminance(), b.luminance()), reverse=True)
    return (la + 0.05) / (lb + 0.05)

# ---------- read the DTCG source ----------

src = json.loads(SRC.read_text())

def walk(node, path=()):
    for k, v in node.items():
        if k.startswith("$"):
            continue
        if isinstance(v, dict) and "$value" in v:
            yield path + (k,), v
        elif isinstance(v, dict):
            yield from walk(v, path + (k,))

tokens = dict(walk(src))  # path tuple -> token

RENAME = {"line-default": "line", "ink-default": "ink", "accent-on": "on-accent",
          "status-on-danger": "on-danger", "focus-ring": "focus-ring"}

def css_name(path):
    if path[0] in ("primitive", "shared"):
        n = "-".join(path[1:])
    elif path[0] == "theme":
        n = "-".join(path[2:])
    elif path[0] == "base":
        n = "-".join(path[1:])
    n = RENAME.get(n, n)
    return n

def resolve(path):
    t = tokens[path]
    v = t["$value"]
    seen = 0
    while isinstance(v, str) and v.startswith("{"):
        path = tuple(v.strip("{}").split("."))
        t = tokens[path]
        v = t["$value"]
        seen += 1
        assert seen < 16, "alias chain too deep"
    return path, t

def alias_target(path):
    v = tokens[path]["$value"]
    if isinstance(v, str) and v.startswith("{"):
        return tuple(v.strip("{}").split("."))
    return None

def color_of(path):
    _, t = resolve(path)
    return Color(t["$value"])

def dim(v):
    n = v["value"]
    n = int(n) if float(n).is_integer() else n
    return f"{n}{v['unit']}"

def shadow_css(values):
    parts = []
    for s in values:
        c = Color(s["color"]).hex()
        parts.append(f"{dim(s['offsetX'])} {dim(s['offsetY'])} {dim(s['blur'])} {dim(s['spread'])} {c}")
    return ", ".join(parts)

# group tokens
prims = [(p, t) for p, t in tokens.items() if p[0] == "primitive"]
shared = [(p, t) for p, t in tokens.items() if p[0] == "shared"]
theme_paths = {th: [(p, t) for p, t in tokens.items() if p[:2] == ("theme", th)] for th in THEMES}
base = {p: t for p, t in tokens.items() if p[0] == "base"}
first = THEMES[0]

# sanity: every theme defines the same names
names = {th: [css_name(p) for p, _ in theme_paths[th]] for th in THEMES}
for th in THEMES[1:]:
    assert sorted(names[th]) == sorted(names[first]), f"theme {th} differs from {first}"

# ---------- 1. design-system tokens.json (list format) ----------

def usage_for(path, t):
    if "$description" in t:
        return t["$description"]
    if path[0] == "primitive":
        return "Primitive step. Reference it from semantic tokens only; never use it directly in a component."
    return ""

color_list = []
for p, t in prims:
    color_list.append({"name": css_name(p), "value": color_of(p).hex(), "usage": usage_for(p, t)})
for p, t in theme_paths[first]:
    if t["$type"] != "color":
        continue
    tail = p[2:]
    value = {}
    usage = ""
    for th in THEMES:
        tp = ("theme", th) + tail
        tt = tokens[tp]
        usage = usage or tt.get("$description", "")
        tgt = alias_target(tp)
        value[th] = "{" + css_name(tgt) + "}" if tgt and tgt[0] == "primitive" else color_of(tp).hex()
    color_list.append({"name": css_name(p), "value": value, "usage": usage})
for p, t in shared:
    tgt = alias_target(p)
    val = "{" + css_name(tgt) + "}" if tgt and tgt[0] == "primitive" else color_of(p).hex()
    color_list.append({"name": css_name(p), "value": val, "usage": usage_for(p, t)})

def other_family(prefix, fmt):
    out = []
    for p, t in base.items():
        if p[1] == prefix:
            out.append({"name": f"{prefix}-{p[2]}", "value": fmt(t["$value"]), "usage": t.get("$description", "")})
    return out

USAGE = {
    "space": "4px grid step. Use for padding and gaps.",
    "size-control-compact": "Control height at compact density (mouse, trackpad).",
    "size-control-touch": "Control height at touch density (finger). Never smaller.",
    "size-icon-compact": "Icon box at compact density.",
    "size-icon-touch": "Icon box at touch density.",
    "size-rail-compact": "Tool rail width, compact.",
    "size-rail-touch": "Tool rail width, touch (icon plus label).",
    "size-hit-min": "Minimum hit area for any touch target.",
    "stroke-outline": "Piece outline on the canvas.",
    "stroke-detail": "Seam allowance, internal lines, grid.",
    "stroke-selection": "Selected geometry.",
    "stroke-focus": "Focus ring width.",
    "duration-fast": "Hover, press, selection feedback.",
    "duration-base": "Panels, menus, dialogs opening.",
    "easing-standard": "All UI transitions. No bounce.",
}

def with_usage(items):
    for it in items:
        it["usage"] = it["usage"] or USAGE.get(it["name"]) or USAGE.get(it["name"].split("-")[0], "")
    return items

families = {k: ", ".join(f'"{f}"' if " " in f else f for f in tokens[("base", "font", "family", k)]["$value"])
            for k in ("sans", "serif", "mono")}

SAMPLES = {"brand": "Toile", "display": "Draft. Sew. Drape.", "title": "Export pattern", "heading": "Fabric", "body": "Select two edges to sew them.",
           "body-touch": "Select two edges to sew them.", "label": "Seam allowance", "caption": "Mesh edge length controls drape detail.",
           "data": "412.5 mm  +1.2 %", "data-strong": "Δ 3.4 mm", "data-touch": "412.5 mm"}
groups = {"Brand": [], "Interface": [], "Data": []}
GROUP_OF = {"serif": "Brand", "sans": "Interface", "mono": "Data"}
for p, t in base.items():
    if p[1] != "typography":
        continue
    v = t["$value"]
    fam = v["fontFamily"].strip("{}").split(".")[-1]
    size = v["fontSize"]["value"]
    st = {"name": p[2], "fontSize": f"{size}px", "lineHeight": f"{round(size * v['lineHeight'])}px",
          "fontWeight": v["fontWeight"], "usage": t.get("$description", ""), "sample": SAMPLES.get(p[2], "")}
    if fam != "sans":
        st["family"] = fam
    ls = v.get("letterSpacing", {}).get("value", 0)
    if ls:
        st["letterSpacing"] = f"{ls}px"
    groups[GROUP_OF[fam]].append(st)

ds_tokens = {
    "name": TITLE, "version": 1,
    "meta": {"source": "tokens/toile.tokens.json (DTCG). Generated by scripts/build_tokens.py. Edit the source, not this file."},
    "color": {"themes": [{"id": th, "name": THEME_NAMES[th]} for th in THEMES], "tokens": color_list},
    "type": {"fonts": [], "families": families,
             "groups": [{"name": "Brand", "family": "serif", "styles": groups["Brand"]},
                        {"name": "Interface", "family": "sans", "styles": groups["Interface"]},
                        {"name": "Data", "family": "mono", "styles": groups["Data"]}]},
    "spacing": {"tokens": with_usage(other_family("space", dim))},
    "radius": {"tokens": other_family("radius", dim)},
    "shadow": {"tokens": [{"name": "shadow-pop",
                           "value": {th: shadow_css(tokens[("theme", th, "shadow", "pop")]["$value"]) for th in THEMES},
                           "usage": tokens[("theme", first, "shadow", "pop")]["$description"]}]},
    "size": {"note": "Density: compact for mouse and trackpad, touch for fingers. Switch with (pointer: coarse).",
             "tokens": with_usage(other_family("size", dim))},
    "stroke": {"tokens": with_usage(other_family("stroke", dim))},
    "duration": {"tokens": with_usage(other_family("duration", dim))},
    "easing": {"tokens": with_usage(other_family("easing", lambda v: "cubic-bezier(" + ", ".join(str(x) for x in v) + ")"))},
}
# shadow is not a color token: drop it from color list if walk picked it up
ds_tokens["color"]["tokens"] = [c for c in color_list if not c["name"].startswith("shadow")]

# ---------- 2. tokens.css (compiled layout) ----------

def color_decl(name, val):
    if isinstance(val, str) and val.startswith("{"):
        return f"  --{name}: var(--{val.strip('{}')});"
    return f"  --{name}: {val};"

lines = [f"/* {TITLE} — generated from tokens.json */"]
first_block = []
for c in ds_tokens["color"]["tokens"]:
    v = c["value"][first] if isinstance(c["value"], dict) else c["value"]
    first_block.append(color_decl(c["name"], v))
first_block.append(f"  --shadow-pop: {ds_tokens['shadow']['tokens'][0]['value'][first]};")
lines.append(f':root, [data-theme="{first}"] {{')
lines += first_block
lines.append("}")
for th in THEMES[1:]:
    lines.append(f'[data-theme="{th}"] {{')
    for c in ds_tokens["color"]["tokens"]:
        if isinstance(c["value"], dict):
            lines.append(color_decl(c["name"], c["value"][th]))
    lines.append(f"  --shadow-pop: {ds_tokens['shadow']['tokens'][0]['value'][th]};")
    lines.append("}")
lines.append(":root {")
for fam in ("spacing", "radius", "size", "stroke", "duration", "easing"):
    for t in ds_tokens[fam]["tokens"]:
        lines.append(f"  --{t['name']}: {t['value']};")
for k, v in families.items():
    lines.append(f"  --font-{k}: {v};")
lines.append("}")
for g in ds_tokens["type"]["groups"]:
    for s in g["styles"]:
        fam = s.get("family", g["family"])
        feat = ' font-feature-settings: "tnum" 1, "zero" 1;' if fam == "mono" else ""
        if fam == "serif":
            feat = " font-optical-sizing: auto;"
        if "letterSpacing" in s:
            feat += f" letter-spacing: {s['letterSpacing']};"
        lines.append(f".{s['name']} {{ font-family: var(--font-{fam}); font-size: {s['fontSize']}; "
                     f"line-height: {s['lineHeight']}; font-weight: {s['fontWeight']};{feat} }}")
tokens_css = "\n".join(lines) + "\n"

# ---------- 3. product CSS with Display P3 ----------

p3 = ["", "/* Wide-gamut screens (iPad, Mac): same tokens in Display P3. Out-of-sRGB chroma is restored here. */",
      "@media (color-gamut: p3) {"]
def p3_block(selector, paths):
    out = [f"  {selector} {{"]
    for p in paths:
        c = color_of(p)
        if c.oklch and c.oklch[1] > 0.02:
            out.append(f"    --{css_name(p)}: {c.p3()};")
    out.append("  }")
    return out
p3 += p3_block(f':root, [data-theme="{first}"]', [p for p, _ in prims] + [p for p, t in shared if t["$type"] == "color"] +
               [p for p, t in theme_paths[first] if t["$type"] == "color" and not alias_target(p)])
for th in THEMES[1:]:
    p3 += p3_block(f'[data-theme="{th}"]', [p for p, t in theme_paths[th] if t["$type"] == "color" and not alias_target(p)])
p3.append("}")
# In the product the type styles are prefixed (.tl-text-body), so they cannot collide with app classes.
product_base = tokens_css
for g in ds_tokens["type"]["groups"]:
    for s in g["styles"]:
        product_base = product_base.replace(f"\n.{s['name']} {{", f"\n.tl-text-{s['name']} {{")
product_css = product_base.replace("generated from tokens.json", "generated from tokens/toile.tokens.json") + "\n".join(p3) + "\n"

# ---------- 4. Rust constants (linear sRGB, straight alpha) ----------

def rust_ident(name):
    return name.upper().replace("-", "_").replace(".", "_")

def rust_color(c):
    r, g, b = (f"{x:.6f}" for x in c.lin)
    return f"[{r}, {g}, {b}, {c.alpha:.4f}]"

rs = ["// Generated by scripts/build_tokens.py from tokens/toile.tokens.json. Do not edit.",
      "// Colors are linear sRGB with straight alpha, ready for wgpu (Rgba8UnormSrgb / Bgra8UnormSrgb targets).",
      "#![allow(dead_code)]", "", "pub type Rgba = [f32; 4];", ""]
rs.append("/// Colors that do not change with the theme.")
rs.append("pub mod shared {")
rs.append("    use super::Rgba;")
for p, t in shared:
    rs.append(f"    pub const {rust_ident(css_name(p))}: Rgba = {rust_color(color_of(p))};")
rs.append("}")
for th in THEMES:
    rs.append("")
    rs.append(f"/// Semantic and domain colors for the {th} theme.")
    rs.append(f"pub mod {th} {{")
    rs.append("    use super::Rgba;")
    for p, t in theme_paths[th]:
        if t["$type"] == "color":
            rs.append(f"    pub const {rust_ident(css_name(p))}: Rgba = {rust_color(color_of(p))};")
    rs.append("}")
rs.append("")
rs.append("/// Canvas stroke widths in CSS pixels.")
rs.append("pub mod stroke {")
for p, t in base.items():
    if p[1] == "stroke":
        rs.append(f"    pub const {rust_ident(p[2])}: f32 = {float(t['$value']['value'])};")
rs.append("}")
rust_src = "\n".join(rs) + "\n"

# ---------- 5. contrast checks ----------

TEXT = 4.5
UI = 3.0
CHECKS = [
    ("ink", ["surface-app", "surface-panel", "surface-raised", "surface-control", "surface-control-hover", "surface-selected", "canvas-bg"], TEXT),
    ("status-danger", ["surface-panel", "surface-raised"], TEXT),
    ("accent-ink", ["surface-selected"], UI),
    ("ink-muted", ["surface-app", "surface-panel", "surface-raised", "surface-control"], TEXT),
    ("on-accent", ["accent-fill", "accent-fill-hover"], TEXT),
    ("on-danger", ["status-danger"], TEXT),
    ("accent-ink", ["surface-panel", "surface-raised", "surface-app"], TEXT),
    ("line-strong", ["surface-app", "surface-panel", "surface-raised"], UI),
    ("focus-ring", ["surface-app", "surface-panel", "surface-raised", "surface-control", "surface-control-hover", "canvas-bg"], UI),
    ("ornament-ink", ["surface-app", "surface-panel", "surface-raised", "canvas-bg"], UI),
    ("hatch-line", ["surface-control"], 1.3),
    ("axis-warp", ["canvas-bg", "surface-panel"], UI),
    ("axis-weft", ["canvas-bg", "surface-panel"], UI),
    ("axis-bias", ["canvas-bg", "surface-panel"], UI),
    ("status-danger", ["surface-panel", "surface-raised", "canvas-bg"], UI),
    ("status-warning", ["surface-panel", "surface-raised"], UI),
    ("status-success", ["surface-panel", "surface-raised"], UI),
    ("canvas-outline", ["canvas-bg"], UI),
    ("canvas-internal", ["canvas-bg"], UI),
    ("canvas-notch", ["canvas-bg"], UI),
    ("selection-line", ["canvas-bg", "surface-panel", "surface-raised"], UI),
    ("viewport-selection", ["viewport-top", "viewport-bottom"], UI),
    ("ink", ["selection-wash-on-panel"], TEXT),
] + [(f"seam-{i}", ["canvas-bg"], UI) for i in range(1, 9)]

by_name = {th: {css_name(p): color_of(p) for p, t in theme_paths[th] + shared if t["$type"] == "color"} for th in THEMES}

class Mixed(Color):  # a translucent color laid over an opaque one
    def __init__(self, top, under):
        a = top.alpha
        self.lin = tuple(a * x + (1 - a) * y for x, y in zip(top.lin, under.lin))
        self.alpha, self.clipped, self.oklch = 1, False, None

for th in THEMES:
    by_name[th]["selection-wash-on-panel"] = Mixed(by_name[th]["selection-wash"], by_name[th]["surface-panel"])

# the map is an ink ramp: lightness must fall at every stop (a sequential map, readable in gray)
map_l = [color_of(("shared", "map", str(i))).luminance() for i in range(5)]
map_ok = all(a > b for a, b in zip(map_l, map_l[1:]))
report = ["# Contrast report", "", "Generated by scripts/build_tokens.py. Text pairs need 4.5:1, UI marks 3:1 (WCAG 2.2 AA).", ""]
failures = 0
for th in THEMES:
    report += [f"## {th}", "", "| Foreground | Background | Ratio | Needs | |", "|---|---|---|---|---|"]
    for fg, bgs, need in CHECKS:
        for bg in bgs:
            r = contrast(by_name[th][fg], by_name[th][bg])
            ok = r >= need
            failures += not ok
            report.append(f"| `{fg}` | `{bg}` | {r:.2f} | {need} | {'pass' if ok else '**FAIL**'} |")
    report.append("")
clipped = [css_name(p) for p, _ in prims + shared if color_of(p).clipped]
for th in THEMES:
    clipped += [f"{css_name(p)} ({th})" for p, t in theme_paths[th] if t["$type"] == "color" and color_of(p).clipped]
report += ["## Map", "", f"Relative luminance of map-0 to map-4: {', '.join(f'{x:.3f}' for x in map_l)}. "
           + ("Falls at every stop: pass." if map_ok else "**FAIL**: it must fall at every stop."), ""]
failures += not map_ok
report += ["## Outside sRGB", "", "These tokens lose chroma in sRGB; build/toile.css restores it on P3 screens:", "",
           ", ".join(f"`{c}`" for c in clipped) or "none", ""]

# ---------- write ----------

ds = ROOT / "design-system" / "project"
(ds).mkdir(parents=True, exist_ok=True)
(ROOT / "build").mkdir(exist_ok=True)
(ds / "tokens.json").write_text(json.dumps(ds_tokens, indent=2, ensure_ascii=False) + "\n")
(ds / "tokens.css").write_text(tokens_css)
(ROOT / "build" / "toile.css").write_text(product_css)
(ROOT / "build" / "tokens.rs").write_text(rust_src)
(ROOT / "build" / "contrast-report.md").write_text("\n".join(report))
print(f"colors: {len(ds_tokens['color']['tokens'])}, contrast failures: {failures}")
for line in report:
    if "FAIL" in line:
        print(line)
sys.exit(1 if failures else 0)
