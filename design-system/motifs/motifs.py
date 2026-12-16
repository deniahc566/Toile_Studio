"""Toile's engraved motifs, drawn as SVG (single ink, currentColor).

Run: python3 design-system/motifs/motifs.py <out_dir>
Writes one SVG per motif (ink = currentColor), plus the brand mark and the toile repeat.
The engraving grammar: outlines 1.1-1.4 units, details 0.6, hatching 0.5 at a 2.2 pitch,
light from the upper left, so shadows (hatching) sit on the right and below.
"""
import math, sys
from pathlib import Path

_uid = [0]
def uid(p):
    """Ids start with "m-", so a component can make them unique per instance (see Motif.svelte)."""
    _uid[0] += 1
    return f"m-{p}{_uid[0]}"

def f(x):
    return f"{x:.2f}".rstrip("0").rstrip(".")

def hatch(clips, bbox, angle=45, gap=2.2, width=0.5, extra=""):
    """Parallel lines across bbox, clipped by each clip path in turn (intersection)."""
    x0, y0, x1, y1 = bbox
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    r = math.hypot(x1 - x0, y1 - y0) / 2 + gap
    a = math.radians(angle)
    dx, dy = math.cos(a), math.sin(a)      # line direction
    nx, ny = -dy, dx                       # step direction
    n = int(r / gap)
    segs = []
    for i in range(-n, n + 1):
        ox, oy = cx + nx * i * gap, cy + ny * i * gap
        segs.append(f"M{f(ox - dx * r)} {f(oy - dy * r)}L{f(ox + dx * r)} {f(oy + dy * r)}")
    defs, open_g, close_g = [], "", ""
    for c in clips:
        cid = uid("c")
        defs.append(f'<clipPath id="{cid}"><path d="{c}"/></clipPath>')
        open_g += f'<g clip-path="url(#{cid})">'
        close_g += "</g>"
    body = f'<path d="{"".join(segs)}" stroke-width="{width}" {extra}/>'
    return "<defs>" + "".join(defs) + "</defs>" + open_g + body + close_g

def stroke(d, w=1.2, extra=""):
    return f'<path d="{d}" stroke-width="{w}" {extra}/>'

def svg(view, body, title):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{view}" fill="none" stroke="currentColor" '
            f'stroke-linecap="round" stroke-linejoin="round" role="img" aria-label="{title}"><title>{title}</title>{body}</svg>')

# ---------------------------------------------------------------- dress form

def dress_form(ox=0, oy=0, s=1.0):
    def P(x, y):
        return f"{f(ox + x * s)} {f(oy + y * s)}"
    torso = (f"M{P(55,39)}C{P(50,40)} {P(45,42)} {P(41,45)}C{P(38,47)} {P(36.5,49)} {P(36,53)}C{P(35.6,57)} {P(36.4,61)} {P(35,65)}"
             f"C{P(33,69)} {P(30.5,72)} {P(31,77)}C{P(31.5,85)} {P(39,91)} {P(41,98)}C{P(42,104)} {P(34,110)} {P(33,119)}"
             f"C{P(33,124)} {P(34.5,127)} {P(36,129)}Q{P(60,134)} {P(84,129)}C{P(85.5,127)} {P(87,124)} {P(87,119)}"
             f"C{P(86,110)} {P(78,104)} {P(79,98)}C{P(81,91)} {P(88.5,85)} {P(89,77)}C{P(89.5,72)} {P(87,69)} {P(85,65)}"
             f"C{P(83.6,61)} {P(84.4,57)} {P(84,53)}C{P(83.5,49)} {P(82,47)} {P(79,45)}C{P(75,42)} {P(70,40)} {P(65,39)}Z")
    # armhole plates
    plates = (f"M{P(36.2,50)}C{P(39,51)} {P(40,56)} {P(39.5,60)}C{P(39,63)} {P(37,65)} {P(35.2,65)}"
              f"M{P(83.8,50)}C{P(81,51)} {P(80,56)} {P(80.5,60)}C{P(81,63)} {P(83,65)} {P(84.8,65)}")
    shadow = f"M{P(68,36)}C{P(77,58)} {P(76,82)} {P(70,98)}C{P(76,108)} {P(78,120)} {P(74,136)}L{P(96,136)}L{P(96,36)}Z"
    deep = f"M{P(81,40)}C{P(86,60)} {P(85,84)} {P(78,98)}C{P(82,108)} {P(84,120)} {P(82,136)}L{P(96,136)}L{P(96,40)}Z"
    under = f"M{P(30,112)}Q{P(60,124)} {P(92,112)}L{P(92,136)}L{P(30,136)}Z"
    bb = (ox + 28 * s, oy + 36 * s, ox + 92 * s, oy + 136 * s)
    out = []
    out.append(hatch([torso, shadow], bb, angle=60, gap=2.0 * s, width=0.5 * s))
    out.append(hatch([torso, deep], bb, angle=-30, gap=2.0 * s, width=0.45 * s))
    out.append(hatch([torso, under], bb, angle=60, gap=2.0 * s, width=0.45 * s))
    out.append(stroke(torso, 1.3 * s))
    out.append(stroke(plates, 0.8 * s))
    # neck and cap
    out.append(stroke(f"M{P(55.5,40)}L{P(56,31)}M{P(64.5,40)}L{P(64,31)}", 1.1 * s))
    out.append(f'<ellipse cx="{f(ox+60*s)}" cy="{f(oy+31*s)}" rx="{f(4.6*s)}" ry="{f(1.8*s)}" stroke-width="{f(1.1*s)}"/>')
    out.append(f'<circle cx="{f(ox+60*s)}" cy="{f(oy+27.4*s)}" r="{f(1.6*s)}" stroke-width="{f(1*s)}"/>')
    out.append(hatch([f"M{P(60,30)}L{P(65,30)}L{P(65,41)}L{P(60,41)}Z"], (ox+55*s, oy+29*s, ox+66*s, oy+42*s), angle=90, gap=1.4*s, width=0.45*s))
    # style lines: princess seams, center front, bust and waist tape
    thin = 0.6 * s
    out.append(stroke(f"M{P(46,42.5)}C{P(45,58)} {P(46,72)} {P(46,80)}C{P(46,88)} {P(50,94)} {P(50,98)}C{P(50,106)} {P(45,116)} {P(46,131)}", thin))
    out.append(stroke(f"M{P(74,42.5)}C{P(75,58)} {P(74,72)} {P(74,80)}C{P(74,88)} {P(70,94)} {P(70,98)}C{P(70,106)} {P(75,116)} {P(74,131)}", thin))
    out.append(stroke(f"M{P(60,41)}L{P(60,132)}", thin, 'stroke-dasharray="0.1 1.8"'))
    out.append(stroke(f"M{P(41.5,97)}Q{P(60,102)} {P(78.5,97)}", 0.9 * s))
    out.append(stroke(f"M{P(31.2,77)}Q{P(60,82)} {P(88.8,77)}", thin))
    # pole, collar, tripod
    out.append(stroke(f"M{P(58.6,132)}L{P(58.6,152)}M{P(61.4,132)}L{P(61.4,152)}", 1.0 * s))
    out.append(stroke(f"M{P(55,140)}L{P(65,140)}L{P(65,143)}L{P(55,143)}Z", 0.9 * s))
    out.append(stroke(f"M{P(60,152)}C{P(54,154)} {P(47,157)} {P(41,160)}M{P(60,152)}C{P(66,154)} {P(73,157)} {P(79,160)}M{P(60,152)}L{P(60,158)}", 1.2 * s))
    out.append(f'<circle cx="{f(ox+41*s)}" cy="{f(oy+160*s)}" r="{f(1.2*s)}" stroke-width="{f(0.9*s)}"/>'
               f'<circle cx="{f(ox+79*s)}" cy="{f(oy+160*s)}" r="{f(1.2*s)}" stroke-width="{f(0.9*s)}"/>'
               f'<circle cx="{f(ox+60*s)}" cy="{f(oy+158.6*s)}" r="{f(1.2*s)}" stroke-width="{f(0.9*s)}"/>')
    return "".join(out)

# ---------------------------------------------------------------- cartouche

def leaf(x, y, ang, L=9, W=3.2, w=0.8, vein=True):
    a = math.radians(ang)
    dx, dy = math.cos(a), math.sin(a)
    nx, ny = -dy, dx
    tip = (x + dx * L, y + dy * L)
    c1 = (x + dx * L * 0.35 + nx * W, y + dy * L * 0.35 + ny * W)
    c2 = (x + dx * L * 0.8 + nx * W * 0.6, y + dy * L * 0.8 + ny * W * 0.6)
    c3 = (x + dx * L * 0.8 - nx * W * 0.6, y + dy * L * 0.8 - ny * W * 0.6)
    c4 = (x + dx * L * 0.35 - nx * W, y + dy * L * 0.35 - ny * W)
    d = (f"M{f(x)} {f(y)}C{f(c1[0])} {f(c1[1])} {f(c2[0])} {f(c2[1])} {f(tip[0])} {f(tip[1])}"
         f"C{f(c3[0])} {f(c3[1])} {f(c4[0])} {f(c4[1])} {f(x)} {f(y)}Z")
    out = stroke(d, w)
    if vein:
        out += stroke(f"M{f(x)} {f(y)}L{f(x + dx * L * 0.85)} {f(y + dy * L * 0.85)}", w * 0.6)
    return out, d

def cartouche(cx, cy, rx, ry, w=1.2):
    out = [f'<ellipse cx="{f(cx)}" cy="{f(cy)}" rx="{f(rx)}" ry="{f(ry)}" stroke-width="{f(w)}"/>',
           f'<ellipse cx="{f(cx)}" cy="{f(cy)}" rx="{f(rx-3.2)}" ry="{f(ry-3.2)}" stroke-width="{f(w*0.5)}"/>']
    # beaded line between the two rules
    n = 64
    for i in range(n):
        t = 2 * math.pi * i / n
        out.append(f'<circle cx="{f(cx + (rx-1.6)*math.cos(t))}" cy="{f(cy + (ry-1.6)*math.sin(t))}" r="0.35" stroke-width="0.5"/>')
    # top fleuron: two leaves and a bud
    top = cy - ry
    for ang in (200, -20):
        s, _ = leaf(cx, top - 1, ang, L=10, W=3.4, w=0.9)
        out.append(s)
    out.append(f'<circle cx="{f(cx)}" cy="{f(top-4.2)}" r="2.2" stroke-width="0.9"/>')
    out.append(stroke(f"M{f(cx)} {f(top-6.4)}L{f(cx)} {f(top-9.5)}", 0.7))
    # bottom: a ribbon bow
    b = cy + ry
    out.append(stroke(f"M{f(cx-2)} {f(b+1)}C{f(cx-10)} {f(b-5)} {f(cx-16)} {f(b+5)} {f(cx-8)} {f(b+6)}C{f(cx-5)} {f(b+6)} {f(cx-3)} {f(b+3)} {f(cx-2)} {f(b+1)}Z", 0.9))
    out.append(stroke(f"M{f(cx+2)} {f(b+1)}C{f(cx+10)} {f(b-5)} {f(cx+16)} {f(b+5)} {f(cx+8)} {f(b+6)}C{f(cx+5)} {f(b+6)} {f(cx+3)} {f(b+3)} {f(cx+2)} {f(b+1)}Z", 0.9))
    out.append(stroke(f"M{f(cx-2)} {f(b+2)}C{f(cx-4)} {f(b+8)} {f(cx-8)} {f(b+12)} {f(cx-11)} {f(b+15)}M{f(cx+2)} {f(b+2)}C{f(cx+4)} {f(b+8)} {f(cx+8)} {f(b+12)} {f(cx+11)} {f(b+15)}", 0.9))
    out.append(f'<rect x="{f(cx-2.4)}" y="{f(b-1)}" width="4.8" height="4" rx="1" stroke-width="0.9"/>')
    return "".join(out)

def mark():
    body = cartouche(60, 92, 54, 74) + dress_form(ox=8.4, oy=10, s=0.86)
    return svg("-2 2 124 186", body, "Toile")

# ---------------------------------------------------------------- shears

def shears():
    # tailor's shears, closed, pointing up-right; pivot at (52,62)
    blade_a = "M50 60C62 46 80 28 104 12C84 32 68 50 56 66Z"
    blade_b = "M54 64C66 52 84 34 106 16C98 22 76 44 58 66Z"
    handle_a = "M50 60C44 66 36 70 28 72"     # shank to the big loop
    handle_b = "M56 66C52 74 48 82 44 90"
    out = []
    bb = (40, 8, 110, 72)
    out.append(hatch([blade_b], bb, angle=-45, gap=1.6, width=0.45))
    out.append(stroke(blade_a, 1.2))
    out.append(stroke(blade_b, 1.2))
    out.append(stroke("M60 58C74 44 88 30 102 16", 0.5))   # bevel line of the upper blade
    # shanks
    out.append(stroke("M50 60C45 64 40 67 33 69M54 63C49 67 44 70 37 72", 1.1))
    out.append(stroke("M56 66C53 71 50 77 47 84M60 64C57 70 54 77 51 85", 1.1))
    # loops: big bow for fingers (lower), round bow for the thumb
    out.append('<ellipse cx="24" cy="76" rx="12" ry="8" transform="rotate(-20 24 76)" stroke-width="1.2"/>')
    out.append('<ellipse cx="24" cy="76" rx="8.5" ry="4.8" transform="rotate(-20 24 76)" stroke-width="0.7"/>')
    out.append('<ellipse cx="46" cy="94" rx="8" ry="8" stroke-width="1.2"/>')
    out.append('<ellipse cx="46" cy="94" rx="5" ry="5" stroke-width="0.7"/>')
    ring_a = "M12 76a12 8 -20 1 0 24 0a12 8 -20 1 0 -24 0Z"
    out.append(hatch(['M38 94a8 8 0 1 0 16 0a8 8 0 1 0 -16 0Z', 'M46 94L56 94L56 104L40 104Z'], (36, 84, 56, 104), angle=45, gap=1.5, width=0.45))
    # pivot screw
    out.append('<circle cx="53.5" cy="63.5" r="2.6" stroke-width="1"/>')
    out.append(stroke("M52 63.5L55 63.5", 0.7))
    return svg("4 4 108 102", "".join(out), "Shears")

# ---------------------------------------------------------------- spool and needle

def spool():
    out = []
    # flanges
    out.append('<ellipse cx="50" cy="22" rx="22" ry="7" stroke-width="1.2"/>')
    out.append('<ellipse cx="50" cy="22" rx="5" ry="1.7" stroke-width="0.8"/>')
    out.append(stroke("M28 22L28 27C28 31 38 34 50 34C62 34 72 31 72 27L72 22", 1.2))
    out.append(stroke("M28 84L28 89C28 93 38 96 50 96C62 96 72 93 72 89L72 84", 1.2))
    out.append('<ellipse cx="50" cy="84" rx="22" ry="7" stroke-width="1.2"/>')
    out.append(hatch(["M28 22L28 27C28 31 38 34 50 34C62 34 72 31 72 27L72 22Z"], (26, 20, 74, 36), angle=90, gap=1.6, width=0.45))
    out.append(hatch(["M28 84L28 89C28 93 38 96 50 96C62 96 72 93 72 89L72 84Z"], (26, 82, 74, 98), angle=90, gap=1.6, width=0.45))
    # wound thread: the body between flanges
    body = "M33 32L33 80Q50 86 67 80L67 32Q50 38 33 32Z"
    lines = []
    y = 35
    while y < 82:
        lines.append(f"M33 {f(y)}Q50 {f(y + 5)} 67 {f(y)}")
        y += 1.7
    sid = uid("s")
    out.append(f'<g clip-path="url(#{sid})"><defs><clipPath id="{sid}"><path d="{body}"/></clipPath></defs>'
               f'<path d="{"".join(lines)}" stroke-width="0.5"/></g>')
    out.append(hatch([body, "M56 30L80 30L80 90L56 90Z"], (30, 30, 70, 90), angle=60, gap=2.4, width=0.4))
    out.append(stroke("M33 32L33 80M67 32L67 80", 1.0))
    # loose end of thread and a needle
    out.append(stroke("M67 58C80 62 86 74 84 84C82 96 92 104 104 100", 0.8))
    out.append(stroke("M96 104L122 82", 1.1))
    out.append('<ellipse cx="119" cy="84.6" rx="2.2" ry="0.9" transform="rotate(-40 119 84.6)" stroke-width="0.7"/>')
    out.append(stroke("M104 100C110 95 116 90 119 85", 0.6))
    return svg("20 10 108 92", "".join(out), "Spool and needle")

# ---------------------------------------------------------------- thimble

def thimble():
    out = []
    shape = "M26 84L30 34C31 24 39 18 50 18C61 18 69 24 70 34L74 84Z"
    out.append(stroke(shape, 1.2))
    out.append('<ellipse cx="50" cy="84" rx="24" ry="6" stroke-width="1.2"/>')
    out.append(stroke("M27 74Q50 82 73 74", 0.9))
    out.append(stroke("M27.6 70Q50 78 72.4 70", 0.6))
    # dimples in rows, smaller toward the top
    for r, (y, x0, x1) in enumerate([(26, 42, 58), (33, 37, 63), (41, 34, 66), (49, 33, 67), (57, 32, 68), (64, 31, 69)]):
        n = 4 + r
        for i in range(n):
            x = x0 + (x1 - x0) * (i + 0.5 * (r % 2)) / max(1, n - 0.5)
            if x > x1:
                continue
            out.append(f'<circle cx="{f(x)}" cy="{f(y + 2 * math.sin((x - 50) / 30))}" r="0.9" stroke-width="0.55"/>')
    out.append(hatch([shape, "M58 10L90 10L90 90L58 90Z"], (24, 16, 76, 92), angle=60, gap=2.0, width=0.45))
    out.append(hatch(["M26 84a24 6 0 1 0 48 0a24 6 0 1 0 -48 0Z", "M50 84L80 84L80 92L50 92Z"], (24, 76, 76, 92), angle=-30, gap=1.6, width=0.4))
    return svg("16 12 68 82", "".join(out), "Thimble")

# ---------------------------------------------------------------- tape measure

def tape():
    # a ribbon curling: centre line and normals give two edges and ticks
    pts = []
    for i in range(0, 241):
        t = i / 240
        x = 12 + 96 * t
        y = 54 + 26 * math.sin(t * math.pi * 1.6 + 0.4) * (1 - 0.3 * t)
        pts.append((x, y))
    def offset(pts, d):
        out = []
        for i, (x, y) in enumerate(pts):
            x2, y2 = pts[min(i + 1, len(pts) - 1)]
            x1, y1 = pts[max(i - 1, 0)]
            dx, dy = x2 - x1, y2 - y1
            L = math.hypot(dx, dy) or 1
            out.append((x - dy / L * d, y + dx / L * d))
        return out
    top, bot = offset(pts, -6), offset(pts, 6)
    pl = lambda ps: "M" + "L".join(f"{f(x)} {f(y)}" for x, y in ps)
    out = [stroke(pl(top), 1.1), stroke(pl(bot), 1.1),
           stroke(f"M{f(top[0][0])} {f(top[0][1])}L{f(bot[0][0])} {f(bot[0][1])}", 1.1),
           stroke(f"M{f(top[-1][0])} {f(top[-1][1])}L{f(bot[-1][0])} {f(bot[-1][1])}", 1.1)]
    ticks = []
    for i in range(4, 237, 4):
        big = (i // 4) % 5 == 0
        x, y = top[i]
        xb, yb = bot[i]
        k = 0.42 if big else 0.22
        ticks.append(f"M{f(x)} {f(y)}L{f(x + (xb - x) * k)} {f(y + (yb - y) * k)}")
    out.append(f'<path d="{"".join(ticks)}" stroke-width="0.5"/>')
    # metal tip
    x, y = top[-1]
    xb, yb = bot[-1]
    out.append(stroke(f"M{f(x)} {f(y)}L{f(x+5)} {f(y+0.5)}L{f(xb+5)} {f(yb+0.5)}L{f(xb)} {f(yb)}", 1.0))
    return svg("4 20 114 70", "".join(out), "Tape measure")

# ---------------------------------------------------------------- rose sprig

def rose(cx, cy, r, w=1.0):
    """A cabbage rose seen from the side: a cup of petals, an open top, sepals below."""
    P = lambda x, y: f"{f(cx + x * r)} {f(cy + y * r)}"
    out = []
    cup = (f"M{P(-1,-0.1)}C{P(-1.05,0.55)} {P(-0.55,0.95)} {P(0,0.95)}C{P(0.55,0.95)} {P(1.05,0.55)} {P(1,-0.1)}")
    rim = (f"M{P(-1,-0.1)}C{P(-1.15,-0.3)} {P(-1.0,-0.45)} {P(-0.75,-0.35)}C{P(-0.6,-0.6)} {P(-0.3,-0.62)} {P(-0.1,-0.45)}"
           f"C{P(0.05,-0.68)} {P(0.4,-0.66)} {P(0.5,-0.42)}C{P(0.75,-0.55)} {P(1.08,-0.4)} {P(1,-0.1)}")
    out.append(stroke(cup + rim[rim.index("C") - 0:] if False else cup, w))
    out.append(stroke(rim, w))
    # outer petals wrapping the cup
    out.append(stroke(f"M{P(-0.98,0.1)}C{P(-0.6,0.2)} {P(-0.35,0.55)} {P(-0.3,0.92)}"
                      f"M{P(0.98,0.1)}C{P(0.6,0.25)} {P(0.4,0.55)} {P(0.32,0.93)}"
                      f"M{P(-0.75,-0.35)}C{P(-0.55,-0.1)} {P(-0.2,-0.05)} {P(0,-0.12)}C{P(0.25,-0.05)} {P(0.55,-0.1)} {P(0.75,-0.3)}", w * 0.75))
    # the open heart: inner petals curling in
    out.append(stroke(f"M{P(-0.45,-0.3)}C{P(-0.35,-0.5)} {P(-0.05,-0.5)} {P(0.05,-0.3)}"
                      f"M{P(-0.15,-0.25)}C{P(-0.05,-0.42)} {P(0.25,-0.42)} {P(0.32,-0.22)}"
                      f"M{P(-0.25,-0.18)}C{P(-0.1,-0.3)} {P(0.1,-0.3)} {P(0.15,-0.16)}", w * 0.6))
    # sepals and the stem joint
    out.append(stroke(f"M{P(-0.3,0.92)}C{P(-0.55,1.1)} {P(-0.8,1.15)} {P(-1.05,1.05)}C{P(-0.75,1.0)} {P(-0.45,1.0)} {P(-0.15,0.95)}"
                      f"M{P(0.3,0.93)}C{P(0.55,1.1)} {P(0.8,1.15)} {P(1.05,1.05)}C{P(0.75,1.0)} {P(0.45,1.0)} {P(0.15,0.95)}"
                      f"M{P(-0.12,0.95)}C{P(-0.08,1.12)} {P(0.08,1.12)} {P(0.12,0.95)}", w * 0.8))
    # shade: the right of the cup and below the rim
    body = cup + f"L{P(1,-0.1)}C{P(0.6,-0.1)} {P(-0.6,-0.1)} {P(-1,-0.1)}Z"
    out.append(hatch([body, f"M{P(0.1,-1)}C{P(0.5,0)} {P(0.2,0.5)} {P(-0.2,1.2)}L{P(1.3,1.2)}L{P(1.3,-1)}Z"],
                     (cx - r * 1.2, cy - r, cx + r * 1.2, cy + r * 1.2), angle=65, gap=1.5, width=0.42))
    out.append(hatch([body, f"M{P(-1.3,0.45)}C{P(-0.6,0.6)} {P(0.4,0.6)} {P(1.3,0.4)}L{P(1.3,1.2)}L{P(-1.3,1.2)}Z"],
                     (cx - r * 1.2, cy - r, cx + r * 1.2, cy + r * 1.2), angle=-25, gap=1.7, width=0.38))
    return "".join(out)

def sprig():
    out = []
    out.append(stroke("M34 108C40 92 46 78 52 62C56 52 60 44 64 36", 1.1))
    out.append(stroke("M46 80C36 72 26 68 14 68", 0.9))
    out.append(stroke("M54 58C64 56 74 58 84 64", 0.9))
    out.append(stroke("M40 94C48 94 56 98 62 106", 0.8))
    out.append(stroke("M50 70C44 60 40 52 38 42", 0.8))
    for (x, y, a, L, W) in [(14, 68, 165, 14, 5), (28, 69, 205, 12, 4.4), (84, 64, 25, 15, 5.2), (70, 57, -45, 11, 4),
                            (62, 106, 45, 13, 4.4), (48, 95, 100, 11, 4), (44, 63, 200, 11, 4), (38, 42, -110, 10, 3.6)]:
        s_, d = leaf(x, y, a, L=L, W=W, w=0.9)
        out.append(s_)
        out.append(hatch([d, f"M{f(x)} {f(y)}l{f(30*math.cos(math.radians(a)))} {f(30*math.sin(math.radians(a)))}l20 20l-40 0Z"],
                         (x - 20, y - 20, x + 20, y + 20), angle=a + 60, gap=1.5, width=0.4))
    out.append(rose(64, 26, 11))
    out.append(rose(87, 52, 6.5, w=0.85))
    out.append(stroke("M84 64C86 62 87 60 87 58.5", 0.8))
    # a bud
    out.append(stroke("M14 68C10 64 9 58 12 54C16 57 16 63 14 68Z", 0.9))
    out.append(stroke("M12 54C11 50 13 47 15 46C16 49 15 52 12 54Z", 0.8))
    return svg("2 10 100 104", "".join(out), "Rose sprig")

def spray():
    """A small three-leaf spray with berries, used to fill the repeat."""
    out = [stroke("M10 40C18 32 24 24 28 12", 0.8)]
    for (x, y, a) in [(28, 12, -70), (22, 26, 200), (18, 32, 20)]:
        s, _ = leaf(x, y, a, L=9, W=3.2, w=0.75)
        out.append(s)
    for (x, y) in [(31, 22), (34, 26), (30, 28)]:
        out.append(f'<circle cx="{x}" cy="{y}" r="1.6" stroke-width="0.7"/>')
    return "".join(out)

# ---------------------------------------------------------------- rule and repeat

def rule(width=320):
    c = width / 2
    out = [stroke(f"M8 10L{f(c-22)} 10M{f(c+22)} 10L{f(width-8)} 10", 0.8),
           stroke(f"M20 13L{f(c-26)} 13M{f(c+26)} 13L{f(width-20)} 13", 0.4),
           stroke(f"M{f(c-14)} 10L{f(c)} 4L{f(c+14)} 10L{f(c)} 16Z", 0.9),
           stroke(f"M{f(c-7)} 10L{f(c)} 7L{f(c+7)} 10L{f(c)} 13Z", 0.6),
           f'<circle cx="{f(c-19)}" cy="10" r="1.3" stroke-width="0.7"/><circle cx="{f(c+19)}" cy="10" r="1.3" stroke-width="0.7"/>',
           f'<circle cx="5" cy="10" r="1" stroke-width="0.7"/><circle cx="{f(width-5)}" cy="10" r="1" stroke-width="0.7"/>']
    return svg(f"0 0 {width} 20", "".join(out), "Rule")

def inner(svgtext):
    a = svgtext.index(">", svgtext.index("<title>")) 
    body = svgtext[svgtext.index("</title>") + 8: svgtext.rindex("</svg>")]
    view = svgtext.split('viewBox="')[1].split('"')[0]
    return view, body

def place(svgtext, x, y, scale, rot=0):
    view, body = inner(svgtext)
    vx, vy, vw, vh = (float(v) for v in view.split())
    return (f'<g transform="translate({f(x)} {f(y)}) rotate({rot}) scale({scale}) translate({f(-vx - vw/2)} {f(-vy - vh/2)})">{body}</g>')

def repeat(tile=240):
    sp = lambda: svg("0 0 40 44", spray(), "spray")
    parts = [
        place(sprig(), 66, 74, 1.12, -8),
        place(shears(), 176, 178, 0.78, 18),
        place(spool(), 182, 60, 0.62, -12),
        place(thimble(), 60, 192, 0.5, 10),
        place(tape(), 128, 238, 0.55, -6),
        place(tape(), 128, -2, 0.55, -6),
        place(sp(), 140, 118, 1.0, 30),
        place(sp(), 12, 132, 0.9, -40),
        place(sp(), 252, 132, 0.9, -40),
        place(sp(), 228, 108, 0.75, 120),
        place(sp(), 110, 150, 0.7, 200),
        place(sp(), 124, 38, 0.75, 100),
        place(sp(), 20, 236, 0.7, 60),
        place(sp(), 20, -4, 0.7, 60),
    ]
    dots = "".join(f'<circle cx="{x}" cy="{y}" r="1.1" stroke-width="0.6"/>' for x, y in
                   [(120, 70), (98, 172), (232, 150), (8, 200), (150, 210), (40, 16), (226, 14), (106, 206), (210, 98), (30, 160)])
    return svg(f"0 0 {tile} {tile}", "".join(parts) + dots, "Toile repeat")

MOTIFS = {"mark": mark, "dress-form": lambda: svg("26 22 68 142", dress_form(), "Dress form"),
          "shears": shears, "spool": spool, "thimble": thimble, "tape-measure": tape, "rose-sprig": sprig,
          "rule": rule, "repeat": repeat}

TS_HEADER = """// Generated by design-system/motifs/motifs.py. Do not edit.
// Engraved motifs for brand surfaces. Each is one SVG drawn in currentColor; ids start with "m-".
"""

def write_ts(path):
    names = [n for n in MOTIFS]
    lines = [TS_HEADER, "export const motifNames = " + repr(names).replace("'", '"') + " as const;",
             "export type MotifName = (typeof motifNames)[number];", "",
             "export const motifSvg: Record<MotifName, string> = {"]
    for n in names:
        txt = MOTIFS[n]().replace("\\", "\\\\").replace("`", "\\`").replace("${", "\\${")
        lines.append(f'  "{n}": `{txt}`,')
    lines.append("};")
    Path(path).write_text("\n".join(lines) + "\n")

def write_assets(out, ink):
    """Files for places that cannot set currentColor (an <img>, a Figma import): a fixed ink."""
    out = Path(out)
    out.mkdir(parents=True, exist_ok=True)
    for name, fn in MOTIFS.items():
        txt = fn().replace('stroke="currentColor"', f'stroke="{ink}"', 1)
        (out / f"{name}.svg").write_text(txt + "\n")

if __name__ == "__main__":
    import argparse
    ap = argparse.ArgumentParser()
    ap.add_argument("out", nargs="?", default=".", help="folder for one SVG per motif (currentColor)")
    ap.add_argument("--ts", help="write the TypeScript module for @toile/ui here")
    ap.add_argument("--assets", help="write fixed-ink SVG files here")
    ap.add_argument("--ink", default="#1f2f6a", help="ink for --assets")
    a = ap.parse_args()
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    for name, fn in MOTIFS.items():
        (out / f"{name}.svg").write_text(fn() + "\n")
    if a.ts:
        write_ts(a.ts)
    if a.assets:
        write_assets(a.assets, a.ink)
    print("wrote", ", ".join(MOTIFS))
