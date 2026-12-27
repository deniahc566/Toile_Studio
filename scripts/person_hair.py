"""The person's hair (v2 tickets 22, 45), made by `make-person.py`.

Under each style lies a card hair of MakeHuman's data (CC0): `short04`, brushed back, for the
women's styles and `short01` for the man's cut. Their textures are recolored, faded where a cut
is faded and wiped where nothing reads them. Toile's own on top of them: the low bun (two locks
wound into a coil), the ponytail's tail, the hair that is swept into either, fine hairs along the
hairline, the strand textures of all these, and the scalp's color under the hair (read from the
cards themselves, so that it ends where the hair ends). Metres, y up, the face toward +z.
"""

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

# The card hair under each style, and the styles of each kind.
CARDS = {"female": "short04", "male": "short01"}
# The texture's side. The women's card texture leaves its lower corners free: there lie the
# strands made here, as (x0, y0, x1, y1) in parts of the image from its top left.
SIZE = 1024
ROPE = (0.006, 0.655, 0.101, 0.995)  # opaque, for what is wound or tied
LOCK = (0.111, 0.655, 0.206, 0.995)  # single strands at the sides and the tips
WISP = (0.840, 0.655, 0.994, 0.995)  # a few fine hairs
# The hair's colors, dark to light.
DARK, MID, HIGH = (np.array(c) / 255 for c in ((20, 13, 11), (50, 33, 25), (112, 80, 57)))


def smoothstep(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-12)


def direction(azimuth, elevation):
    """The unit vector at `azimuth` (0: the face, toward +x) and `elevation`, degrees."""
    a, e = np.radians(azimuth), np.radians(elevation)
    return np.stack([np.sin(a) * np.cos(e), np.sin(e), np.cos(a) * np.cos(e)], -1)


class Head:
    """The head's surface around its middle: how far the scalp is in every direction, and after
    `add` how far the hair on it is."""

    AZIMUTHS, ELEVATIONS = 180, 90

    def __init__(self, positions, tris, eye_y, kind):
        """`tris`: the head's triangles without the ears."""
        used = positions[np.unique(tris)]
        top = used[used[:, 1] > eye_y]
        self.center = np.array([0.0, eye_y + 0.012, (top[:, 2].min() + top[:, 2].max()) / 2])
        self.eye_y = eye_y
        self.kind = kind
        cover, far = self.sphere(positions[tris])
        # A direction through a hole (where an ear was, or under the chin): the neighbours'.
        for _ in range(60):
            empty = cover <= 0
            if not empty.any():
                break
            near = np.stack([np.roll(far, k, axis) for axis in (0, 1) for k in (1, -1)])
            have = near > 0
            far = np.where(empty & have.any(0), (near * have).sum(0) / np.maximum(have.sum(0), 1), far)
            cover = np.where(far > 0, 1.0, 0.0)
        self.radius = far
    def cells(self, d):
        a = (np.arctan2(d[..., 0], d[..., 2]) + np.pi) / (2 * np.pi) * self.AZIMUTHS
        e = (np.arcsin(np.clip(d[..., 1], -1, 1)) + np.pi / 2) / np.pi * (self.ELEVATIONS - 1)
        return a, e

    def sphere(self, corners, alpha=None):
        """What the triangles `corners` cover as seen from the middle: (the largest alpha, the
        farthest distance) in each cell of azimuth and elevation. `alpha(k, w1, w2)`: the alpha
        of points of triangle `k`."""
        cover = np.zeros((self.AZIMUTHS, self.ELEVATIONS))
        far = np.zeros_like(cover)
        for k, (a, b, c) in enumerate(corners):
            longest = max(np.linalg.norm(b - a), np.linalg.norm(c - a), np.linalg.norm(c - b))
            n = int(longest / 0.0012) + 2
            i, j = np.meshgrid(np.arange(n + 1), np.arange(n + 1))
            keep = i + j <= n
            w1, w2 = i[keep] / n, j[keep] / n
            q = a + (b - a) * w1[:, None] + (c - a) * w2[:, None] - self.center
            r = np.linalg.norm(q, axis=1)
            x, y = self.cells(q / r[:, None])
            x, y = x.astype(int) % self.AZIMUTHS, np.clip(np.round(y).astype(int), 0, self.ELEVATIONS - 1)
            value = np.ones(len(r)) if alpha is None else alpha(k, w1, w2)
            np.maximum.at(cover, (x, y), value)
            np.maximum.at(far, (x, y), np.where(value > 0.3, r, 0))
        return cover, far

    def look(self, table, d):
        """`table`, over the cells, at the directions `d` (between the cells)."""
        a, e = self.cells(d)
        a, e = a - 0.5, np.clip(e, 0, self.ELEVATIONS - 1.001)
        i, j = np.floor(a).astype(int), e.astype(int)
        fa, fe = a - i, e - j
        i0, i1 = i % self.AZIMUTHS, (i + 1) % self.AZIMUTHS
        return (
            table[i0, j] * (1 - fa) * (1 - fe) + table[i1, j] * fa * (1 - fe)
            + table[i0, j + 1] * (1 - fa) * fe + table[i1, j + 1] * fa * fe
        )

    def point(self, d, off=0.0):
        return self.center + d * (self.look(self.radius, d) + off)[..., None]


def around(table, times):
    """A table over the sphere's cells, smoothed."""
    for _ in range(times):
        table = 0.5 * table + 0.125 * sum(np.roll(table, k, axis) for axis in (0, 1) for k in (1, -1))
    return table


# ---- The meshes -------------------------------------------------------------------------------


def mesh(p, uv, tris):
    tris = np.asarray(tris)
    return {"p": np.asarray(p, float), "uv": np.asarray(uv, float), "tris": tris, "uvt": tris.copy()}


def join(*meshes):
    out = mesh(np.zeros((0, 3)), np.zeros((0, 2)), np.zeros((0, 3), int))
    for b in meshes:
        out = {
            "p": np.concatenate([out["p"], b["p"]]),
            "uv": np.concatenate([out["uv"], b["uv"]]),
            "tris": np.concatenate([out["tris"], b["tris"] + len(out["p"])]),
            "uvt": np.concatenate([out["uvt"], b["uvt"] + len(out["uv"])]),
        }
    return out


def grid_tris(rows, columns):
    tris = []
    for i in range(rows - 1):
        for j in range(columns - 1):
            a = i * columns + j
            b, c, d = a + 1, a + columns, a + columns + 1
            tris += [(a, b, d), (a, d, c)]
    return tris


def place(box, across, along):
    """Texture coordinates (v up) of the strip `box`: `across` and `along` from 0 to 1."""
    x0, y0, x1, y1 = box
    return np.stack([x0 + (x1 - x0) * across, 1 - (y0 + (y1 - y0) * along)], -1)


def ribbon(path, out, width, box, along=(0.0, 1.0), bulge=0.0, n=3):
    """A lock along `path`, flat against the way `out` of each point, rounded by `bulge`."""
    path = np.asarray(path, float)
    out = unit(np.broadcast_to(np.asarray(out, float), path.shape))
    across = unit(np.cross(out, np.gradient(path, axis=0)))
    width = np.broadcast_to(width, len(path))
    s = np.linspace(-1, 1, n)[None, :, None]
    p = path[:, None] + across[:, None] * s * width[:, None, None] / 2 + out[:, None] * bulge * (1 - s * s)
    t = np.linspace(along[0], along[1], len(path))
    u, v = np.meshgrid(np.linspace(0, 1, n), t)
    return mesh(p.reshape(-1, 3), place(box, u, v).reshape(-1, 2), grid_tris(len(path), n))


def tube(path, radius, box, twist=0.0, sides=8, along=(0.02, 0.98)):
    """A round lock along `path`, its strands winding around it `twist` times."""
    path = np.asarray(path, float)
    radius = np.broadcast_to(radius, len(path))
    way = unit(np.gradient(path, axis=0))
    side = np.cross(way[0], [0.3, 1.0, 0.2])
    frames = []
    for w in way:  # carried along the path, so that it does not spin
        side = unit(side - w * (side @ w))
        frames.append((side, np.cross(w, side)))
    a = np.array([f[0] for f in frames])[:, None]
    b = np.array([f[1] for f in frames])[:, None]
    t = np.linspace(0, 1, len(path))
    turn = (np.arange(sides + 1) / sides * 2 * np.pi)[None, :] + 2 * np.pi * twist * t[:, None]
    p = path[:, None] + radius[:, None, None] * (np.cos(turn)[..., None] * a + np.sin(turn)[..., None] * b)
    u = 1 - np.abs(np.arange(sides + 1) / sides * 2 - 1)
    u, v = np.meshgrid(u, np.linspace(along[0], along[1], len(path)))
    tris = [t[::-1] for t in grid_tris(len(path), sides + 1)]
    return mesh(p.reshape(-1, 3), place(box, u, v).reshape(-1, 2), tris)


def bezier(points, n):
    s = np.linspace(0, 1, n)[:, None]
    p = [np.asarray(q, float)[None] for q in points]
    while len(p) > 1:
        p = [a + (b - a) * s for a, b in zip(p, p[1:])]
    return p[0]


def swept_into(head, hair, pole, tie, ring, seed):
    """The hair that runs into what is gathered at `tie`: one sheet on the cap from all around
    the direction `pole`, its strands beginning one after another, so that it grows out of the
    cap's own."""
    rng = np.random.default_rng(seed)
    e1 = unit(np.cross([0.0, 1.0, 0.0], pole))
    e2 = np.cross(pole, e1)
    columns, rows = 73, 14
    turn = np.arange(columns) / (columns - 1) * 2 * np.pi
    t = np.linspace(0, 1, rows)[:, None]
    # Shorter at the sides (a lock that leaves the head there shows as a strap) and under
    # (the nape is near).
    reach = np.radians(58 - 16 * np.abs(np.cos(turn)) - 34 * np.maximum(-np.sin(turn), 0))
    angle = reach + (np.radians(15) - reach) * t
    swirl = turn + 0.35 * (1 - t)
    side = e1 * np.cos(swirl)[..., None] + e2 * np.sin(swirl)[..., None]
    d = unit(pole * np.cos(angle)[..., None] + side * np.sin(angle)[..., None])
    on_hair = head.center + d * (head.look(hair, d) + 0.0004 + 0.001 * smoothstep(0.2, 0.7, t))[..., None]
    end = tie + (e1 * np.cos(turn)[:, None] + e2 * np.sin(turn)[:, None]) * ring
    blend = smoothstep(0.6, 1.0, t)[..., None]
    p = on_hair * (1 - blend) + end * blend
    # The strip's strands, nine times around, there and back.
    u = 1 - np.abs((np.arange(columns) / 8) % 2 - 1)
    u = np.broadcast_to(u, p.shape[:2])
    # Far along the strip, where it is all hair, before the sheet leaves the head: half clear
    # strands over the background under a bun were pale slivers.
    along = np.interp(t, [0, 0.25, 0.5, 1], [0.02, 0.22, 0.86, 0.96])
    v = np.broadcast_to(along + rng.uniform(0, 0.12, columns)[None, :] * (1 - t), p.shape[:2])
    return mesh(p.reshape(-1, 3), place(LOCK, u, v).reshape(-1, 2), grid_tris(rows, columns))


def coil(center, axis):
    """A low bun: two locks twisted together and wound flat, on a core that shows no gap."""
    a = unit(np.asarray(axis, float))
    e2 = unit(np.array([0.0, 1.0, 0.0]) - a * a[1])
    e1 = np.cross(e2, a)
    frame = np.stack([e1, e2, a])
    # The core: a flat dome.
    polar, turn = np.meshgrid(np.linspace(0.05, 2.4, 10), np.linspace(0, 2 * np.pi, 25), indexing="ij")
    core = np.stack(
        [0.039 * np.sin(polar) * np.cos(turn + polar), 0.036 * np.sin(polar) * np.sin(turn + polar), 0.019 * np.cos(polar)], -1
    )
    across = 1 - np.abs((turn / (2 * np.pi) * 6) % 2 - 1)
    parts = [mesh((center + core @ frame).reshape(-1, 3), place(ROPE, across, polar / 2.4).reshape(-1, 2), grid_tris(10, 25))]
    n = 80
    t = np.linspace(0, 1, n)
    angle = -2.2 + 2 * np.pi * 1.95 * t
    r = 0.041 * (1 - 0.78 * t**1.15)
    lift = -0.002 + 0.024 * t**0.9
    # The way out of the coil and along its axis, to wind the two locks about its line.
    radial = np.cos(angle)[:, None] * e1 + np.sin(angle)[:, None] * e2
    line = center + radial * r[:, None] + a * lift[:, None]
    thick = 0.0122 * smoothstep(-0.05, 0.3, t) * (1 - 0.6 * smoothstep(0.72, 1.0, t))
    for k in (0, 1):
        wind = 2 * np.pi * (3.4 * t + k / 2)
        path = line + (radial * np.cos(wind)[:, None] + a * np.sin(wind)[:, None]) * (0.42 * thick)[:, None]
        parts.append(tube(path, thick * 0.86, ROPE, twist=1.1, sides=9))
    return join(*parts)


def baby_hairs(head, hair, cover, seed, count):
    """Short fine hairs along the hairline at the forehead, the temples and the nape: each begins
    in the hair and ends on the skin."""
    rng = np.random.default_rng(seed)
    parts = []
    made = 0
    for _ in range(6000):
        if made == count:
            break
        # A way down from the hair: from the crown forward, or toward the nape.
        nape = rng.uniform() < 0.2
        az = rng.uniform(150, 210) if nape else rng.uniform(-68, 68)
        el = np.linspace(-20, -60, 90) if nape else np.linspace(80, -5, 170)
        d = direction(np.full_like(el, az), el)
        out = np.flatnonzero(head.look(cover, d) < 0.45)
        if not len(out) or out[0] < 6:
            continue
        line = el[out[0]]
        sign = -1 if nape else 1
        start = line + sign * rng.uniform(2.0, 6.0)
        end = line - sign * rng.uniform(0.0, 3.5)
        t = np.linspace(0, 1, 5)
        az_at = az + rng.uniform(-7, 7) * t**2
        d = direction(az_at, start + (end - start) * t)
        off = np.maximum(head.look(hair, d) - head.look(head.radius, d), 0) * (1 - t) + 0.0007
        path = head.point(d, off)
        parts.append(ribbon(path, d, rng.uniform(0.004, 0.008) * (1 - 0.6 * t), WISP, (0.1, 0.9), n=2))
        made += 1
    return join(*parts)


def pitch(head, m, degrees):
    """The card turned forward about the line through the ears: the hairline comes down the
    forehead and the nape goes up."""
    c, s = np.cos(np.radians(degrees)), np.sin(np.radians(degrees))
    turn = np.array([[1, 0, 0], [0, c, s], [0, -s, c]])
    m["p"] = head.center + (m["p"] - head.center) @ turn
    return m


def main_piece(m):
    """The mesh's largest piece alone: without the loose strips over it, whose edges showed as
    dark wires beside the head."""
    group = np.arange(len(m["p"]))

    def root(i):
        while group[i] != i:
            group[i] = group[group[i]]
            i = group[i]
        return i

    for t in m["tris"]:
        for a in t[1:]:
            group[root(a)] = root(t[0])
    of = np.array([root(i) for i in range(len(group))])[m["tris"][:, 0]]
    pieces, counts = np.unique(of, return_counts=True)
    keep = of == pieces[counts.argmax()]
    return {**m, "tris": m["tris"][keep], "uvt": m["uvt"][keep]}


def welded(m, near=0.0015):
    """The points of the mesh that nearly meet (the two halves of a card at its seam) drawn to
    one place, or a crack shows along the seam."""
    p = m["p"]
    group = np.arange(len(p))
    for start in range(0, len(p), 500):
        close = np.linalg.norm(p[start : start + 500, None] - p[None], axis=2) < near
        group[start : start + 500] = close.argmax(1)
    for _ in range(4):
        group = group[group]
    count = np.bincount(group, minlength=len(p))[:, None]
    total = np.zeros_like(p)
    np.add.at(total, group, p)
    return {**m, "p": total[group] / count[group]}


def rounder(head, m):
    """Each triangle cut in four, the new points as far from the head's middle as the ends of
    their edge (not on its chord): the card's outline is no longer a polygon."""
    out = {}
    for points, faces in (("p", "tris"), ("uv", "uvt")):
        values, made, tris = list(m[points]), {}, []

        def middle(a, b):
            key = (min(a, b), max(a, b))
            if key not in made:
                q = (m[points][a] + m[points][b]) / 2
                if points == "p":
                    r = [np.linalg.norm(m[points][i] - head.center) for i in key]
                    q = head.center + unit(q - head.center) * sum(r) / 2
                made[key] = len(values)
                values.append(q)
            return made[key]

        for a, b, c in m[faces]:
            ab, bc, ca = middle(a, b), middle(b, c), middle(c, a)
            tris += [(a, ab, ca), (ab, b, bc), (ca, bc, c), (ab, bc, ca)]
        out[points], out[faces] = np.array(values), np.array(tris)
    return out


def lie_flat(head, m):
    """The cards close to the scalp low at the sides and the nape: a card that stands off there
    shows beside the head as pale single hairs."""
    r = m["p"] - head.center
    far = np.linalg.norm(r, axis=1)
    d = r / far[:, None]
    scalp = head.look(head.radius, d)
    front = smoothstep(0.55, 0.85, d[:, 2])
    # Pulled back hair lies close all over; the man's cut has its height on top.
    top = 0.035 if head.kind == "male" else 0.0065
    high = smoothstep(0.25, 0.8, d[:, 1])
    if head.kind == "male":
        # Short at the sides: no ledge of cards over the shaved temples.
        high = smoothstep(0.3, 0.9, d[:, 1]) * (1 - 0.6 * smoothstep(0.55, 0.85, np.abs(d[:, 0])))
    limit = 0.0012 + top * np.maximum(high, front)
    # And never under the scalp's skin, which would show through in flat patches. Where the
    # cards fade out they lie on the skin: their half clear strands, seen over the background
    # beside the neck, were pale slivers. (`cut` takes away what is all but gone.)
    gone = card_gone(head, d)
    low = 0.0012 - 0.0008 * smoothstep(0.0, 0.35, gone)
    limit = np.maximum(limit * (1 - smoothstep(0.0, 0.35, gone)), low)
    m["p"] = head.center + d * np.clip(far, scalp + low, scalp + limit)[:, None]
    return m


def card_gone(head, d):
    """How far the cards have faded out in the directions `d`. The man's go sooner beside the
    temples and over the ears, where a half clear card stands out past the skull and showed
    over the background as a pale patch: the skin's paint carries the fade there."""
    if head.kind == "female":
        return nape(d)
    side = smoothstep(0.62, 0.82, np.abs(d[..., 0]))
    # Over a good height, or the cards' end shows as a band.
    ends = 0.9 * side * smoothstep(0.52, 0.1, d[..., 1])
    return np.clip(np.maximum(fade(d) * (1 + 3 * side), ends), 0, 1)


def cut(head, m):
    """The cards without what has all but faded out."""
    d = unit(m["p"][m["tris"]].mean(1) - head.center)
    keep = card_gone(head, d) < (0.62 if head.kind == "male" else 0.45)
    if head.kind == "male":
        # Nor the cards that bridge the ears.
        keep &= off_ears(head, m["p"][m["tris"]].mean(1)) > 0.7
    return {**m, "tris": m["tris"][keep], "uvt": m["uvt"][keep]}


def build(head, proxies, styles):
    """The hair of each style and the texture they share: (meshes, texture)."""
    name = CARDS[head.kind]
    base = {key: proxies[name]["mesh"][key] for key in ("p", "uv", "tris", "uvt")}
    base = welded(main_piece(base))
    if head.kind == "female":
        base = pitch(head, base, 4.5)
    base = lie_flat(head, rounder(head, base))
    image = texture(head, base, proxies[name]["texture"])
    # What the card covers before any fade: the stubble goes on where it thins.
    read = Sampler(proxies[name]["texture"].convert("RGBA").resize((SIZE, SIZE)), base)
    cover, far = head.sphere(base["p"][base["tris"]], read)
    head.cover = around(cover, 2)
    # The hair's own surface: the farthest card, not under the scalp.
    head.hair = around(np.maximum(far, head.radius + 0.001), 2)
    base = cut(head, base)
    meshes = {}
    for style in styles:
        meshes[style] = STYLES[style](head, base)
    return meshes, image


def gathered_low(head, base):
    """A low bun at the nape, the default of the women."""
    pole = direction(180.0, -24.0)
    root = head.center + pole * head.look(head.hair, pole)
    axis = unit(pole * [1, 0.3, 1.0])
    center = root + axis * 0.014
    return join(
        base,
        swept_into(head, head.hair, pole, center, 0.026, 3),
        coil(center, axis),
        baby_hairs(head, head.hair, head.cover, 7, 90),
    )


def ponytail(head, base):
    """Tied low at the back of the head, the tail hanging."""
    pole = direction(180.0, -16.0)
    root = head.center + pole * head.look(head.hair, pole)
    tie = root + pole * 0.012
    side = unit(np.cross([0.0, 1.0, 0.0], pole))
    up = np.cross(pole, side)
    rng = np.random.default_rng(23)
    parts = [base, swept_into(head, head.hair, pole, root + pole * 0.008, 0.009, 13)]
    down = np.array([0.0, -1.0, 0.0])
    for k in range(26):
        angle = 2 * np.pi * k / 26 + rng.uniform(-0.2, 0.2)
        ring = np.sqrt(rng.uniform(0.05, 1))
        offset = side * np.cos(angle) * ring + up * np.sin(angle) * ring
        length = rng.uniform(0.19, 0.27)
        wide = rng.uniform(-0.012, 0.012)
        path = bezier(
            [
                root + offset * 0.006,
                tie + pole * 0.040 + offset * 0.022,
                tie + pole * 0.046 + offset * 0.042 + down * length * 0.45 + side * wide,
                tie + pole * (0.016 + 0.012 * rng.uniform()) + offset * 0.022 + down * length + side * wide * 2,
            ],
            18,
        )
        outward = unit(offset * 0.8 + pole * 0.6)
        if k % 2:
            s = np.linspace(0, 1, 18)
            parts.append(tube(path, 0.0062 * (1 - 0.82 * s**2), ROPE, twist=0.3, sides=5))
        else:
            s = np.linspace(0, 1, 18)
            parts.append(ribbon(path, outward, 0.024 * (1 - 0.4 * s**2), LOCK, (0.2, 1.0), bulge=0.004, n=4))
    # The tie: a lock wound around.
    turn = np.linspace(0, 2 * np.pi, 22)
    ring = tie + (side * np.cos(turn)[:, None] + up * np.sin(turn)[:, None]) * 0.0125
    parts.append(tube(ring, 0.0045, ROPE, twist=2.0, sides=6))
    parts.append(baby_hairs(head, head.hair, head.cover, 7, 90))
    return join(*parts)


def short_cut(head, base):
    """A short cut, faded at the sides and the nape."""
    return join(base, baby_hairs(head, head.hair, head.cover, 31, 70))


STYLES = {"bun": gathered_low, "ponytail": ponytail, "short": short_cut}


# ---- The scalp under the hair -----------------------------------------------------------------


def off_ears(head, where, size=1.0):
    """0 on the ears, 1 elsewhere: an oval about the middle of each ear."""
    apart = np.hypot((where[..., 1] - head.ear[1]) / 0.026, (where[..., 2] - head.ear[2]) / 0.017) / size
    return np.where(np.abs(where[..., 0]) > 0.05, smoothstep(0.85, 1.1, apart), 1.0)


def scalp(head, where, known):
    """How much hair color each texel of the head gets (`where`: its place): what the cards
    cover there, ending a little inside them and in fine grain."""
    r = where - head.center
    d = unit(r)
    cover = around(head.cover, 3)
    near = known & (np.linalg.norm(r, axis=-1) < head.look(head.radius, d) + 0.008)
    value = np.zeros(known.shape)
    value[near] = head.look(cover, d[near])
    # A grain about 2 mm coarse: a finer one does not show, and the skin's file doubles.
    coarse = np.random.default_rng(9).uniform(-1, 1, (known.shape[0] // 4, known.shape[1] // 4))
    grain = np.asarray(Image.fromarray(coarse.astype(np.float32), "F").resize(known.shape[::-1], Image.BILINEAR), float)
    out = smoothstep(0.35, 1.0, value + 0.12 * grain) * 0.85
    if head.kind == "male":
        # The stubble of the fade, under where the cards thin out.
        low = fade(d)
        stubble = smoothstep(0.3, 0.8, head.look(around(head.cover, 6), d))
        # Gone before the card's lower edge and the seam of the texture, or either shows as
        # a level line.
        thin = smoothstep(-0.08, -0.46, d[..., 1] + 0.04 * grain)
        # As dark as the cards where they end, so that no band shows there.
        dense = smoothstep(0.0, 0.2, card_gone(head, d)) * (1 - 0.3 * smoothstep(0.15, 0.75, low))
        out = np.maximum(out * (1 - 0.15 * low), stubble * dense) * (1 - thin)
        out = out * (0.93 + 0.07 * grain) * near
    out *= off_ears(head, where)
    # The head's part of the skin's texture ends at the nape, and the paint with it: it thins
    # out over 2.5 cm above that seam, or the seam shows as a level line.
    back = known & (np.abs(where[..., 0]) < 0.03) & (where[..., 2] < head.center[2] - 0.035)
    above = where[..., 1] - np.percentile(where[..., 1][back], 1) + 0.006 * grain
    out *= 1 - smoothstep(0.0, -0.4, d[..., 2]) * (1 - smoothstep(0.0, 0.018, above))
    out[~near] = 0
    return out


def fade(d):
    """1 where the man's cut is faded to the skin: low at the sides and the nape."""
    front = smoothstep(0.45, 0.8, d[..., 2])
    return smoothstep(0.34, -0.72, d[..., 1]) * (1 - front)


def nape(d):
    """1 under where hair that is pulled back ends at the nape."""
    return smoothstep(-0.45, -0.66, d[..., 1]) * smoothstep(0.1, -0.4, d[..., 2])


# ---- The textures -----------------------------------------------------------------------------


class Sampler:
    """The alpha of `image` at points of the triangles of `m`."""

    def __init__(self, image, m):
        self.alpha = np.asarray(image)[:, :, 3] / 255
        self.uv = m["uv"][m["uvt"]]

    def __call__(self, k, w1, w2):
        a, b, c = self.uv[k]
        q = a + (b - a) * w1[:, None] + (c - a) * w2[:, None]
        n = self.alpha.shape[0]
        x = np.clip((q[:, 0] * n).astype(int), 0, n - 1)
        y = np.clip(((1 - q[:, 1]) * n).astype(int), 0, n - 1)
        return self.alpha[y, x]


def color(tone):
    t = np.clip(tone, 0, 1)[..., None]
    return np.where(t < 0.55, DARK + (MID - DARK) * (t / 0.55), MID + (HIGH - MID) * ((t - 0.55) / 0.45))


def positions_of(m, size):
    """For each texel that a triangle of `m` reads, its place on the head (else nan)."""
    out = np.full((size, size, 3), np.nan)
    uv = m["uv"][m["uvt"]]
    xy = np.stack([uv[..., 0] * size, (1 - uv[..., 1]) * size], -1)
    for q, p in zip(xy, m["p"][m["tris"]]):
        lo = np.maximum(np.floor(q.min(0)).astype(int) - 1, 0)
        hi = np.minimum(np.ceil(q.max(0)).astype(int) + 1, size)
        area = (q[1, 0] - q[0, 0]) * (q[2, 1] - q[0, 1]) - (q[1, 1] - q[0, 1]) * (q[2, 0] - q[0, 0])
        if (hi <= lo).any() or abs(area) < 1e-9:
            continue
        xs, ys = np.meshgrid(np.arange(lo[0], hi[0]) + 0.5, np.arange(lo[1], hi[1]) + 0.5)
        w1 = ((xs - q[0, 0]) * (q[2, 1] - q[0, 1]) - (ys - q[0, 1]) * (q[2, 0] - q[0, 0])) / area
        w2 = ((q[1, 0] - q[0, 0]) * (ys - q[0, 1]) - (q[1, 1] - q[0, 1]) * (xs - q[0, 0])) / area
        inside = (w1 >= -0.02) & (w2 >= -0.02) & (w1 + w2 <= 1.02)
        at = p[0] + w1[..., None] * (p[1] - p[0]) + w2[..., None] * (p[2] - p[0])
        out[lo[1] : hi[1], lo[0] : hi[0]][inside] = at[inside]
    return out


def texture(head, m, source):
    """The card texture in the hair's color, only where the cards read it, faded for the man,
    and for the women with the strands made here in its free corners."""
    rgba = np.asarray(source.convert("RGBA").resize((SIZE, SIZE), Image.LANCZOS), float) / 255
    light = rgba[:, :, :3].mean(2)
    alpha = rgba[:, :, 3].copy()
    where = positions_of(m, SIZE)
    read = ~np.isnan(where[:, :, 0])
    solid = read & (alpha > 0.5)
    low, high = np.percentile(light[solid], [3, 98])
    # The source's bright streaks, at full strength, read as thin patches on the crown.
    tone = np.clip((light - low) / (high - low), 0, 1) ** 1.3 * (0.75 if head.kind == "female" else 0.68)
    wide = Image.fromarray(read.astype(np.uint8) * 255).filter(ImageFilter.MaxFilter(5))
    alpha *= np.asarray(wide) / 255
    place_of = np.nan_to_num(where)
    d = unit(place_of - head.center)
    grain = np.random.default_rng(4).uniform(0, 1, alpha.shape)
    gone = np.where(read, card_gone(head, d), 0.0)
    # Gone before the cards end (`cut`).
    fast = 1.6 if head.kind == "male" else 2.4
    alpha *= np.clip(1.05 - fast * gone + 0.4 * (grain - 0.5) * smoothstep(0.0, 0.3, gone), 0, 1)
    # (Hers a little wider: her cards pass behind the ears, and their corners stood out there.)
    alpha *= np.where(read, off_ears(head, place_of, 1.35 if head.kind == "female" else 1.0), 1.0)
    rgb = color(tone)
    if head.kind == "female":
        for box, (strip, a) in zip((ROPE, LOCK, WISP), made_strands()):
            x0, y0 = round(box[0] * SIZE) - 4, round(box[1] * SIZE) - 4
            h, w = a.shape
            rgb[y0 : y0 + h, x0 : x0 + w] = color(strip)
            alpha[y0 : y0 + h, x0 : x0 + w] = a
    # The transparent texels take the color of the strands, so that filtering mixes in nothing
    # else.
    rgb[alpha < 0.03] = color(np.array(0.25))
    out = np.concatenate([rgb, alpha[:, :, None]], -1)
    return Image.fromarray((np.clip(out, 0, 1) * 255 + 0.5).astype(np.uint8), "RGBA")


def strand_layer(size, strands, seed, width, length, wave, soft_sides=0.0, light=(0.0, 1.0)):
    """Fine strands down an image: (coverage, lightness), both 0..1."""
    w, h = size
    scale = 2
    rng = np.random.default_rng(seed)
    cover = Image.new("L", (w * scale, h * scale), 0)
    tone = Image.new("L", (w * scale, h * scale), 0)
    dc, dt = ImageDraw.Draw(cover), ImageDraw.Draw(tone)
    for _ in range(strands):
        if soft_sides:
            x0 = w * np.clip(rng.normal(0.5, soft_sides), 0.02, 0.98)
        else:
            x0 = rng.uniform(0, w)
        y0 = h * rng.uniform(*length[0])
        y1 = h * rng.uniform(*length[1])
        phase = rng.uniform(0, 6.3)
        amp = rng.uniform(*wave)
        ys = np.linspace(y0, y1, 24)
        xs = x0 + amp * np.sin(phase + ys / h * rng.uniform(3, 9))
        value = int(255 * rng.uniform(*light))
        thick = rng.uniform(*width)
        for i in range(len(ys) - 1):
            # Thinner toward both ends.
            t = (i + 0.5) / (len(ys) - 1)
            taper = min(1.0, 4 * min(t, 1 - t) + 0.25)
            line = max(1, round(thick * scale * taper))
            for dx in (-w, 0, w):  # it tiles to the sides
                seg = [((xs[i] + dx) * scale, ys[i] * scale), ((xs[i + 1] + dx) * scale, ys[i + 1] * scale)]
                dc.line(seg, fill=255, width=line)
                dt.line(seg, fill=value, width=line)
    cover = np.asarray(cover.resize((w, h), Image.LANCZOS), float) / 255
    tone = np.asarray(tone.resize((w, h), Image.LANCZOS), float) / 255
    tone = np.where(cover > 0.02, tone / np.maximum(cover, 0.02), 0)
    return cover, np.clip(tone, 0, 1)


def made_strands():
    """The three strips made here, each (tone, alpha), 4 texels wider than their boxes on every
    side so that a smaller level of the texture mixes in nothing else."""
    out = []
    for box, kind in ((ROPE, "rope"), (LOCK, "lock"), (WISP, "wisp")):
        w = round((box[2] - box[0]) * SIZE) + 8
        h = min(round((box[3] - box[1]) * SIZE) + 8, SIZE - round(box[1] * SIZE) + 4)
        v = (np.arange(h) + 0.5) / h
        x = (np.arange(w) + 0.5) / w
        if kind == "wisp":
            cover, tone = strand_layer((w, h), 14, 6, (0.8, 1.4), ((0.0, 0.2), (0.7, 1.0)), (1.0, 7.0), 0.26, light=(0.15, 0.5))
            alpha = cover * (smoothstep(0.0, 0.12, v) * (1 - smoothstep(0.7, 1.0, v)))[:, None]
            out.append((tone, alpha))
            continue
        body_c, body_t = strand_layer((w, h), 160, 4, (0.8, 1.8), ((-0.1, 0.1), (0.9, 1.1)), (0.5, 2.5), light=(0.1, 0.6))
        fine_c, fine_t = strand_layer((w, h), 260, 5, (0.5, 1.1), ((-0.1, 0.5), (0.5, 1.1)), (0.5, 3.0), light=(0.3, 0.9))
        tone = body_t * body_c + 0.2 * (1 - body_c)
        tone = tone * (1 - 0.7 * fine_c) + fine_t * 0.7 * fine_c
        if kind == "rope":
            out.append((np.clip((tone - 0.3) * 1.15 + 0.25, 0, 1), np.ones((h, w))))
            continue
        sheet_c, sheet_t = strand_layer((w, h), 150, 8, (0.7, 1.6), ((0.0, 0.6), (0.9, 1.1)), (0.3, 2.0), light=(0.1, 0.75))
        tone = sheet_t * sheet_c + 0.3 * (1 - sheet_c)
        alpha = sheet_c * smoothstep(0.0, 0.12, v)[:, None]
        alpha = np.maximum(alpha, smoothstep(0.55, 0.85, v)[:, None] * 0.95)
        out.append((tone, alpha))
    return out
