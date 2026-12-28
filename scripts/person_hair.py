"""The person's hair (v2 tickets 22, 45 and 48), made by `make-person.py`: Toile's own, from the
head's shape.

Each style is a cap over the scalp with a rounded hairline, textured along the way its strands go
(from where the hair is gathered to the hairline), and what hangs from it: a wound bun, a
ponytail's tail, or short locks on top. All share one strand texture. Metres, y up, the face
toward +z.

The hairline, the man's fade and the ears are placed from the head's landmarks: the eyes'
height, the middle of the head and the middle of each ear. Of the sizes only the heights of
`FRONTS` scale with the crown's height over the eyes. `SIDE_LOCK`, `OVER_EAR` and `BACK` are
fixed metres, as are the ear's own size (`EAR`), the depth of the hairline's fade, the bun and
the ponytail.
"""

import numpy as np
from PIL import Image, ImageDraw

# The strand texture: the cap's strands (repeated CAP_TILES times around the head), a lock with
# soft sides and tips, and a strip of sparse fine hairs.
ATLAS = (1024, 1024)
CAP_U = (0.003, 0.747)
LOCK_U = (0.753, 0.872)
# The fine hairs' strip: nothing uses it now. It is still drawn, so that `hair.webp` stays the same.
WISP_U = (0.878, 0.998)
# The strip is mirrored from one tile to the next: no seam where two meet.
CAP_TILES = 4
# The part of the cap's strip, (u from, u to), that single hairs take their texture from.
ROPE = (0.012, 0.20)

# The cap's strands begin to thin this many times farther inside the hairline than their ends lie:
# a hairline that grows out of the skin, not an edge.
EDGE_REACH = 0.4

# The ear's half height and half depth, about its middle.
EAR = (0.029, 0.019)
# The crown's height over the eyes of the head the hairlines were drawn on.
CROWN = 0.110

# The hairline over the face: (degrees from the face's middle toward the side, height over the
# eyes in metres on a head `CROWN` high).
FRONTS = {
    # A rounded arch that comes down smoothly at the temples.
    "female": [(0, 0.0675), (14, 0.0660), (28, 0.0605), (39, 0.0520), (48, 0.0415), (55, 0.0305)],
    # The temple recedes in one soft curve, into the sideburn.
    "male": [(0, 0.0525), (12, 0.0550), (24, 0.0620), (34, 0.0665), (42, 0.0635), (49, 0.0520), (55, 0.0390), (60, 0.0250)],
}
# Down the temple before the ear: (degrees before the ear's front, height over the ear's middle).
SIDE_LOCK = {
    "female": [(-10, 0.031), (-5, 0.024), (-1, 0.025), (3, 0.033)],
    "male": [(-2, 0.018), (1, 0.011), (3, 0.028)],
}
OVER_EAR = {"female": 0.0325, "male": 0.0335}
# Behind the ear down to the nape: (part of the way from the ear's back to the neck's middle
# behind, height over the eyes).
BACK = {
    "female": [(0.14, 0.004), (0.28, -0.024), (0.45, -0.050), (0.62, -0.063), (0.82, -0.064), (1.0, -0.060)],
    "male": [(0.14, 0.001), (0.28, -0.028), (0.45, -0.052), (0.64, -0.065), (0.84, -0.068), (1.0, -0.062)],
}


def smoothstep(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-12)


def direction(azimuth, elevation):
    """The unit vector at `azimuth` (0: the face, toward +x) and `elevation`, radians."""
    c = np.cos(elevation)
    return np.stack([np.sin(azimuth) * c, np.sin(elevation), np.cos(azimuth) * c], -1)


class Head:
    """The head's surface around its middle: how far it is in every direction."""

    AZIMUTHS, ELEVATIONS = 144, 72

    def __init__(self, positions, tris, eye_y, kind, ear):
        """`tris`: the head's triangles without the ears. `ear`: the middle of the left one."""
        used = positions[np.unique(tris)]
        top = used[used[:, 1] > eye_y]
        self.center = np.array([0.0, eye_y + 0.012, (top[:, 2].min() + top[:, 2].max()) / 2])
        self.eye_y = eye_y
        self.kind = kind
        self.ear = np.asarray(ear, float)
        self.crown = used[:, 1].max() - eye_y
        az = np.linspace(-np.pi, np.pi, self.AZIMUTHS + 1)[:-1]
        el = np.linspace(-np.pi / 2, np.pi / 2, self.ELEVATIONS)
        a, e = np.meshgrid(az, el, indexing="ij")
        rays = direction(a, e).reshape(-1, 3)
        t = positions[tris] - self.center
        v0, e1, e2 = t[:, 0], t[:, 1] - t[:, 0], t[:, 2] - t[:, 0]
        s = -v0
        q = np.cross(s, e1)
        far = np.zeros(len(rays))
        for start in range(0, len(rays), 256):
            d = rays[start : start + 256]
            h = np.cross(d[:, None, :], e2[None])
            det = np.einsum("tk,rtk->rt", e1, h)
            inv = 1 / np.where(np.abs(det) > 1e-12, det, 1e30)
            u = np.einsum("tk,rtk->rt", s, h) * inv
            v = (d @ q.T) * inv
            hit = (u >= -1e-6) & (v >= -1e-6) & (u + v <= 1 + 1e-6)
            length = np.einsum("tk,tk->t", e2, q)[None] * inv
            far[start : start + 256] = np.where(hit & (length > 0), length, 0).max(1)
        radius = far.reshape(self.AZIMUTHS, self.ELEVATIONS)
        # A ray through a hole (where an ear was, or under the chin): take the neighbours' share
        # of the ellipsoid nearest to the head. The head is narrowest where the ears are, and the
        # plain mean stood the hair a centimetre off it there.
        known = (radius > 0.02) & (e > -0.2)
        squares = rays.reshape(*radius.shape, 3) ** 2
        base = (squares @ np.linalg.lstsq(squares[known], radius[known] ** -2.0, rcond=None)[0]) ** -0.5
        share = np.where(radius > 0.02, radius / base, 0.0)
        for _ in range(60):
            empty = share <= 0.0
            if not empty.any():
                break
            near = np.stack([np.roll(share, k, axis) for axis in (0, 1) for k in (1, -1)])
            have = near > 0.0
            share = np.where(empty & have.any(0), (near * have).sum(0) / np.maximum(have.sum(0), 1), share)
        radius = share * base
        # Smooth: the hair does not take every bump of the scalp.
        smooth = radius
        for _ in range(14):
            # Over the top there is one point, whatever the azimuth, and nothing beyond it: with
            # the elevations taken round, the crown came to a tip.
            wide = np.pad(smooth, ((0, 0), (1, 1)), mode="edge")
            smooth = 0.5 * smooth + 0.125 * (np.roll(smooth, 1, 0) + np.roll(smooth, -1, 0) + wide[:, :-2] + wide[:, 2:])
            smooth[:, -1] = smooth[:, -1].mean()
        # Never inside the scalp.
        self.radius = np.maximum(smooth, radius)
        self.radius[:, -1] = self.radius[:, -1].mean()
        self.line = self._hairline()

    def at(self, d):
        """The scalp's distance from the middle in the directions `d`."""
        a = (np.arctan2(d[..., 0], d[..., 2]) + np.pi) / (2 * np.pi) * self.AZIMUTHS
        e = (np.arcsin(np.clip(d[..., 1], -1, 1)) + np.pi / 2) / np.pi * (self.ELEVATIONS - 1)
        i = np.floor(a).astype(int)
        j = np.clip(np.floor(e).astype(int), 0, self.ELEVATIONS - 2)
        fa, fe = a - i, np.clip(e - j, 0, 1)
        r = self.radius
        i0, i1 = i % self.AZIMUTHS, (i + 1) % self.AZIMUTHS
        return (
            r[i0, j] * (1 - fa) * (1 - fe) + r[i1, j] * fa * (1 - fe)
            + r[i0, j + 1] * (1 - fa) * fe + r[i1, j + 1] * fa * fe
        )

    def point(self, d, off=0.0):
        return self.center + d * (self.at(d) + off)[..., None]

    def _hairline(self):
        """The hairline as directions on the left side, from the face's middle to the nape."""
        kind = self.kind
        reach = self.crown / CROWN
        ey, ez = self.ear[1], self.ear[2]
        turn = lambda z: np.degrees(np.arctan2(abs(self.ear[0]), z - self.center[2]))
        front, back = turn(ez + EAR[1]), turn(ez - EAR[1])
        before = front + SIDE_LOCK[kind][0][0]
        points = [(a, self.eye_y + h * reach) for a, h in FRONTS[kind] if a < before - 2]
        points += [(front + a, ey + h) for a, h in SIDE_LOCK[kind]]
        points += [((front + back) / 2, ey + OVER_EAR[kind]), (back, ey + OVER_EAR[kind] - 0.006)]
        points += [(back + (180 - back) * t, self.eye_y + h) for t, h in BACK[kind]]
        angles, heights = zip(*points)
        assert np.all(np.diff(angles) > 0), angles
        az = np.radians(np.linspace(0, 180, 721))
        y = np.interp(np.degrees(az), angles, heights)
        if kind == "male":
            # No corner where the straight parts of the line meet.
            bell = np.exp(-0.5 * (np.arange(-48, 49) / 18.0) ** 2)
            soft = np.convolve(np.pad(y, 48, mode="edge"), bell / bell.sum(), mode="valid")
            y += (soft - y) * (1 - smoothstep(58, 70, np.degrees(az)))
        # Not ruled: a little irregular over the face.
        uneven = 1 - smoothstep(40, 55, np.degrees(az))
        amount, fine, seed = (0.0030, 0.0022, 57) if kind == "male" else (0.0009, 0.0009, 61)
        y += amount * uneven * np.interp(np.degrees(az), np.arange(0, 185, 5), noise(37, seed, 0))
        y += fine * uneven * np.interp(np.degrees(az), np.arange(0, 182, 2), noise(91, seed + 1, 0))
        el = np.linspace(-np.pi / 2 + 0.01, np.pi / 2 - 0.01, 600)
        out = []
        for a, want in zip(az, y):
            d = direction(np.full_like(el, a), el)
            height = self.point(d)[:, 1]
            # The lowest elevation at and over which the scalp is above the line.
            below = np.flatnonzero(height < want)
            k = min(below[-1] + 1, len(el) - 1) if len(below) else 0
            out.append(el[k])
        out = np.array(out)
        for _ in range(5):
            out[1:-1] = 0.25 * out[:-2] + 0.5 * out[1:-1] + 0.25 * out[2:]
        self.line_azimuth, self.line_elevation = az, out
        return direction(az, out)

    def inside(self, d):
        """The angle from the direction `d` to the hairline, radians: positive in the hair."""
        d = np.asarray(d, float)
        flat = d.reshape(-1, 3)
        left = np.abs(flat) * [1, 0, 0] + flat * [0, 1, 1]
        best = np.concatenate(
            [np.arccos(np.clip((left[i : i + 2000] @ self.line.T).max(1), -1, 1)) for i in range(0, len(left), 2000)]
        )
        az = np.abs(np.arctan2(flat[:, 0], flat[:, 2]))
        over = np.arcsin(np.clip(flat[:, 1], -1, 1)) > np.interp(az, self.line_azimuth, self.line_elevation)
        return np.where(over, best, -best).reshape(d.shape[:-1])


def mesh(p, uv, tris):
    tris = np.asarray(tris)
    return {"p": np.asarray(p, float), "uv": np.asarray(uv, float), "tris": tris, "uvt": tris.copy()}


def join(*meshes):
    out = meshes[0]
    for b in meshes[1:]:
        out = {
            "p": np.concatenate([out["p"], b["p"]]),
            "uv": np.concatenate([out["uv"], b["uv"]]),
            "tris": np.concatenate([out["tris"], b["tris"] + len(out["p"])]),
            "uvt": np.concatenate([out["uvt"], b["uvt"] + len(out["uv"])]),
        }
    return out


def grid_tris(rows, columns, base=0, flip=False):
    tris = []
    for i in range(rows - 1):
        for j in range(columns - 1):
            a = base + i * columns + j
            b, c, d = a + 1, a + columns, a + columns + 1
            tris += [(a, b, d), (a, d, c)] if not flip else [(a, d, b), (a, c, d)]
    return tris


def noise(n, seed, smooth=1):
    """`n` values around a circle in [-1, 1]."""
    v = np.random.default_rng(seed).uniform(-1, 1, n)
    for _ in range(smooth):
        v = 0.25 * np.roll(v, 1) + 0.5 * v + 0.25 * np.roll(v, -1)
    return v / np.abs(v).max()


# ---- The cap ----------------------------------------------------------------------------------


class Flow:
    """Where the hair is gathered or grows from, and coordinates around it: `alpha` the angle
    from there, `beta` the turn around it (0 toward the floor behind)."""

    def __init__(self, pole):
        self.pole = unit(np.asarray(pole, float))
        down = np.array([0.0, -1.0, 0.0])
        self.e1 = unit(down - self.pole * (down @ self.pole))
        self.e2 = np.cross(self.pole, self.e1)

    def direction(self, alpha, beta):
        around = np.cos(beta)[..., None] * self.e1 + np.sin(beta)[..., None] * self.e2
        return np.cos(alpha)[..., None] * self.pole + np.sin(alpha)[..., None] * around

    def beta(self, d):
        return np.arctan2(d @ self.e2, d @ self.e1)


def cap(head, flow, thickness, ridges, seed, clip, *, thin, margin=lambda d: 0.035, rows=40, reach=0.93, fade=0.2, steady=True,
        ends=False):
    """The cap: a grid from the flow's pole, cut along the hairline. `thickness(d, inside)`: how
    far off the scalp it lies. `ridges`: how deep its locks are (a part of the thickness).
    `thin(d)`: how much it thins out, 0 to 1. `fade`: how far inside the hairline the strands
    start to thin. `ends`: the strands' ends come exactly on the cut, so that no edge shows."""
    columns = 25
    total = CAP_TILES * (columns - 1)
    wave = noise(total, seed, 1)
    wide = noise(total, seed + 1, 4)
    pieces = []
    for tile in range(CAP_TILES):
        k = np.arange(columns) + tile * (columns - 1)
        beta = k / total * 2 * np.pi - np.pi
        alpha = np.linspace(0.02, np.pi * reach, rows)
        b, a = np.meshgrid(beta, alpha)
        d = flow.direction(a, b)
        inside = head.inside(d)
        lock = (0.65 * wave[k % total] + 0.55 * wide[k % total])[None, :]
        # The locks cross a little on their way: not the lines of a comb.
        off = thickness(d, inside) * (1 + ridges * lock * (0.6 + 0.4 * np.sin(a * 2.3 + lock * 3)))
        p = head.point(d, np.maximum(off, 0.0002 if ends else 0.0004))
        u = CAP_U[0] + (CAP_U[1] - CAP_U[0]) * np.arange(columns) / (columns - 1)
        u = np.broadcast_to(u[::-1] if tile % 2 else u, a.shape)
        # v: 0 at the pole, 1 at the hairline, whatever the way there.
        v = a / np.maximum(a + EDGE_REACH * np.maximum(inside, 0), 1e-6)
        # Away from the hairline the strands stay whole: the distance to the line has creases,
        # and the thinning end of the texture would show them.
        v = np.minimum(v, 1 - 0.16 * smoothstep(0.3 * fade, fade, inside))
        if not steady:
            # Gathered under a fade, far from most of the hairline: the strands end only near it.
            v = 0.80 - 0.66 * a / np.pi
            # Gently up to the ends' part, so that they are not pressed short, then into them.
            v = v + (0.84 - v) * (1 - smoothstep(fade, 3 * fade, inside))
            # Over the face the strands stay whole to nearer the line: sparse ones that stand off
            # the head show pale against a light ground.
            near = 1.3 * fade * (1 - 0.55 * smoothstep(0.1, 0.65, d[..., 2]))
            v = v + (1 - v) * (1 - smoothstep(0.0, near, inside))
        # Toward the single strands at the texture's end: the cap thins out there.
        gone = thin(d)
        if steady:
            v = v + (0.86 + 0.12 * gone - v) * smoothstep(0.0, 0.12, gone)
        else:
            # Gradual: toward the strands' ends, only as far as they are still dark.
            # `ends`: nearly to the strands' very end over the face, so that it thins into the
            # skin and has no dense edge.
            top = 0.935 + (0.05 * smoothstep(0.1, 0.65, d[..., 2]) if ends else 0.0)
            v = v + np.maximum(top - v, 0) * gone
        # Always growing on the way out: the strands' direction is read from it, and where it
        # turned back the light on the hair would flip.
        for row in range(1, rows if steady else 1):
            v[row] = np.maximum(v[row], v[row - 1] + 0.0015)
        m = mesh(p.reshape(-1, 3), np.stack([u, v], -1).reshape(-1, 2), grid_tris(rows, columns))
        pieces.append(m)
    out = join(*pieces)
    # Cut just outside the hairline (`margin`, radians): the texture's strands end there, one after the other.
    cut = lambda q: -(head.inside(unit(q - head.center)) + margin(unit(q - head.center)))
    out = clip(out, cut)
    if ends:
        d = unit(out["p"] - head.center)
        # The vertices on the cut: the texture's very end, where nothing of it is left. Between
        # the rows of the grid it would still be half there, and the cut would show as a line.
        edge = head.inside(d) + margin(d) <= 0.004
        out["uv"][out["uvt"][edge[out["tris"]]], 1] = 1.0
    return clip(out, lambda q: 1 - ear_reach(head, q))


def ear_reach(head, q):
    """Below 1 on an ear: the distance from its middle in its own half sizes (1 and more
    elsewhere)."""
    apart = np.hypot((q[..., 1] - head.ear[1]) / EAR[0], (q[..., 2] - head.ear[2]) / EAR[1])
    return np.where(np.abs(q[..., 0]) > 0.6 * abs(head.ear[0]), apart, 2.0)


# ---- Ribbons and locks ------------------------------------------------------------------------


def ribbon(path, across, width, u, v=(0.0, 1.0), bulge=0.0, *, out, n=5):
    """A lock along `path` (points), `width` wide (one number or one per point) along `across`,
    rounded by `bulge` toward `out`. Its texture: the strip `u` of the atlas, `v` along it."""
    path = np.asarray(path, float)
    across = unit(np.asarray(across, float))
    out = unit(np.asarray(out, float))
    width = np.broadcast_to(width, len(path))
    bulge = np.broadcast_to(bulge, len(path))
    p, uv = [], []
    for i in range(len(path)):
        for j in range(n):
            s = j / (n - 1) * 2 - 1
            p.append(path[i] + across[i] * s * width[i] / 2 + out[i] * bulge[i] * (1 - s * s))
            t = i / (len(path) - 1)
            uv.append((u[0] + (u[1] - u[0]) * (s + 1) / 2, v[0] + (v[1] - v[0]) * t))
    return mesh(p, uv, grid_tris(len(path), n))


def bun(center, axis):
    """A low bun, one rounded volume: locks wound round a core, from behind its rim to its middle."""
    rng = np.random.default_rng(5)
    a = unit(np.asarray(axis, float))
    up = np.array([0.0, 1.0, 0.0])
    e2 = unit(up - a * (up @ a))
    e1 = np.cross(e2, a)
    rx, ry, rz = 0.0374, 0.0323, 0.0252

    def at(polar, turn, lift=1.0):
        polar, turn = np.broadcast_arrays(polar, turn)
        return center + lift * (
            e1 * (rx * np.sin(polar) * np.cos(turn))[..., None]
            + e2 * (ry * np.sin(polar) * np.sin(turn))[..., None]
            + a * (rz * np.cos(polar))[..., None]
        )

    # The core, a little inside: no gap shows the head behind.
    polar = np.linspace(0.02, 2.6, 14)
    turn = np.linspace(0, 2 * np.pi, 29)
    t, q = np.meshgrid(turn, polar)
    core_p = at(q, t + q * 0.9, 0.86).reshape(-1, 3)
    core_uv = np.stack(
        [LOCK_U[0] + (LOCK_U[1] - LOCK_U[0]) * (0.25 + 0.5 * np.abs((t / (2 * np.pi) * 6) % 2 - 1)), 0.25 + 0.5 * q / 2.6], -1
    ).reshape(-1, 2)
    parts = [mesh(core_p, core_uv, grid_tris(14, 29, flip=True))]
    locks = 7
    for k in range(locks):
        start = 2 * np.pi * k / locks + rng.uniform(-0.15, 0.15)
        steps = 26
        s = np.linspace(0, 1, steps)
        polar = 2.15 - 1.95 * s + rng.uniform(-0.08, 0.08) * np.sin(np.pi * s)
        turn = start + 2 * np.pi * (0.62 + rng.uniform(-0.06, 0.06)) * s
        lift = 0.97 + 0.02 * k / locks + 0.05 * np.sin(np.pi * s)
        path = at(polar, turn, 1.0)
        path = center + (path - center) * lift[:, None]
        normal = unit((path - center) @ np.stack([e1, e2, a], 1) / np.array([rx, ry, rz])) @ np.stack([e1, e2, a])
        along = np.gradient(path, axis=0)
        across = unit(np.cross(normal, along))
        width = 0.0255 * np.sin(np.pi * (0.06 + 0.9 * s)) ** 0.6
        parts.append(
            ribbon(path, across, width, LOCK_U, (0.02, 0.98), bulge=0.0064 * np.sin(np.pi * s) ** 0.5, out=normal, n=7)
        )
    return join(*parts)


def strands(head, lines, seed):
    """Single hairs as narrow blades that end in a point: opaque, so that they hold in every view.
    `lines`: of each, the directions it runs through (from its root to its tip), its width at the
    root (m) and how far off the scalp it lies."""
    rng = np.random.default_rng(seed)
    p, uv, tris = [], [], []
    for directions, width, off in lines:
        d = unit(np.asarray(directions, float))
        path = head.point(d, off)
        across = unit(np.cross(d, np.gradient(path, axis=0)))
        n, base = len(path), len(p)
        u = rng.uniform(ROPE[0], ROPE[1] - 0.012)
        for i in range(n):
            v = 0.75 - 0.5 * i / (n - 1)
            half = across[i] * width / 2 * (1 - (i / (n - 1)) ** 2)
            if i < n - 1:
                p += [path[i] - half, path[i] + half]
                uv += [(u, v), (u + 0.01, v)]
            else:
                p.append(path[i])
                uv.append((u + 0.005, v))
        for i in range(n - 2):
            a = base + 2 * i
            tris += [(a, a + 1, a + 3), (a, a + 3, a + 2)]
        a = base + 2 * (n - 2)
        tris.append((a, a + 1, a + 2))
    return mesh(p, uv, tris)


def edge_hairs(head, comb, thickness, count, seed, span, reach, length, width, wild=1.0, zone=False):
    """The hairs that grow along the hairline over the face: each comes out of the skin and runs
    back the way the hair is combed, its own length, at its own angle, thicker on the skin in
    some places than in others. `span`: how far to each side (degrees). `reach`: how far
    (degrees) their ends lie outside the line and inside it. `length`, `width`: the least and
    the most (degrees, m). `wild`: how far they stray from the combing. `zone`: the ends are spread
    over the whole of `reach`, not gathered at the line."""
    rng = np.random.default_rng(seed)
    dense = noise(64, seed + 1, 1)
    bend = noise(64, seed + 2, 2)
    lines = []
    while len(lines) < count:
        turn = rng.uniform(-span, span)
        at = (turn + 180) / 360 * 64
        thick = np.interp(at * 2.3 % 64, np.arange(64), dense, period=64)
        if rng.uniform() > 0.6 + 0.4 * thick:
            continue
        az = np.radians(abs(turn))
        line = direction(np.radians(turn), np.interp(az, head.line_azimuth, head.line_elevation))
        back = unit(comb - line * (line @ comb))
        # Most ends lie close to the line; a few single hairs well outside it.
        out = np.radians(rng.triangular(-reach[1], 0.0, reach[0]))
        # Longer in one tuft than in the next.
        out *= 1.0 + 0.8 * np.interp(at * 3.7 % 64, np.arange(64), bend, period=64)
        if zone:
            # `reach` is the zone the fine ends are spread over: more of them, and thicker, deeper in.
            deep = rng.uniform() ** 0.65
            out = np.radians(reach[0] - (reach[0] + reach[1]) * deep) + np.radians(rng.normal(0, 0.6))
            wide = width[0] + (width[1] - width[0]) * deep * rng.uniform(0.5, 1.0)
        tip = unit(line * np.cos(out) - back * np.sin(out))
        back = unit(comb - tip * (tip @ comb))
        side = np.cross(tip, back)
        angle = wild * np.radians(13 * np.interp(at * 3 % 64, np.arange(64), bend, period=64) + rng.normal(0, 7))
        curl = wild * np.radians(rng.normal(0, 14))
        t = np.array([1.0, 0.45, 0.0])  # from the root to the tip
        long = np.radians(length[0] + (length[1] - length[0]) * rng.uniform() ** 1.6) + max(out, 0.0)
        way = np.cos(angle + curl * t)[:, None] * back + np.sin(angle + curl * t)[:, None] * side
        d = unit(np.cos(long * t)[:, None] * tip + np.sin(long * t)[:, None] * way)
        # On the cap where the hair is, on the skin at the end.
        over = np.maximum(thickness(d, head.inside(d)), 0.0002)
        off = 0.0002 + over * smoothstep(0.0, 0.5, t) + rng.uniform(0.0, 0.0005) * t
        if zone:
            # Under the cap, not across its grain: they show where it is thin.
            off = 0.0002 + np.minimum(0.4 * over, 0.0005) * smoothstep(0.0, 0.5, t)
        off[-1] = 0.0002
        lines.append((d, wide if zone else rng.uniform(*width), off))
    return strands(head, lines, seed + 3)


# ---- The styles -------------------------------------------------------------------------------

# Where the hair of each style goes to: azimuth and elevation from the head's middle, degrees.
FLOWS = {"bun": (180, -12), "ponytail": (180, 14), "short": (180, -22)}


def flow_of(style):
    azimuth, elevation = np.radians(FLOWS[style])
    return Flow(direction(azimuth, elevation))


def pulled_back(head, flow, pole, seed, clip):
    """The cap of hair pulled back: tight on the skull, and thinning into single strands along the
    face."""
    base = volume(flow, 0.0045, 0.0090, pole)
    uneven = noise(72, seed + 2, 1)

    def thin(d):
        face = smoothstep(0.1, 0.65, d[..., 2])
        turn = np.degrees(np.arctan2(d[..., 0], d[..., 2]))
        wide = 0.13 * (1 + 0.55 * np.interp(turn, np.linspace(-180, 180, 73)[:-1], uneven, period=360))
        return (1 - smoothstep(0.0, wide, head.inside(d))) * face

    hair = cap(head, flow, base, 0.025, seed, clip, rows=44, thin=thin, reach=0.985, fade=0.2,
               margin=lambda d: 0.008, ends=True)
    fine = edge_hairs(head, flow.pole, base, 520, 7, 57, (1.0, 3.5), (2.5, 9.0), (0.00007, 0.00024),
                      wild=0.4)
    return join(hair, fine)


def volume(flow, sides, crown, pole):
    """How far the cap lies off the scalp: nothing at the hairline, more on the crown."""

    def thickness(d, inside):
        up = np.clip(d[..., 1], 0, 1)
        front = smoothstep(-0.2, 0.7, d[..., 2])
        # Close to the skull at the ears and under them, widest well above them.
        side = 0.0022 + (sides - 0.0022) * smoothstep(0.05, 0.55, d[..., 1])
        full = side + (crown - sides) * up**2 * (0.75 + 0.25 * front)
        # Over the forehead it leaves the skin later: strands that stand off the edge show pale
        # against a light ground.
        rise = smoothstep(0.0, 0.22, inside) ** (0.7 + 0.7 * smoothstep(0.55, 0.85, d[..., 2]))
        near = smoothstep(0.02, 0.5, np.arccos(np.clip(d @ flow.pole, -1, 1)))
        # At least a millimetre off the scalp once inside the line: no skin through the cap.
        off = 0.0006 + 0.001 * smoothstep(-0.01, 0.05, inside) + (full * near + pole * (1 - near)) * rise
        # All but on the skin at the very edge of the forehead: seen past its outline, hair that
        # stands off it catches the light from inside and shows gray.
        close = smoothstep(0.55, 0.85, d[..., 2]) * (1 - smoothstep(0.01, 0.12, inside))
        return off * (1 - 0.8 * close)

    return thickness


def gathered_low(head, clip):
    """A low bun on the nape, the default of the women."""
    flow = flow_of("bun")
    hair = pulled_back(head, flow, 0.004, 11, clip)
    # Lower than the cap's pole: the hair runs into it from above, and the other end of the
    # strands' way (opposite the pole) stays under the hairline.
    d = direction(*np.radians((180, -24)))
    root = head.point(d, 0.004)
    axis = unit(d * [1, 0.3, 1.0])
    return join(hair, bun(root + axis * 0.017, axis))


def ponytail(head, clip):
    """Gathered at the back of the head, the tail hanging."""
    flow = flow_of("ponytail")
    hair = pulled_back(head, flow, 0.005, 17, clip)
    rng = np.random.default_rng(23)
    # The locks begin under the cap and leave it at the tie.
    root = head.point(flow.pole, -0.004)
    back = flow.pole
    side = unit(np.cross([0, 1, 0], back))
    up = np.cross(back, side)
    # One full tail: a soft core, locks over it that end at their own lengths, and a few loose
    # hairs at the end.
    parts = [hair]
    def middle(s):
        out = 0.050 * np.sin(np.clip(s * 2.2, 0, np.pi / 2)) + 0.012 * s
        drop = 0.25 * s**1.5 - 0.012 * np.sin(np.pi * np.clip(s * 2.5, 0, 1))
        return root + back[None, :] * out[:, None] - np.array([0, 1.0, 0]) * drop[:, None]

    def around(s, turn, lift=1.0, sway=0.0):
        """A point on the tail's outline (or `lift` times as far from its middle), and the way
        out of it there."""
        path = middle(s)
        along = unit(middle(s + 0.01) - middle(np.maximum(s - 0.01, 0.0)))
        outward = unit(back - along * (along @ back)[:, None])
        over = np.cross(along, outward)
        way = np.cos(turn)[..., None] * outward + np.sin(turn)[..., None] * over
        # Narrow at the tie, full below it, thinner to the end.
        full = np.interp(s, [0.0, 0.1, 0.32, 0.55, 0.8, 1.0, 1.3], [0.013, 0.024, 0.036, 0.032, 0.022, 0.007, 0.001])
        # Less deep than wide.
        deep = 1 - 0.25 * np.cos(turn) ** 2
        return path + way * (full * deep * lift)[..., None] + side * (sway * s**2)[..., None], way

    s = np.linspace(0.0, 0.88, 18)
    sides = 14
    turn = np.linspace(0, 2 * np.pi, sides + 1)
    # Drawn in to a point under the locks, so it shows no cut end.
    inner = 0.85 * (1 - 0.95 * smoothstep(0.45, 0.88, s))
    core = np.stack([around(s, np.full_like(s, a), inner)[0] for a in turn], 1)
    # The cap's strands, mirrored around.
    u = CAP_U[0] + (CAP_U[1] - CAP_U[0]) * 0.5 * (1 - np.abs((np.arange(sides + 1) / sides * 4) % 2 - 1))
    u, v = np.meshgrid(u, 0.12 + 0.68 * s / s[-1])
    parts.append(mesh(core.reshape(-1, 3), np.stack([u, v], -1).reshape(-1, 2), grid_tris(len(s), sides + 1, flip=True)))
    for k in range(25):
        start = 2 * np.pi * k / 25 + rng.uniform(-0.15, 0.15)
        end = rng.uniform(0.82, 1.14) if k % 3 else rng.uniform(0.6, 0.9)
        s = np.linspace(0.0, end, 13)
        twist = start + rng.uniform(-0.5, 0.5) * s
        lift = rng.uniform(0.9, 1.04) + (0.1 * rng.uniform() if k % 5 == 0 else 0.0) * s
        path, way = around(s, twist, lift, rng.uniform(-0.014, 0.014))
        across = unit(np.cross(way, np.gradient(path, axis=0)))
        width = rng.uniform(0.013, 0.019) * (1 - 0.72 * (s / end) ** 2)
        u0 = LOCK_U[0] + (LOCK_U[1] - LOCK_U[0]) * rng.uniform(0, 0.25)
        parts.append(ribbon(path, across, width, (u0, u0 + (LOCK_U[1] - LOCK_U[0]) * 0.75), (0.1, 1.0), bulge=0.0025, out=way, n=4))
    # Loose hairs: most near the end, a few from higher up.
    for k in range(56):
        end = rng.uniform(0.95, 1.24) if k % 5 else rng.uniform(0.5, 0.9)
        s = np.linspace(max(end - rng.uniform(0.3, 0.55), 0.04), end, 7)
        lift = rng.uniform(0.9, 1.0) + rng.uniform(0.0, 0.45) * ((s - s[0]) / (end - s[0])) ** 2
        path, way = around(s, rng.uniform(0, 2 * np.pi) + rng.uniform(-0.6, 0.6) * s, lift, rng.uniform(-0.02, 0.02))
        across = unit(np.cross(way, np.gradient(path, axis=0)))
        t = np.linspace(0, 1, 7)
        width = rng.uniform(0.0003, 0.0008) * (1 - t**2)
        u0 = rng.uniform(ROPE[0], ROPE[1] - 0.012)
        parts.append(ribbon(path, across, width, (u0, u0 + 0.01), (0.75, 0.25), out=way, n=2))
    # The tie.
    turn = np.linspace(0, 2 * np.pi, 25)
    path = root + back * 0.016 + side * (0.016 * np.cos(turn))[:, None] + up * (0.016 * np.sin(turn))[:, None]
    across = unit(np.broadcast_to(back, path.shape))
    parts.append(ribbon(path, across, 0.014, LOCK_U, (0.3, 0.7), bulge=0.004, out=unit(path - root - back * 0.016), n=4))
    return join(*parts)


def side_fade(d):
    """1 where a short cut is faded to the skin: low at the sides and the nape."""
    front = smoothstep(0.55, 0.85, d[..., 2])
    turn = np.arctan2(d[..., 0], d[..., 2])
    # The edge is lower at the middle of the back: not a level line around the head.
    low_middle = 0.3 * smoothstep(0.5, 1.0, -d[..., 2]) ** 1.3
    # The lower edge of the long hair goes up and down, more at the back.
    ragged = smoothstep(0.1, 0.6, -d[..., 2]) * (0.03 * np.sin(turn * 17 + 2) * np.sin(turn * 7) + 0.018 * np.sin(turn * 37 + 1))
    height = d[..., 1] - 0.09 * d[..., 2] + low_middle + ragged + 0.012 * np.sin(turn * 9) * np.sin(turn * 23 + 1) + 0.008 * np.sin(turn * 47)
    return smoothstep(0.50, -0.06, height) * (1 - front)


def short_cut(head, clip):
    """A short cut, brushed back: the hairline shows, some volume over the forehead, the sides
    and the nape short hair that fades into the scalp. Its strands go to a place under the fade:
    nothing meets on the crown."""
    flow = flow_of("short")

    def thickness(d, inside):
        up = smoothstep(0.3, 0.9, d[..., 1])
        front = smoothstep(0.2, 0.75, d[..., 2])
        # A rounded profile: highest a little in front of the top, falling to the crown.
        phi = np.arctan2(d[..., 2], d[..., 1])
        high = np.exp(-(((phi - 0.3) / 0.45) ** 2))
        full = 0.0014 + (0.0075 + 0.0085 * high) * up
        # Rising from the line, not hanging over it.
        rise = smoothstep(0.0, 0.08 + 0.34 * front, inside) ** (1 + 0.3 * front)
        # Flat on the head well before the fade: nothing stands out over the ears.
        fade = side_fade(d)
        lain = 1 - smoothstep(0.0, 0.3, fade)
        # Two millimetres off the scalp even where it lies flat (the skin came through there),
        # down to nothing at its lower edge: no step, no shadow line.
        flat = 0.0019 * smoothstep(-0.01, 0.06, inside) * (1 - smoothstep(0.45, 0.76, fade))
        return 0.0004 + flat * (1 - 0.7 * front * (1 - smoothstep(0.0, 0.12, inside))) + full * rise * lain

    # No cap below the fade. Toward that edge its strands end, one after another, over the
    # stubble that goes on from there.
    low = lambda q: (side_fade(unit(q - head.center)) - 0.76) * 0.05
    # Over the face too: the cap ends in single strands, not in an edge.
    thin = lambda d: np.maximum(
        smoothstep(0.3, 0.76, side_fade(d)),
        (1 - smoothstep(0.03, 0.18, head.inside(d))) * smoothstep(0.1, 0.65, d[..., 2]),
    )
    # Over the face the cap stops at the line: its faint ends showed pale against the light,
    # and the edge is the single hairs'.
    margin = lambda d: 0.035 - 0.070 * smoothstep(0.1, 0.65, d[..., 2])
    hair = clip(cap(head, flow, thickness, 0.022, 31, clip, rows=44, thin=thin, margin=margin, reach=0.985, fade=0.2, steady=False,
               ends=True), low)
    # Over 1 cm the hairline thins into the skin: toward the face fewer hairs, and finer.
    parts = [hair, edge_hairs(head, direction(np.pi, np.radians(50)), thickness, 800, 41, 54, (1.0, 6.5), (2.5, 9.0), (0.00007, 0.00026),
                              wild=0.45, zone=True)]
    rng = np.random.default_rng(43)
    # Locks brushed back over the front and the top: the grain of the cut. They lie well inside
    # the outline and the hairline.
    made = 0
    for _ in range(4000):
        if made == 80:
            break
        beta = rng.uniform(-np.pi, np.pi)
        far = np.linspace(0.3, 3.05, 120)
        d = flow.direction(far, np.full_like(far, beta))
        out = np.flatnonzero((head.inside(d) < 0.24) & (far > 0.8))
        if not len(out):
            continue
        end = far[out[0]] - rng.uniform(0.0, 0.25)
        start = end - rng.uniform(0.35, 0.65)
        t = np.linspace(0, 1, 7)
        alpha = end + (start - end) * t
        d = flow.direction(alpha, beta + rng.uniform(-0.08, 0.08) * (t - 0.5))
        if side_fade(d).max() > 0.15 or head.inside(d).min() < 0.2 or d[:, 1].min() < 0.45:
            continue
        made += 1
        off = thickness(d, head.inside(d)) + rng.uniform(0.0, 0.0004) * np.sin(np.pi * t)
        path = head.point(d, off)
        across = unit(np.cross(d, np.gradient(path, axis=0)))
        u0 = LOCK_U[0] + (LOCK_U[1] - LOCK_U[0]) * rng.uniform(0, 0.4)
        width = rng.uniform(0.003, 0.0065) * np.sin(np.pi * (0.1 + 0.85 * t))
        parts.append(ribbon(path, across, width, (u0, u0 + 0.06), (0.1, 0.9), bulge=0.0002, out=d, n=3))

    # The long hair ends strand by strand over the stubble, each at its own length.
    el = np.linspace(-0.9, 0.9, 600)
    lines = []
    for k in range(360):
        az = np.radians(57 + 246 * (k + rng.uniform()) / 360)
        d = direction(np.full_like(el, az), el)
        above = np.flatnonzero(side_fade(d) < 0.76)
        edge = el[above[0]]
        length = 0.14 * (1 + np.sin(az * 13) * np.sin(az * 5 + 1)) * rng.uniform(0.4, 1.0) + rng.uniform(0.0, 0.14)
        # Short before the ear: the side lock.
        length *= 0.45 + 0.55 * smoothstep(0.0, 0.6, -np.cos(az))
        ys = edge + np.linspace(rng.uniform(0.05, 0.1), -length, 3)
        turn = az + rng.normal(0, 0.025) * np.linspace(0, 1, 3)
        d = direction(turn, ys)
        if ear_reach(head, head.point(d)).min() < 1.15 or head.inside(d).min() < 0.02:
            continue
        lines.append((d, rng.uniform(0.0016, 0.003), np.array([0.0012, 0.001, 0.0006])))
    parts.append(strands(head, lines, 47))
    return join(*parts)


STYLES = {"bun": gathered_low, "ponytail": ponytail, "short": short_cut}


# ---- The scalp under the hair -----------------------------------------------------------------


def scalp(head, styles, where, known):
    """How much hair color each texel of the head gets (`where`: its place): all of it in the
    hair, thinning out in fine strokes at the hairline, along the way the hair goes."""
    r = where - head.center
    d = unit(r)
    out = np.zeros(known.shape)
    near = known & (np.linalg.norm(r, axis=-1) < head.at(d) + 0.006)
    inside = np.full(known.shape, -1.0)
    inside[near] = head.inside(d[near])
    flow = flow_of(styles[0])
    beta = flow.beta(d)
    rng = np.random.default_rng(9)
    fine = noise(2048, 9, 1)
    coarse = noise(2048, 10, 8)
    turn = (beta / (2 * np.pi) + 0.5) % 1.0
    n = np.interp(turn * 2048, np.arange(2048), fine) * 0.7 + np.interp(turn * 2048, np.arange(2048), coarse) * 0.5
    grain = rng.uniform(-1, 1, known.shape)
    if "short" in styles:
        front = smoothstep(0.3, 0.75, d[..., 2])
        reach = 0.16 + 0.12 * front
        # A sharper edge at the sides: the sideburn is narrow.
        reach = np.where(d[..., 2] > 0.55, reach, 0.05)
        out = 0.9 * smoothstep(-0.02, reach, inside + 0.03 * n + 0.016 * grain)
        # Faded sides: full under the hair's edge, then stubble that thins downward over some
        # four centimetres, at the sides and around the nape.
        fade = side_fade(d)
        out = np.maximum(out, 0.96 * fade * smoothstep(0.0, 0.06, inside + 0.012 * grain))
        # From the cap's lower edge: dense where the long hairs end, then thinner all the way
        # down, over some five centimetres.
        x, y, z = d[..., 0], d[..., 1], d[..., 2]
        height = y - 0.09 * z + 0.3 * smoothstep(0.5, 1.0, -z) ** 1.3
        below = 0.12 - height + 0.012 * n + 0.016 * grain
        gone = smoothstep(0.09, 0.62, below)
        thin = 0.05 * smoothstep(-0.03, 0.05, below)
        out *= 1 - (1 - smoothstep(0.5, 0.8, z)) * (thin + (1 - thin) * gone**1.2) * np.clip(0.97 + 0.03 * grain, 0, 1)
        # Grain from where the cap ends: short hairs, not a painted band.
        out = np.clip(out * (1 + 0.3 * grain * smoothstep(0.0, 0.3, gone)) - 0.12 * np.abs(grain) * fade, 0, 1)
    else:
        face = smoothstep(0.1, 0.65, d[..., 2])
        soft = smoothstep(0.02, 0.2, inside + 0.05 * n + 0.016 * grain)
        out = 0.9 * (soft * face + smoothstep(-0.03, 0.16, inside + 0.05 * n + 0.016 * grain) * (1 - face))
    out[~near] = 0
    # The whole ear is skin.
    return out * smoothstep(0.95, 1.25, ear_reach(head, where))


# ---- The strand texture -----------------------------------------------------------------------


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


def texture():
    """The atlas of the strands, near-black brown with lighter strands."""
    w, h = ATLAS
    out = np.zeros((h, w, 4))
    dark = np.array([17, 12, 11]) / 255
    mid = np.array([52, 35, 27]) / 255
    high = np.array([128, 92, 66]) / 255

    def color(tone):
        t = tone[..., None]
        return np.where(t < 0.6, dark + (mid - dark) * (t / 0.6), mid + (high - mid) * ((t - 0.6) / 0.4))

    def place(u, alpha, tone):
        x0, x1 = round(u[0] * w), round(u[1] * w)
        rgb = color(tone)
        out[:, x0:x1, :3] = rgb[:, : x1 - x0]
        out[:, x0:x1, 3] = alpha[:, : x1 - x0]

    y = (np.arange(h) + 0.5) / h  # 0 at the top of the image: v = 1, the hairline
    v = 1 - y[:, None]

    # The cap: a full body of strands that thins out into single ones near the hairline.
    cw = round(CAP_U[1] * w)
    body_c, body_t = strand_layer((cw, h), 900, 1, (1.6, 4.0), ((-0.1, 0.0), (1.0, 1.1)), (0.5, 3.0), light=(0.05, 0.62))
    fine_c, fine_t = strand_layer((cw, h), 2600, 2, (0.5, 1.2), ((-0.1, 0.6), (0.5, 1.1)), (0.5, 4.0), light=(0.3, 1.0))
    ends_c, ends_t = strand_layer((cw, h), 1700, 3, (0.7, 1.5), ((0.0, 0.085), (0.4, 0.8)), (0.3, 2.5), light=(0.05, 0.75))
    tone = body_t * body_c + 0.24 * (1 - body_c)
    tone = tone * (1 - 0.75 * fine_c) + fine_t * 0.75 * fine_c
    full = 1 - smoothstep(0.87, 0.965, v)
    alpha = np.maximum(full, ends_c * (1 - smoothstep(0.975, 1.0, v)) * smoothstep(0.0, 0.5, ends_c + 0.3))
    edge = smoothstep(0.9, 0.99, v)
    tone = tone * (1 - edge) + ends_t * edge
    place(CAP_U, alpha, tone)
    # The cap's two edges meet on the crown: the columns beyond them are the same, so that a
    # smaller level of the texture thins no strand there (a crack on the head).
    first, last = round(CAP_U[0] * w), round(CAP_U[1] * w)
    out[:, :first] = out[:, first : first + 1]
    out[:, last : last + first] = out[:, last - 1 : last]

    # A lock: dense in the middle, single strands at the sides and the tips.
    lw = round((LOCK_U[1] - LOCK_U[0]) * w)
    core_c, core_t = strand_layer((lw, h), 240, 4, (1.2, 3.0), ((0.0, 0.12), (0.86, 1.0)), (0.5, 3.0), 0.2, light=(0.05, 0.65))
    hi_c, hi_t = strand_layer((lw, h), 260, 5, (0.5, 1.2), ((0.0, 0.4), (0.5, 1.0)), (0.5, 3.0), 0.24, light=(0.35, 1.0))
    x = (np.arange(lw) + 0.5) / lw
    middle = 1 - smoothstep(0.24, 0.47, np.abs(x - 0.5))
    ends = smoothstep(0.0, 0.14, v) * (1 - smoothstep(0.86, 1.0, v))
    alpha = np.maximum(middle[None, :] * ends, np.maximum(core_c, hi_c * 0.9))
    tone = core_t * core_c + 0.22 * (1 - core_c)
    tone = tone * (1 - 0.7 * hi_c) + hi_t * 0.7 * hi_c
    # Darker toward the sides: a lock is round.
    tone = tone * (0.55 + 0.45 * np.clip(1 - np.abs(x - 0.5) * 2, 0, 1) ** 0.5)[None, :]
    place(LOCK_U, alpha, tone)

    # Fine single hairs.
    ww = round((WISP_U[1] - WISP_U[0]) * w)
    wisp_c, wisp_t = strand_layer((ww, h), 46, 6, (0.7, 1.6), ((0.0, 0.3), (0.6, 1.0)), (1.0, 6.0), 0.28, light=(0.1, 0.6))
    place(WISP_U, wisp_c * smoothstep(0.0, 0.05, v) * 0.92, wisp_t)

    # The transparent texels take the color of the strands, so that filtering mixes in nothing
    # else.
    rgb, a = out[..., :3], out[..., 3]
    rgb[a < 0.03] = color(np.array(0.2))
    image = np.concatenate([rgb, a[..., None]], -1)
    return Image.fromarray((np.clip(image, 0, 1) * 255 + 0.5).astype(np.uint8), "RGBA")
