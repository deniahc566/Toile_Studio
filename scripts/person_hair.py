"""The person's hair (v2 ticket 22), made by `make-person.py`: Toile's own, from the head's shape.

Each style is a cap over the scalp with a rounded hairline, textured along the way its strands go
(from where the hair is gathered, or from the crown, to the hairline), and what hangs from it: a
bun of wound locks, a ponytail's tail, or short locks on top.
All share one strand texture. Metres, y up, the face toward +z.
"""

import numpy as np
from PIL import Image, ImageDraw

# The strand texture: the cap's strands (repeated CAP_TILES times around the head), a lock with
# soft sides and tips, and sparse fine hairs (the two ends that left the bun).
ATLAS = (1024, 1024)
CAP_U = (0.003, 0.747)
LOCK_U = (0.753, 0.872)
WISP_U = (0.878, 0.998)
CAP_TILES = 3
# The cap's strands begin to thin this many times farther inside the hairline than their ends lie:
# a hairline that grows out of the skin, not an edge.
EDGE_REACH = 0.4

# The hairline: (degrees from the face's middle toward the side, height over the eyes in metres).
HAIRLINES = {
    "female": [
        (0, 0.064), (14, 0.0635), (28, 0.060), (40, 0.052), (50, 0.040), (57, 0.023),
        (62, 0.003), (68, 0.010), (76, 0.015), (88, 0.016), (98, 0.014), (108, 0.004),
        (118, -0.022), (132, -0.050), (146, -0.065), (164, -0.065), (180, -0.060),
    ],
    "male": [
        (0, 0.052), (14, 0.054), (28, 0.058), (40, 0.054), (50, 0.043), (57, 0.031),
        (62, 0.021), (67, 0.013), (72, 0.011), (80, 0.012), (92, 0.013), (104, 0.008),
        (116, -0.016), (130, -0.046), (148, -0.064), (166, -0.068), (180, -0.062),
    ],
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


def catmull(xs, ys, x):
    """A smooth curve through the points (xs, ys)."""
    xs, ys = np.asarray(xs, float), np.asarray(ys, float)
    x = np.clip(x, xs[0], xs[-1])
    i = np.clip(np.searchsorted(xs, x) - 1, 0, len(xs) - 2)
    # The slopes at the points (flat at both ends: the curve is mirrored there).
    slope = np.zeros(len(xs))
    slope[1:-1] = (ys[2:] - ys[:-2]) / (xs[2:] - xs[:-2])
    h = xs[i + 1] - xs[i]
    t = (x - xs[i]) / h
    t2, t3 = t * t, t * t * t
    return (
        (2 * t3 - 3 * t2 + 1) * ys[i] + (t3 - 2 * t2 + t) * h * slope[i]
        + (-2 * t3 + 3 * t2) * ys[i + 1] + (t3 - t2) * h * slope[i + 1]
    )


class Head:
    """The head's surface around its middle: how far it is in every direction."""

    AZIMUTHS, ELEVATIONS = 144, 72

    def __init__(self, positions, tris, eye_y, kind):
        """`tris`: the head's triangles without the ears."""
        used = positions[np.unique(tris)]
        top = used[used[:, 1] > eye_y]
        self.center = np.array([0.0, eye_y + 0.012, (top[:, 2].min() + top[:, 2].max()) / 2])
        self.eye_y = eye_y
        self.kind = kind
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
            smooth = 0.5 * smooth + 0.125 * sum(np.roll(smooth, k, axis) for axis in (0, 1) for k in (1, -1))
        # Never inside the scalp.
        self.radius = np.maximum(smooth, radius)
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
        angles, heights = zip(*HAIRLINES[self.kind])
        az = np.radians(np.linspace(0, 180, 721))
        y = self.eye_y + catmull(angles, heights, np.degrees(az))
        # Not ruled: a little irregular over the face.
        front = 1 - smoothstep(40, 55, np.degrees(az))
        amount, fine, seed = (0.0024, 0.0012, 57) if self.kind == "male" else (0.0017, 0.0011, 61)
        y += amount * front * np.interp(np.degrees(az), np.arange(0, 185, 5), noise(37, seed, 0))
        y += fine * front * np.interp(np.degrees(az), np.arange(0, 182, 2), noise(91, seed + 1, 0))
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
        for _ in range(12 if self.kind == "female" else 10):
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

    def coordinates(self, d):
        alpha = np.arccos(np.clip(d @ self.pole, -1, 1))
        return alpha, np.arctan2(d @ self.e2, d @ self.e1)


def parting(flow, d):
    """The distance (radians) from the directions `d` to the parting of `flow`: the half plane
    from the pole at the turn `flow.part`, over the top of the head toward the face."""
    at = np.pi + flow.part
    normal = -np.sin(at) * flow.e1 + np.cos(at) * flow.e2
    side = np.cos(at) * flow.e1 + np.sin(at) * flow.e2
    far = np.abs(np.arcsin(np.clip(d @ normal, -1, 1)))
    # Only over the top and the front, not on the back of the head.
    on = (d @ side > 0) * smoothstep(-0.35, 0.3, d[..., 2])
    return np.where(on > 0, far / np.maximum(on, 1e-3), 10.0)


def cap(head, flow, thickness, ridges, seed, clip, rows=40, columns=33, thin=None, reach=0.93, sweep=0.0, fade=0.2):
    """The cap: a grid from the flow's pole, cut along the hairline. `thickness(d, inside)`: how
    far off the scalp it lies. `ridges`: how deep its locks are (a part of the thickness).
    `sweep`: how far the strands turn away from the parting on their way to the pole. `fade`: how
    far inside the hairline the strands start to thin."""
    total = CAP_TILES * (columns - 1)
    wave = noise(total, seed, 1)
    wide = noise(total, seed + 1, 4)
    pieces = []
    for tile in range(CAP_TILES):
        k = np.arange(columns) + tile * (columns - 1)
        beta = k / total * 2 * np.pi - np.pi
        alpha = np.linspace(0.02, np.pi * reach, rows)
        b, a = np.meshgrid(beta, alpha)
        if sweep:
            # A strand is a column of the grid: from the pole it goes up to the parting, the
            # higher up the head the more, so it comes to the parting at a slant.
            turn = np.abs(b) + sweep * a**2 * smoothstep(0.0, 1.6, np.abs(b))
            b = flow.part + np.sign(b) * np.minimum(turn, np.pi)
        d = flow.direction(a, b)
        inside = head.inside(d)
        lock = (0.65 * wave[k % total] + 0.55 * wide[k % total])[None, :]
        # The locks cross a little on their way: not the lines of a comb.
        off = thickness(d, inside) * (1 + ridges * lock * (0.6 + 0.4 * np.sin(a * 2.3 + lock * 3)))
        p = head.point(d, np.maximum(off, 0.0004))
        u = CAP_U[0] + (CAP_U[1] - CAP_U[0]) * np.arange(columns) / (columns - 1)
        u = np.broadcast_to(u, a.shape)
        # v: 0 at the pole, 1 at the hairline, whatever the way there.
        v = a / np.maximum(a + EDGE_REACH * np.maximum(inside, 0), 1e-6)
        # Away from the hairline the strands stay whole: the distance to the line has creases,
        # and the thinning end of the texture would show them.
        v = np.minimum(v, 1 - 0.16 * smoothstep(0.3 * fade, fade, inside))
        if thin is not None:
            # Toward the single strands at the texture's end: the cap thins out there.
            gone = thin(d)
            v = v + (0.86 + 0.12 * gone - v) * smoothstep(0.0, 0.12, gone)
        # Always growing on the way out: the strands' direction is read from it, and where it
        # turned back the light on the hair would flip.
        for row in range(1, rows):
            v[row] = np.maximum(v[row], v[row - 1] + 0.0015)
        m = mesh(p.reshape(-1, 3), np.stack([u, v], -1).reshape(-1, 2), grid_tris(rows, columns))
        pieces.append(m)
    out = join(*pieces)
    # Cut just outside the hairline: the texture's strands end there, one after the other.
    cut = lambda q: -(head.inside(unit(q - head.center)) + 0.035)
    return clip(out, cut)


# ---- Ribbons and locks ------------------------------------------------------------------------


def ribbon(path, across, width, u, v=(0.0, 1.0), bulge=0.0, out=None, n=5):
    """A lock along `path` (points), `width` wide (one number or one per point) along `across`,
    rounded by `bulge` toward `out`. Its texture: the strip `u` of the atlas, `v` along it."""
    path = np.asarray(path, float)
    across = unit(np.asarray(across, float))
    out = unit(np.asarray(out, float)) if out is not None else unit(np.cross(across, np.gradient(path, axis=0)))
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


def bun(center, axis, radii, seed):
    """A low bun: locks wound round a core, from behind its rim to its middle."""
    rng = np.random.default_rng(seed)
    a = unit(np.asarray(axis, float))
    up = np.array([0.0, 1.0, 0.0])
    e2 = unit(up - a * (up @ a))
    e1 = np.cross(e2, a)
    rx, ry, rz = radii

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
        normal = unit((path - center) @ np.stack([e1, e2, a], 1) / np.array([rx, ry, rz]) ** 1) @ np.stack([e1, e2, a])
        along = np.gradient(path, axis=0)
        across = unit(np.cross(normal, along))
        width = 0.030 * np.sin(np.pi * (0.06 + 0.9 * s)) ** 0.6
        parts.append(
            ribbon(path, across, width, LOCK_U, (0.02, 0.98), bulge=0.0075 * np.sin(np.pi * s) ** 0.5, out=normal, n=7)
        )
    # Two fine ends that left the coil.
    for k in range(2):
        start = rng.uniform(0, 2 * np.pi)
        s = np.linspace(0, 1, 14)
        polar = 1.6 - 0.5 * s + 0.15 * np.sin(3 * s)
        turn = start + 2.2 * s
        path = at(polar, turn, 1.0)
        path = center + (path - center) * (1.08 + 0.12 * s**2)[:, None]
        across = unit(np.cross(path - center, np.gradient(path, axis=0)))
        parts.append(ribbon(path, across, 0.012, WISP_U, (0.05, 0.95), n=2))
    return join(*parts)


# ---- The styles -------------------------------------------------------------------------------

# Where the hair of each style goes to: azimuth and elevation from the head's middle, degrees.
FLOWS = {"bun": (180, -18), "ponytail": (180, 14), "short": (180, 24)}


def flow_of(style):
    azimuth, elevation = np.radians(FLOWS[style])
    return Flow(direction(azimuth, elevation))


def pulled_back(head, flow, pole, seed, clip):
    """The cap of hair pulled back: tight on the skull, with a soft side parting, and thinning
    into single strands along the face."""
    flow.part = 0.34
    base = volume(flow, 0.0045, 0.0095, pole)

    def thickness(d, inside):
        return base(d, inside) * (1 - 0.16 * np.exp(-((parting(flow, d) / 0.07) ** 2)))

    def thin(d):
        face = smoothstep(0.1, 0.65, d[..., 2])
        edge = (1 - smoothstep(0.0, 0.12, head.inside(d))) * face
        part = 0.3 * np.exp(-((parting(flow, d) / 0.012) ** 2))
        return np.maximum(edge, part)

    return cap(head, flow, thickness, 0.025, seed, clip, rows=52, thin=thin, sweep=0.13)


def volume(flow, sides, crown, pole, edge=0.22):
    """How far the cap lies off the scalp: nothing at the hairline, more on the crown."""

    def thickness(d, inside):
        up = np.clip(d[..., 1], 0, 1)
        front = smoothstep(-0.2, 0.7, d[..., 2])
        # Close to the skull at the ears and under them, widest well above them.
        side = 0.0022 + (sides - 0.0022) * smoothstep(0.05, 0.55, d[..., 1])
        full = side + (crown - sides) * up**2 * (0.75 + 0.25 * front)
        rise = smoothstep(0.0, edge, inside) ** 0.7
        near = smoothstep(0.02, 0.5, np.arccos(np.clip(d @ flow.pole, -1, 1)))
        # At least a millimetre off the scalp once inside the line: no skin through the cap.
        return 0.0006 + 0.001 * smoothstep(-0.01, 0.05, inside) + (full * near + pole * (1 - near)) * rise

    return thickness


def gathered_low(head, clip):
    """A low bun on the nape, the default of the women."""
    flow = flow_of("bun")
    hair = pulled_back(head, flow, 0.003, 11, clip)
    d = flow.pole
    root = head.point(d, 0.004)
    axis = unit(d * [1, 0.35, 1.15])
    center = root + axis * 0.021
    return join(hair, bun(center, axis, (0.044, 0.038, 0.028), 5))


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
    parts = [hair]
    for k in range(16):
        angle = 2 * np.pi * k / 16 + rng.uniform(-0.2, 0.2)
        ring = 0.004 + 0.010 * rng.uniform(0.3, 1)
        offset = side * np.cos(angle) * ring + up * np.sin(angle) * ring
        length = rng.uniform(0.22, 0.30)
        s = np.linspace(0, 1, 18)
        out = 0.050 * np.sin(np.clip(s * 2.2, 0, np.pi / 2)) + 0.012 * s
        drop = length * s**1.5 - 0.012 * np.sin(np.pi * np.clip(s * 2.5, 0, 1))
        spread = 1 + 1.6 * np.sin(np.pi * np.clip(s, 0, 0.85))
        path = root + back[None, :] * out[:, None] - np.array([0, 1.0, 0]) * drop[:, None] + offset[None, :] * spread[:, None]
        path = path + side[None, :] * (rng.uniform(-0.012, 0.012) * s**2)[:, None]
        outward = unit(np.broadcast_to(offset + back * 0.004, path.shape))
        across = unit(np.cross(outward, np.gradient(path, axis=0)))
        width = 0.022 * (1 - 0.55 * s**2)
        # From where a lock of the atlas is full: its thin beginning is not the tail's.
        parts.append(ribbon(path, across, width, LOCK_U, (0.15, 1.0), bulge=0.003, out=outward, n=4))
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
    # Not a ruled line around the head.
    height = d[..., 1] + 0.022 * np.sin(turn * 9) * np.sin(turn * 23 + 1) + 0.012 * np.sin(turn * 47)
    return smoothstep(0.52, -0.08, height) * (1 - front)


def short_cut(head, clip):
    """A short side-parted cut, brushed back: the hairline shows, some volume over the forehead,
    the sides and the nape short hair that fades into the scalp."""
    flow = flow_of("short")

    def thickness(d, inside):
        up = smoothstep(0.3, 0.9, d[..., 1])
        front = smoothstep(0.2, 0.75, d[..., 2])
        # The parting, on one side of the top.
        part = np.exp(-(((d[..., 0] - 0.45) / 0.05) ** 2)) * smoothstep(0.45, 0.65, d[..., 1])
        full = 0.0014 + (0.0088 + 0.0042 * front) * up * (1 - 0.55 * part)
        rise = smoothstep(0.0, 0.08 + 0.36 * front, inside) ** (1 + 0.5 * front)
        # Flat on the head well before the fade: nothing stands out over the ears.
        lain = 1 - smoothstep(0.0, 0.3, side_fade(d))
        return 0.0005 + (0.0007 * smoothstep(-0.01, 0.05, inside) + full * rise) * lain

    # Thinner and thinner toward the fade; no cap below it.
    thin = lambda d: smoothstep(0.0, 0.9, side_fade(d))

    low = lambda q: (side_fade(unit(q - head.center)) - 0.74) * 0.05
    hair = clip(cap(head, flow, thickness, 0.07, 31, clip, thin=thin, reach=0.995, fade=0.2), low)
    parts = [hair]
    rng = np.random.default_rng(43)
    # Locks brushed back over the top: the grain of the cut. They begin well inside the hairline:
    # a lock's tip over the forehead reads as a tooth of a saw.
    made = 0
    for _ in range(4000):
        if made == 150:
            break
        beta = rng.uniform(-np.pi, np.pi)
        far = np.linspace(0.1, 2.9, 110)
        d = flow.direction(far, np.full_like(far, beta))
        # Where the way from the pole reaches the hairline, over the top.
        out = np.flatnonzero((head.inside(d) < 0.2) & (far > 0.5))
        if not len(out):
            continue
        end = far[out[0]] * rng.uniform(0.6, 1.0)
        start = max(end - rng.uniform(0.3, 0.6), 0.12)
        t = np.linspace(0, 1, 7)
        alpha = start + (end - start) * t
        d = flow.direction(alpha, beta + rng.uniform(-0.1, 0.1) * (t - 0.5))
        if side_fade(d).max() > 0.2 or head.inside(d).min() < 0.17:
            continue
        made += 1
        off = thickness(d, head.inside(d)) + 0.0002 + rng.uniform(0.0, 0.0011) * np.sin(np.pi * t)
        path = head.point(d, off)
        across = unit(np.cross(d, np.gradient(path, axis=0)))
        u0 = LOCK_U[0] + (LOCK_U[1] - LOCK_U[0]) * rng.uniform(0, 0.4)
        width = rng.uniform(0.003, 0.0065) * np.sin(np.pi * (0.1 + 0.85 * t))
        parts.append(ribbon(path, across, width, (u0, u0 + 0.06), (0.1, 0.95), bulge=0.0004, out=d, n=3))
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
    _, beta = flow.coordinates(d)
    rng = np.random.default_rng(9)
    fine = noise(2048, 9, 1)
    coarse = noise(2048, 10, 8)
    turn = (beta / (2 * np.pi) + 0.5) % 1.0
    n = np.interp(turn * 2048, np.arange(2048), fine) * 0.7 + np.interp(turn * 2048, np.arange(2048), coarse) * 0.5
    grain = rng.uniform(-1, 1, known.shape)
    if "short" in styles:
        front = smoothstep(0.3, 0.75, d[..., 2])
        reach = 0.16 + 0.12 * front
        out = 0.9 * smoothstep(-0.03, reach, inside + 0.05 * n + 0.016 * grain)
    else:
        face = smoothstep(0.1, 0.65, d[..., 2])
        soft = smoothstep(-0.02, 0.4, inside + 0.05 * n + 0.016 * grain)
        out = 0.9 * (soft * face + smoothstep(-0.03, 0.16, inside + 0.05 * n + 0.016 * grain) * (1 - face))
        flow.part = 0.34
        out *= 1 - 0.45 * np.exp(-((parting(flow, d) / 0.02) ** 2)) * face
    if "short" in styles:
        # Faded sides: the skin shows through the short hair, more the lower.
        fade = side_fade(d)
        low = 1 - smoothstep(-0.65, 0.05, d[..., 1])
        out = np.where(inside > 0.1, np.maximum(out, 0.96 * fade), out)
        out *= 1 - fade * np.clip(0.02 + 0.75 * low + 0.2 * grain, 0, 1)
        # And the stubble thins out above where the scalp ends at the nape: no level line there.
        nape = near & (np.abs(where[..., 0]) < 0.02) & (where[..., 2] < head.center[2] - 0.04)
        above = where[..., 1] - np.percentile(where[..., 1][nape], 1) + 0.004 * n + 0.002 * grain
        out *= 1 - smoothstep(0.0, -0.4, d[..., 2]) * (1 - smoothstep(0.003, 0.032, above))
    out[~near] = 0
    return out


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
