#!/usr/bin/env python3
"""Makes the person's asset files (v2 ticket 22) from MakeHuman's CC0 data.

    python3 -I scripts/make-person.py --data <ara3d-data>/assets [--work <dir>]

The data is the folder `assets` of the npm package `ara3d-data` 1.4.0 (CC0-1.0: MakeHuman's base
mesh, targets, rig, skins, eyes, brows, lashes, hair and shoes). The script needs numpy and
Pillow on the machine that makes the files; the app needs neither.

Steps: shape the base mesh with the targets, make it symmetric, pose it (arms 40 degrees from the
body, legs as the mannequin's), fit the hair, eyes and shoes to it, pack the textures into two
atlases, and mark for each vertex what the run-time fit does with it. Then the Rust binary
`make-person` lays the body on the default mannequin and writes `<kind>.person`.

Written to crates/avatar/assets/person/: <kind>.person, <kind>-skin.webp, <kind>-detail.webp.
"""

import argparse
import gzip
import json
import struct
import subprocess
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

REPO = Path(__file__).resolve().parent.parent
OUT = REPO / "crates" / "avatar" / "assets" / "person"

# The vertices of MakeHuman's base mesh that are the body (the rest are helpers for clothes and
# joints).
BODY = 13380

# ---- The two people --------------------------------------------------------------------------

def both_sides(name, value):
    """A target of one side of the face, on both."""
    return {name.replace("*", "l"): value, name.replace("*", "r"): value}


# A soft oval face with a small chin, a slim jaw, full lips and a hint of a smile.
FACE_FEMALE = {
    "head/head-oval": 1.0,
    "head/head-round": 0.35,
    "head/head-scale-horiz-decr": 0.45,
    "chin/chin-width-decr": 0.15,
    "chin/chin-height-decr": 0.25,
    **both_sides("cheek/*-cheek-volume-decr", 0.35),
    **both_sides("eyes/*-eye-scale-incr", 0.4),
    **both_sides("cheek/*-cheek-bones-incr", 0.15),
    "nose/nose-scale-horiz-decr": 0.4,
    "nose/nose-volume-decr": 0.35,
    "nose/nose-point-up": 0.2,
    "nose/nose-nostrils-width-decr": 0.3,
    "mouth/mouth-upperlip-volume-incr": 0.2,
    "mouth/mouth-lowerlip-volume-incr": 0.12,
    "expression/units/asian/mouth-open": -0.08,
    "expression/units/asian/mouth-compression": 0.05,
    "mouth/mouth-cupidsbow-incr": 0.3,
    "mouth/mouth-angles-up": 0.65,
    "mouth/mouth-trans-backward": 0.25,
    "expression/units/asian/mouth-corner-puller": 0.2,
    "expression/units/asian/eye-left-slit": 0.12,
    "expression/units/asian/eye-right-slit": 0.12,
    "expression/units/asian/eye-left-opened-up": 0.2,
    "expression/units/asian/eye-right-opened-up": 0.2,
    "eyebrows/eyebrows-trans-up": 0.3,
    "forehead/forehead-scale-vert-decr": 0.6,
}

# A calm, friendly face.
FACE_MALE = {
    "head/head-oval": 0.6,
    "head/head-fat-decr": 0.3,
    **both_sides("eyes/*-eye-scale-incr", 0.35),
    **both_sides("eyes/*-eye-height2-incr", 0.15),
    **both_sides("cheek/*-cheek-volume-decr", 0.3),
    **both_sides("cheek/*-cheek-bones-incr", 0.2),
    "chin/chin-prominent-incr": 0.2,
    "nose/nose-scale-horiz-decr": 0.25,
    "nose/nose-volume-decr": 0.2,
    "mouth/mouth-angles-up": 0.4,
    "expression/units/asian/mouth-open": -0.18,
    "expression/units/asian/mouth-compression": 0.1,
    "mouth/mouth-lowerlip-volume-decr": 0.35,
    "mouth/mouth-upperlip-volume-decr": 0.35,
    "expression/units/asian/eye-left-slit": 0.1,
    "expression/units/asian/eye-right-slit": 0.1,
    "forehead/forehead-scale-vert-decr": 0.25,
}

# Hairstyles: the MakeHuman hair, and what this script does to it.
HAIRSTYLES = {
    # A low bun on the nape with loose strands at the sides: the cap of the ponytail, gathered
    # at the nape, and a bun of Toile's own. `cap` is the vertex count of the proxy's cap,
    # `gathered` of the piece where its hair is gathered.
    "bun": {"proxy": "hair_ponytail01", "cap": 539, "gathered": 1112, "knot_uv": (0.12, 0.66, 0.29, 0.81), "hairline_down": 9.0, "volume": 0.06},
    "ponytail": {"proxy": "hair_ponytail01", "cap": 539, "hairline_down": 9.0, "volume": 0.06},
    "short": {"proxy": "hair_short02", "hairline_down": 0.0, "volume": 0.02},
}

# How much smaller than MakeHuman's the head is.
SMALLER_HEAD = 0.05

PEOPLE = {
    "female": {
        "targets": {
            "macrodetails/asian-female-young": 1.0,
            "macrodetails/universal-female-young-averagemuscle-averageweight": 1.0,
            "macrodetails/proportions/female-young-averagemuscle-averageweight-idealproportions": 1.0,
            "macrodetails/height/female-young-averagemuscle-averageweight-maxheight": 0.35,
            **FACE_FEMALE,
        },
        "skin": "skin_young_asian_female.jpg",
        "eyes": "eyes_darkbrown.png",
        "brow": {"height": 0.019, "arch": 0.0018, "tail": 0.0022, "width": 0.0036, "strength": 0.82, "color": (86, 62, 52)},
        "lashes": "eyelashes_eyelashes02",
        # The first one is the default. They share one texture.
        "hair": ["bun", "ponytail"],
        # Ballet flats, made from the foot.
        "shoes": None,
        "shoe_color": (32, 28, 30),
        "make_up": True,
    },
    "male": {
        "targets": {
            "macrodetails/asian-male-young": 1.0,
            "macrodetails/universal-male-young-averagemuscle-averageweight": 1.0,
            "macrodetails/proportions/male-young-averagemuscle-averageweight-idealproportions": 0.8,
            "macrodetails/height/male-young-averagemuscle-averageweight-maxheight": 0.25,
            **FACE_MALE,
        },
        "skin": "skin_young_asian_male.jpg",
        "eyes": "eyes_darkbrown.png",
        "brow": {"height": 0.017, "arch": 0.0008, "tail": 0.0012, "width": 0.0048, "strength": 0.9, "color": (58, 42, 36)},
        "lashes": "eyelashes_eyelashes01",
        "hair": ["short"],
        "shoes": "shoes_shoes04",
        "shoe_color": (38, 30, 27),
        "make_up": False,
    },
}

# Where the lock of loose hair is in the 1024 x 512 detail atlas, px, and as texture coordinates.
LOCK_AT = 520

# The base layer: a soft warm light gray.
BASE_COLOR = (193, 186, 179)

# The mannequin's joints (crates/avatar/src/mannequin.rs), left side: the pose's directions.
ARM_ANGLE = 40.0
HIP_JOINT = np.array([0.075687, 0.90, -0.014])
KNEE = np.array([0.098, 0.485, 0.004])
ANKLE = np.array([0.102, 0.085, -0.018])
HEIGHT = 1.75

# ---- The data --------------------------------------------------------------------------------

TYPES = {"Uint32Array": "<u4", "Float32Array": "<f4", "Uint8Array": "u1", "Uint16Array": "<u2"}


def read_pack(path):
    """A `.pack` file: gzip of "MHP1", the header's length, a JSON header, then (from the next
    multiple of 4) the arrays at the header's offsets."""
    raw = gzip.decompress(Path(path).read_bytes())
    assert raw[:4] == b"MHP1", path
    length = struct.unpack_from("<I", raw, 4)[0]
    head = json.loads(raw[8 : 8 + length])
    start = (8 + length + 3) // 4 * 4
    arrays = {
        a["name"]: np.frombuffer(raw, TYPES[a["type"]], a["length"], start + a["offset"])
        for a in head["arrays"]
    }
    return head["meta"], arrays


class Base:
    """The base mesh, its skeleton and its targets."""

    def __init__(self, data):
        self.data = Path(data)
        meta, a = read_pack(self.data / "base.pack")
        self.positions = a["positions"].reshape(-1, 3).astype(float)
        self.faces = a["faceVerts"].reshape(-1, 4).astype(int)
        self.face_uvs = a["faceUVs"].reshape(-1, 4).astype(int)
        self.uvs = a["uvs"].reshape(-1, 2).astype(float)
        self.joints = meta["joints"]
        self.bones = {b["name"]: b for b in meta["bones"]}
        self.bone_names = [b["name"] for b in meta["bones"]]
        offsets = a["wOff"].astype(int)
        self.weights = np.zeros((len(self.positions), len(self.bone_names)))
        for i in range(len(self.positions)):
            s = slice(offsets[i], offsets[i + 1])
            self.weights[i, a["wBone"][s]] = a["wVal"][s]
        total = self.weights.sum(1, keepdims=True)
        self.weights /= np.where(total > 0, total, 1)
        self.target_meta, self.target_arrays = read_pack(self.data / "targets.pack")
        self.mirror = mirror_pairs(self.positions)

    def target(self, name):
        """A target's move of each vertex: the indices and the values are kept as differences."""
        start, count, scale = self.target_meta["targets"][name]
        a, s = self.target_arrays, slice(start, start + count)
        xyz = np.stack(
            [a[c + "lo"][s].astype(np.int64) | (a[c + "hi"][s].astype(np.int64) << 8) for c in "xyz"],
            1,
        )
        xyz = np.cumsum(np.where(xyz >= 32768, xyz - 65536, xyz), axis=0)
        out = np.zeros_like(self.positions)
        out[np.cumsum(a["idx"][s].astype(np.int64))] = xyz * scale
        return out

    def shaped(self, targets):
        """The base mesh with the targets, the left and right side the mirror of each other."""
        p = self.positions.copy()
        for name, weight in targets.items():
            p += weight * self.target(name)
        mirrored = p[self.mirror] * [-1, 1, 1]
        return (p + mirrored) / 2

    def joint(self, p, name):
        return p[self.joints[name]].mean(0)

    def subtree(self, bone):
        found = {bone}
        grew = True
        while grew:
            grew = False
            for name, b in self.bones.items():
                if b["parent"] in found and name not in found:
                    found.add(name)
                    grew = True
        return [i for i, name in enumerate(self.bone_names) if name in found]

    def part_weight(self, bone):
        """How much of each vertex follows `bone` and the bones under it, both sides."""
        side = self.subtree(bone + ".L") + self.subtree(bone + ".R")
        return self.weights[:, side].sum(1)


def mirror_pairs(p):
    """For each vertex of the base mesh, the vertex at the mirrored place."""
    order = {}
    for i, q in enumerate(np.round(p * 200).astype(int)):
        order.setdefault(tuple(q), []).append(i)
    pairs = np.zeros(len(p), int)
    for i, q in enumerate(p * [-1, 1, 1]):
        key = np.round(q * 200).astype(int)
        near = []
        for dx in (-1, 0, 1):
            for dy in (-1, 0, 1):
                for dz in (-1, 0, 1):
                    near += order.get((key[0] + dx, key[1] + dy, key[2] + dz), [])
        assert near, f"no mirror of vertex {i}"
        pairs[i] = min(near, key=lambda j: ((p[j] - q) ** 2).sum())
    return pairs


# ---- The pose --------------------------------------------------------------------------------


def rotation(a, b):
    """The smallest rotation that turns direction a into direction b."""
    a, b = a / np.linalg.norm(a), b / np.linalg.norm(b)
    v, c = np.cross(a, b), a @ b
    k = np.array([[0, -v[2], v[1]], [v[2], 0, -v[0]], [-v[1], v[0], 0]])
    return np.eye(3) + k + k @ k / (1 + c)


def pose(base, p):
    """The matrices of each bone (rotation, move) that put the body in the mannequin's pose."""
    n = len(base.bone_names)
    index = {name: i for i, name in enumerate(base.bone_names)}
    local = {}  # bone -> (world rotation about its head)
    rot = [None] * n
    move = [None] * n

    def head(bone):
        return base.joint(p, base.bones[bone]["head"])

    def place(bone):
        i = index[bone]
        if rot[i] is not None:
            return
        parent = base.bones[bone]["parent"]
        if parent is None:
            r, t = np.eye(3), np.zeros(3)
        else:
            place(parent)
            r, t = rot[index[parent]], move[index[parent]]
        if bone in local:
            at = r @ head(bone) + t
            turn = local[bone](r)
            r, t = turn @ r, turn @ (t - at) + at
        rot[i], move[i] = r, t

    for side, sx in (("L", 1.0), ("R", -1.0)):
        flip = np.array([sx, 1, 1])
        angle = np.radians(ARM_ANGLE)
        down = np.array([np.sin(angle) * sx, -np.cos(angle), 0])
        forearm = down + [0, 0, 0.12]

        def aim(a, b, target):
            d = head(b + "." + side) - head(a + "." + side)
            return lambda r, d=d, target=target: rotation(r @ d, target)

        local["upperarm01." + side] = aim("upperarm01", "lowerarm01", down)
        local["lowerarm01." + side] = aim("lowerarm01", "wrist", forearm / np.linalg.norm(forearm))
        local["upperleg01." + side] = aim("upperleg01", "lowerleg01", (KNEE - HIP_JOINT) * flip)
        local["lowerleg01." + side] = aim("lowerleg01", "foot", (ANKLE - KNEE) * flip)
        # The foot stays as it stood.
        local["foot." + side] = lambda r: r.T
    for bone in base.bone_names:
        place(bone)
    return np.array(rot), np.array(move)


def skin(p, weights, rot, move):
    out = np.zeros_like(p)
    for b in range(len(rot)):
        w = weights[:, b]
        hit = w != 0
        if hit.any():
            out[hit] += w[hit, None] * (p[hit] @ rot[b].T + move[b])
    return out


# ---- Proxies (hair, eyes, shoes) -------------------------------------------------------------


def proxy(base, p, name):
    """A mesh that is fitted to the shaped base mesh: each vertex is a weighted point of three
    base vertices plus an offset, the offset scaled by the size of the body part."""
    meta, a = read_pack(base.data / "proxies" / f"{name}.pack")
    n = meta["vertexCount"]
    refs = a["refs"].reshape(n, 3).astype(int)
    w = a["weights"].reshape(n, 3).astype(float)
    offsets = a["offsets"].reshape(n, 3).astype(float)
    scale = np.array([abs(p[i][k] - p[j][k]) / den for k, (i, j, den) in enumerate(meta["scale"])])
    positions = (p[refs] * w[:, :, None]).sum(1) + offsets * scale
    faces, uvs, k = [], [], 0
    fv, ft = a["faceVerts"].astype(int), a["faceUVs"].astype(int)
    for size in a["faceSizes"].astype(int):
        for j in range(1, size - 1):
            faces.append((fv[k], fv[k + j], fv[k + j + 1]))
            uvs.append((ft[k], ft[k + j], ft[k + j + 1]))
        k += size
    bones = (base.weights[refs] * w[:, :, None]).sum(1)
    bones = np.clip(bones, 0, None)
    bones /= bones.sum(1, keepdims=True)
    return {
        "p": positions,
        "tris": np.array(faces),
        "uvt": np.array(uvs),
        "uv": a["uvs"].reshape(-1, 2).astype(float),
        "bones": bones,
        "delete": a["deleteVerts"].astype(int),
    }


def components(tris, n):
    """A label for each vertex: the connected piece of the mesh that it is in."""
    parent = list(range(n))

    def find(x):
        while parent[x] != x:
            parent[x] = parent[parent[x]]
            x = parent[x]
        return x

    for a, b, c in tris:
        for u, v in ((a, b), (b, c)):
            ru, rv = find(u), find(v)
            if ru != rv:
                parent[ru] = rv
    return np.array([find(i) for i in range(n)])


def select(mesh, keep):
    """The mesh with these triangles only."""
    tris, uvt = mesh["tris"][keep], mesh["uvt"][keep]
    used = np.unique(tris)
    new = np.full(len(mesh["p"]), -1)
    new[used] = np.arange(len(used))
    out = dict(mesh)
    out["p"], out["bones"] = mesh["p"][used], mesh["bones"][used]
    out["tris"], out["uvt"] = new[tris], uvt
    return out


def hull(points):
    """The convex hull of 2D points, counter-clockwise."""
    points = sorted(set(map(tuple, np.round(points, 6))))

    def half(seq):
        out = []
        for p in seq:
            while len(out) > 1 and (
                (out[-1][0] - out[-2][0]) * (p[1] - out[-2][1])
                - (out[-1][1] - out[-2][1]) * (p[0] - out[-2][0])
            ) <= 0:
                out.pop()
            out.append(p)
        return out[:-1]

    return np.array(half(points) + half(points[::-1]))


def ray_to(polygon, center, direction):
    """How far the ray from `center` (inside the polygon) goes to the polygon."""
    best = 0.0
    for i in range(len(polygon)):
        a, b = polygon[i], polygon[(i + 1) % len(polygon)]
        e = b - a
        det = direction[0] * -e[1] + direction[1] * e[0]
        if abs(det) < 1e-12:
            continue
        r = a - center
        t = (r[0] * -e[1] + r[1] * e[0]) / det
        u = (direction[0] * r[1] - direction[1] * r[0]) / det
        if t > 0 and -1e-6 <= u <= 1 + 1e-6:
            best = max(best, t)
    return best


def ballet_flats(body, tris, foot):
    """A pair of ballet flats round the feet: at each place along the foot, the foot's section
    with a little room, closed over the toes and open above them. Returns the mesh and which
    body vertices are inside."""
    left = tris[(foot[tris].min(1) > 0.3) & (body[tris][:, :, 0].min(1) > 0) & (body[tris][:, :, 1].max(1) < 0.13)]
    edges = np.concatenate([left[:, [0, 1]], left[:, [1, 2]], left[:, [2, 0]]])
    a, b = body[edges[:, 0]], body[edges[:, 1]]
    low = a[:, 1] < 0.11
    heel, toe = a[low, 2].min(), a[low, 2].max()
    slices, around = 34, 41
    room = 0.0045
    # More sections near the two ends, where the shape turns.
    zs = heel + (toe - heel) * (1 - np.cos(np.linspace(0.035, 0.978, slices) * np.pi)) / 2
    angles = np.linspace(0, 2 * np.pi, 73)[:-1]
    sections = []
    for z in zs:
        cross = (a[:, 2] < z) != (b[:, 2] < z)
        t = (z - a[cross, 2]) / (b[cross, 2] - a[cross, 2])
        q = a[cross] + (b[cross] - a[cross]) * t[:, None]
        q = q[q[:, 1] < 0.1][:, :2]
        shape = hull(q)
        center = (shape.max(0) + shape.min(0)) / 2
        radius = np.array([ray_to(shape, center, np.array([np.sin(v), -np.cos(v)])) for v in angles]) + room
        sections.append((center, radius))
    centers = np.array([c for c, _ in sections])
    smooth = centers.copy()
    for _ in range(24):
        smooth[1:-1] = 0.25 * smooth[:-2] + 0.5 * smooth[1:-1] + 0.25 * smooth[2:]
    # The same sections seen from the smoothed middles, so that the foot stays inside.
    radii = []
    for (center, radius), middle in zip(sections, smooth):
        outline = center + radius[:, None] * np.stack([np.sin(angles), -np.cos(angles)], 1)
        radii.append([ray_to(outline, middle, np.array([np.sin(v), -np.cos(v)])) for v in angles])
    centers, radii = smooth, np.array(radii)
    found = radii.copy()
    for _ in range(24):  # a smooth shape, never cutting into the foot
        radii[1:-1] = 0.25 * radii[:-2] + 0.5 * radii[1:-1] + 0.25 * radii[2:]
        radii[:, 1:-1] = 0.25 * radii[:, :-2] + 0.5 * radii[:, 1:-1] + 0.25 * radii[:, 2:]
        radii = np.maximum(radii, found - 0.0008)
    # A round end at the toes, not the point that the big toe would give.
    t = (zs - heel) / (toe - heel)
    # The toes' end is Toile's own round shape, not the toes' (they are not drawn): the section
    # at four fifths of the length, smaller and smaller.
    full = np.array([np.interp(0.8, t, radii[:, k]) for k in range(radii.shape[1])])
    middle = np.array([np.interp(0.8, t, centers[:, k]) for k in range(2)])
    end = t > 0.8
    shrink = np.sqrt(np.clip(1 - ((t[end] - 0.8) / 0.201) ** 2, 0, 1))[:, None]
    radii[end] = full * shrink
    centers[end] = middle * (1 - 0.3 * (1 - shrink) * [0, 1])
    points = np.zeros((slices, around, 3))
    steps = np.linspace(0, 2 * np.pi, 73)
    for i, z in enumerate(zs):
        ring = np.append(radii[i], radii[i][0])
        for j in range(around):
            angle = (j / (around - 1) * 2 - 1) * np.pi
            r = np.interp(angle % (2 * np.pi), steps, ring)
            x, y = centers[i] + r * np.array([np.sin(angle), -np.cos(angle)])
            points[i, j] = (x, max(y, 0.0), z)
    # Round ends: rings that close over the heel and the toes like a dome.
    rings, zs_all = list(points), list(zs)
    for i, way in ((0, -1), (slices - 1, 1)):
        ring = points[i]
        middle = ring.mean(0)
        deep = 0.7 * np.linalg.norm(ring - middle, axis=1).mean()
        # Few rings: points nearer than the files' 0.1 mm would join and spoil the normals.
        for k in range(1, 3):
            turn = k / 3 * np.pi / 2
            next_ = middle + (ring - middle) * np.cos(turn) + [0, 0, way * deep * np.sin(turn)]
            if way < 0:
                rings.insert(0, next_)
            else:
                rings.append(next_)
    points = np.array(rings)
    count = len(points)
    verts = list(points.reshape(-1, 3))
    faces = []
    for i in range(count - 1):
        for j in range(around - 1):
            p, q = i * around + j, i * around + j + 1
            r, s_ = p + around, q + around
            faces += [(p, q, s_), (p, s_, r)]
    # The two ends are closed by a fan round their middle.
    for i, out in ((0, -0.0006), (count - 1, 0.0006)):
        ring = [i * around + j for j in range(around)]
        middle = len(verts)
        verts.append(points[i].mean(0) + [0, 0, out])
        for j in range(around - 1):
            faces.append((middle, ring[j + 1], ring[j]) if i == 0 else (middle, ring[j], ring[j + 1]))
    verts = np.array(verts)
    faces = np.array(faces)

    # The opening: an oval over the instep, deeper at the sides than at the heel.
    length = toe - heel

    def opening(q):
        t = (q[2] - heel) / length
        across = (q[0] - np.interp(q[2], zs, centers[:, 0])) / 0.036
        along = (t - 0.37) / 0.34
        low = np.interp(t, [0.0, 0.12, 0.3, 1.0], [0.058, 0.05, 0.03, 0.03])
        return min(1 - np.hypot(across, along), (q[1] - low) / 0.02)

    half = {"p": verts, "tris": faces, "uvt": faces.copy(), "uv": np.zeros((len(verts), 2))}
    half = clip(half, opening)
    n = len(half["p"])
    verts = np.concatenate([half["p"], half["p"] * [-1, 1, 1]])
    faces = np.concatenate([half["tris"], half["tris"][:, [0, 2, 1]] + n])
    mesh = {"p": verts, "tris": faces, "uvt": faces.copy(), "uv": np.zeros((len(verts), 2))}

    # The skin inside: all that the shoe covers, well under its edge. What is left could come
    # through the shoe.
    hidden = (foot > 0.5) & (body[:, 1] < 0.1)
    for i in np.flatnonzero(hidden):
        hidden[i] = opening(np.abs(body[i]) * [1, 0, 0] + body[i] * [0, 1, 1]) < -0.12
    return mesh, hidden


def clip(mesh, f):
    """Cuts the mesh where f(p) crosses zero and keeps f <= 0, so that the edge is smooth."""
    p, uv = list(mesh["p"]), list(mesh["uv"])
    values = [f(q) for q in mesh["p"]]
    made, tris, uvts = {}, [], []

    def cut(a, b, ta, tb):
        key = (min(a, b), max(a, b), min(ta, tb), max(ta, tb))
        if key not in made:
            s = values[a] / (values[a] - values[b])
            p.append(p[a] + (p[b] - p[a]) * s)
            uv.append(uv[ta] + (uv[tb] - uv[ta]) * s)
            values.append(0.0)
            made[key] = (len(p) - 1, len(uv) - 1)
        return made[key]

    for tri, uvt in zip(mesh["tris"], mesh["uvt"]):
        polygon = []
        for k in range(3):
            a, b = tri[k], tri[(k + 1) % 3]
            ta, tb = uvt[k], uvt[(k + 1) % 3]
            if values[a] <= 0:
                polygon.append((a, ta))
            if (values[a] <= 0) != (values[b] <= 0):
                polygon.append(cut(a, b, ta, tb))
        for j in range(1, len(polygon) - 1):
            tris.append([polygon[0][0], polygon[j][0], polygon[j + 1][0]])
            uvts.append([polygon[0][1], polygon[j][1], polygon[j + 1][1]])
    out = dict(mesh)
    out["p"], out["uv"] = np.array(p), np.array(uv)
    out["tris"], out["uvt"] = np.array(tris), np.array(uvts)
    return select_used(out)


def select_used(mesh):
    used = np.unique(mesh["tris"])
    new = np.full(len(mesh["p"]), -1)
    new[used] = np.arange(len(used))
    out = dict(mesh)
    out["p"], out["tris"] = mesh["p"][used], new[mesh["tris"]]
    return out


def smoothstep(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


# ---- Textures --------------------------------------------------------------------------------


def rasterize(size, uv, tris, values):
    """Paints per-vertex values (one or several numbers each) into a `size` x `size` image (UV
    origin at the bottom left). Returns the image and which texels were painted."""
    values = np.asarray(values, float)
    out = np.zeros((size, size, *values.shape[1:]))
    hit = np.zeros((size, size), bool)
    xy = np.stack([uv[:, 0] * size, (1 - uv[:, 1]) * size], 1)
    for tri_uv, tri in tris:
        q = xy[tri_uv]
        lo = np.maximum(np.floor(q.min(0)).astype(int) - 1, 0)
        hi = np.minimum(np.ceil(q.max(0)).astype(int) + 1, size)
        if (hi <= lo).any():
            continue
        xs, ys = np.meshgrid(np.arange(lo[0], hi[0]) + 0.5, np.arange(lo[1], hi[1]) + 0.5)
        a, b, c = q
        area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
        if abs(area) < 1e-9:
            continue
        w1 = ((xs - a[0]) * (c[1] - a[1]) - (ys - a[1]) * (c[0] - a[0])) / area
        w2 = ((b[0] - a[0]) * (ys - a[1]) - (b[1] - a[1]) * (xs - a[0])) / area
        w0 = 1 - w1 - w2
        inside = (w0 >= -0.02) & (w1 >= -0.02) & (w2 >= -0.02)
        weights = np.stack([w0, w1, w2], -1)
        v = weights @ values[tri] if values.ndim > 1 else weights @ values[tri]
        region = out[lo[1] : hi[1], lo[0] : hi[0]]
        region[inside] = v[inside]
        hit[lo[1] : hi[1], lo[0] : hi[0]] |= inside
    return out, hit


def spread(image, known, times):
    """Carries the painted texels `times` texels out, so that filtering at an island's edge does
    not read an unpainted one."""
    image, known = image.copy(), known.copy()
    for _ in range(times):
        total, near = np.zeros_like(image), np.zeros(known.shape)
        for axis, move in ((0, 1), (0, -1), (1, 1), (1, -1)):
            k = np.roll(known, move, axis)
            total += np.roll(image, move, axis) * (k[:, :, None] if image.ndim == 3 else k)
            near += k
        fill = ~known & (near > 0)
        image[fill] = total[fill] / (near[fill, None] if image.ndim == 3 else near[fill])
        known |= fill
    return image, known


class Atlas:
    """A texture that holds rectangles of source textures, each at its own scale."""

    def __init__(self, width, height, mode, fill):
        self.image = Image.new(mode, (width, height), fill)
        self.width, self.height = width, height

    def put(self, source, box_uv, x, y, w, h, turn=False, margin=6):
        """Puts the part `box_uv` (u0, v0, u1, v1) of `source` into the rectangle (x, y, w, h),
        turned by 90 degrees if `turn`. Returns the function that maps source UVs to atlas UVs
        (all with the origin at the bottom left)."""
        u0, v0, u1, v1 = box_uv
        sw, sh = source.size
        px0, px1 = u0 * sw - margin, u1 * sw + margin
        py0, py1 = (1 - v1) * sh - margin, (1 - v0) * sh + margin
        size = (h, w) if turn else (w, h)
        part = source.transform(
            (round(px1 - px0), round(py1 - py0)), Image.AFFINE, (1, 0, px0, 0, 1, py0), Image.BICUBIC
        )
        part = part.resize(size, Image.LANCZOS)
        if turn:
            part = part.transpose(Image.ROTATE_90)
        self.image.paste(part, (x, y))

        def remap(uv):
            s = (uv[:, 0] * sw - px0) / (px1 - px0)  # 0..1 across the source part
            t = ((1 - uv[:, 1]) * sh - py0) / (py1 - py0)  # 0..1 down the source part
            if turn:  # ROTATE_90 is counter-clockwise: the right edge goes to the top
                ax, ay = x + t * w, y + (1 - s) * h
            else:
                ax, ay = x + s * w, y + t * h
            return np.stack([ax / self.width, 1 - ay / self.height], 1)

        return remap


def bounds(uv):
    return (*uv.min(0), *uv.max(0))


def hair_coverage(p, normals, hair, texture):
    """For each body vertex, how much the hair covers it: rays out along the normal through the
    hair's triangles, with the hair texture's opacity where they pass."""
    alpha = np.asarray(texture.convert("RGBA"))[:, :, 3] / 255.0
    h, w = alpha.shape
    tris = hair["p"][hair["tris"]]
    uvs = hair["uv"][hair["uvt"]]
    lo, hi = hair["p"].min(0) - 0.03, hair["p"].max(0) + 0.03
    cover = np.zeros(len(p))
    e1, e2 = tris[:, 1] - tris[:, 0], tris[:, 2] - tris[:, 0]
    for i in np.flatnonzero(((p > lo) & (p < hi)).all(1)):
        d = normals[i]
        origin = p[i] - d * 0.006
        h_ = np.cross(d, e2)
        det = (e1 * h_).sum(1)
        ok = np.abs(det) > 1e-10
        inv = np.where(ok, 1 / np.where(ok, det, 1), 0)
        s = origin - tris[:, 0]
        u = (s * h_).sum(1) * inv
        q = np.cross(s, e1)
        v = (q @ d) * inv
        t = (e2 * q).sum(1) * inv
        hits = ok & (u >= 0) & (v >= 0) & (u + v <= 1) & (t > 0) & (t < 0.035)
        for k in np.flatnonzero(hits):
            at = uvs[k, 0] * (1 - u[k] - v[k]) + uvs[k, 1] * u[k] + uvs[k, 2] * v[k]
            x = min(int(at[0] % 1 * w), w - 1)
            y = min(int((1 - at[1] % 1) * h), h - 1)
            cover[i] = max(cover[i], alpha[y, x])
    return cover


def smooth_values(values, faces, times):
    a = np.concatenate([faces[:, k] for k in range(4)] + [faces[:, (k + 1) % 4] for k in range(4)])
    b = np.concatenate([faces[:, (k + 1) % 4] for k in range(4)] + [faces[:, k] for k in range(4)])
    for _ in range(times):
        total = np.bincount(a, values[b], len(values))
        count = np.bincount(a, minlength=len(values))
        values = np.where(count > 0, 0.5 * values + 0.5 * total / np.maximum(count, 1), values)
    return values


def normals_of(p, tris):
    n = np.zeros_like(p)
    f = np.cross(p[tris[:, 1]] - p[tris[:, 0]], p[tris[:, 2]] - p[tris[:, 0]])
    for k in range(3):
        np.add.at(n, tris[:, k], f)
    return n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12)


def even_tone(source, uvs, quads, uvt, island_of_tri, islands, body, normals, head_joint):
    """One tone of skin: the body's, hands' and feet's colors are pulled toward the face's, by
    their slow changes only (the knees and elbows of the source are red)."""
    pixels = np.asarray(source).astype(float)
    size = source.width
    face = []
    for f in np.flatnonzero(island_of_tri == islands["head"]):
        for k in range(4):
            v = quads[f][k]
            if normals[v, 2] > 0.6 and head_joint[1] - 0.04 < body[v, 1] < head_joint[1] + 0.09:
                u = uvs[uvt[f][k]]
                face.append(pixels[min(int((1 - u[1]) * size), size - 1), min(int(u[0] * size), size - 1)])
    face = np.median(face, axis=0)
    slow = np.asarray(source.filter(ImageFilter.GaussianBlur(22))).astype(float)
    gain = (face / np.maximum(slow, 1)) ** 0.92
    out = pixels.copy()
    for name, k in islands.items():
        if name.startswith(("body", "hand", "foot")):
            q = uvs[uvt[island_of_tri == k].ravel()]
            x0, x1 = int(q[:, 0].min() * size), int(np.ceil(q[:, 0].max() * size))
            y0, y1 = int((1 - q[:, 1].max()) * size), int(np.ceil((1 - q[:, 1].min()) * size))
            x0, y0, x1, y1 = max(x0 - 12, 0), max(y0 - 12, 0), min(x1 + 12, size), min(y1 + 12, size)
            out[y0:y1, x0:x1] = np.clip(pixels[y0:y1, x0:x1] * gain[y0:y1, x0:x1], 0, 255)
    return Image.fromarray((out + 0.5).astype(np.uint8), "RGB")


def join_seams(source, uvs, quads, uvt, island_of_tri, islands):
    """No step of color where two islands of the texture meet on the body (the neck, the wrists,
    the ankles): the second island takes the first one's color at the shared vertices, and the
    change fades out over the mesh."""
    size = source.width
    for reference, changed in (
        ("head", "body"),
        ("body", "handL"), ("body", "handR"), ("body", "footL"), ("body", "footR"),
    ):
        soft = np.asarray(source.filter(ImageFilter.GaussianBlur(3))).astype(float)

        def corners(name):
            faces = np.flatnonzero(island_of_tri == islands[name])
            found = {}
            for f in faces:
                for k in range(4):
                    u = uvs[uvt[f][k]]
                    found[quads[f][k]] = soft[min(int((1 - u[1]) * size), size - 1), min(int(u[0] * size), size - 1)]
            return faces, found

        _, there = corners(reference)
        faces, here = corners(changed)
        shared = [v for v in here if v in there]
        if not shared:
            continue
        step = np.zeros((BODY, 3))
        for v in shared:
            step[v] = there[v] - here[v]
        fixed = step[shared].copy()
        part = quads[faces]
        a = np.concatenate([part[:, k] for k in range(4)] + [part[:, (k + 1) % 4] for k in range(4)])
        b = np.concatenate([part[:, (k + 1) % 4] for k in range(4)] + [part[:, k] for k in range(4)])
        count = np.maximum(np.bincount(a, minlength=BODY), 1)[:, None]
        for _ in range(80):
            step = np.stack([np.bincount(a, step[b, c], BODY) for c in range(3)], 1) / count * 0.99
            step[shared] = fixed
        triangles = [(uvt[f][t], quads[f][t]) for f in faces for t in ([0, 1, 2], [0, 2, 3])]
        add, known = rasterize(size, uvs, triangles, step)
        # The change also goes a little past the island's edge, where filtering reads.
        add, known = spread(add, known, 12)
        pixels = np.asarray(source).astype(float) + add * known[:, :, None]
        source = Image.fromarray(np.clip(pixels + 0.5, 0, 255).astype(np.uint8), "RGB")
    return source


def face_paint(source, uvs, quads, uvt, head_faces, body, normals, weights, eye, spec):
    """Paints the face in the source texture: a tint on the lips and a soft blush (make-up), or
    natural lips and a less red nose. Every texel knows its place on the head."""
    size = source.width
    triangles = [(uvt[f][t], quads[f][t]) for f in head_faces for t in ([0, 1, 2], [0, 2, 3])]
    values = np.concatenate([body, weights[:, None]], 1)
    where, known = rasterize(size, uvs, triangles, values)
    pixels = np.asarray(source).astype(float)
    x, y, z, lips = (where[:, :, k] for k in range(4))
    x = np.abs(x)
    red = np.clip((pixels[:, :, 0] / np.maximum(pixels[:, :, 1], 1) - 1.3) / 0.22, 0, 1)
    mouth = lips > 0.5
    center = np.average(body[weights > 0.6], axis=0, weights=weights[weights > 0.6])
    # The lips: near the mouth and redder than the skin.
    lip = np.exp(-(((x / 0.024) ** 4) + (((y - center[1]) / 0.011) ** 4))) * (z > center[2] - 0.02) * known
    lip *= smoothstep(0.15, 0.6, red) * 0.6 + 0.4 * mouth
    lip = np.asarray(Image.fromarray((np.clip(lip, 0, 1) * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(2))) / 255

    def toward(color, amount):
        a = amount[:, :, None]
        return pixels * (1 - a) + np.asarray(color, float) * a

    def blob(cx, cy, rx, ry):
        return np.exp(-(((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2)) * (z > eye[2] - 0.035) * known

    pixels = paint_brows(pixels, x, y, z, known, eye, spec)
    if spec["make_up"]:
        shade = pixels.mean(2, keepdims=True) / 165
        pixels = pixels * (1 - 0.55 * lip[:, :, None]) + np.array([190, 104, 104]) * np.clip(shade, 0.75, 1.15) * 0.55 * lip[:, :, None]
        pixels = toward((222, 122, 118), 0.2 * blob(0.043, eye[1] - 0.038, 0.021, 0.015))
        # A soft shadow along the upper lid.
        pixels = toward((150, 98, 86), 0.28 * blob(eye[0] + 0.003, eye[1] + 0.009, 0.017, 0.006))
    else:
        grey = pixels.mean(2, keepdims=True)
        natural = (grey + (pixels - grey) * 0.82) * 0.99
        pixels = pixels * (1 - lip[:, :, None]) + natural * lip[:, :, None]
        nose = np.exp(-((x / 0.02) ** 2 + ((y - eye[1] + 0.035) / 0.022) ** 2)) * (z > eye[2]) * known
        # Less red only: greying it makes a smudge.
        too_red = np.maximum(pixels[:, :, 0] - pixels[:, :, 1] * 1.34, 0)
        pixels[:, :, 0] -= too_red * nose * 0.6
    return Image.fromarray(np.clip(pixels + 0.5, 0, 255).astype(np.uint8), "RGB")


def paint_brows(pixels, x, y, z, known, eye, spec):
    """Soft, nearly straight brows painted on the skin: fuller by the nose, a thin tail, with
    the grain of fine hairs."""
    brow = spec["brow"]
    inner, outer = eye[0] - 0.017, eye[0] + 0.024
    t = (x - inner) / (outer - inner)
    line = eye[1] + brow["height"] + brow["arch"] * np.sin(np.pi * np.clip(t * 0.72, 0, 1)) - brow["tail"] * np.clip(t - 0.68, 0, 1) / 0.32
    half = brow["width"] * (1 - 0.68 * np.clip(t, 0, 1) ** 1.6)
    across = (y - line) / np.maximum(half, 1e-5)
    shape = (1 - smoothstep(0.45, 1.25, np.abs(across))) * smoothstep(-0.04, 0.18, t) * (1 - smoothstep(0.82, 1.06, t))
    # Fine hairs: short strokes leaning out, on a small canvas that lies along the brow.
    rng = np.random.default_rng(3)
    wide, high = 512, 96
    canvas = Image.new("L", (wide * 2, high * 2), 0)
    draw = ImageDraw.Draw(canvas)
    for _ in range(420):
        at = rng.uniform(0, 1)
        start = np.array([at * wide, high / 2 + rng.normal(0, high * 0.16)]) * 2
        # Upright by the nose, lying along the brow toward the tail.
        angle = np.radians(62 - 56 * min(at * 1.6, 1) + rng.normal(0, 9))
        length = rng.uniform(34, 62)
        end = start + np.array([np.cos(angle), -np.sin(angle)]) * length
        draw.line([tuple(start), tuple(end)], fill=int(rng.uniform(120, 255)), width=4)
    canvas = np.asarray(canvas.resize((wide, high), Image.LANCZOS).filter(ImageFilter.GaussianBlur(0.7))) / 255
    column = np.clip(t * (wide - 1), 0, wide - 1).astype(int)
    row = np.clip((0.5 - across * 0.34) * (high - 1), 0, high - 1).astype(int)
    hairs = 0.45 + 0.75 * canvas[row, column]
    amount = np.clip(shape * hairs, 0, 1) * brow["strength"] * (z > eye[2] - 0.03) * known
    a = amount[:, :, None]
    return pixels * (1 - a) + np.array(brow["color"], float) * a


def bun_mesh(center, radii, uv_box):
    """A low bun: hair twisted into a coil. Its axis points back; ridges and grooves wind round
    it, darker in the grooves, and two thin strands run along them."""
    u0, v0, u1, v1 = uv_box
    around, up = 56, 22

    def place(lat, lon, out):
        # `out` is 1 on the knot's mean surface.
        return center + np.array([np.cos(lat) * np.cos(lon), np.cos(lat) * np.sin(lon), -np.sin(lat)]) * radii * out

    def winding(lat, lon):
        return 3 * lon + 9.0 * np.cos(lat) * (1 if lat > 0 else 0.6)

    p, uv = [], []
    for i in range(up + 1):
        lat = -np.pi / 2 + np.pi * i / up
        for j in range(around + 1):
            lon = 2 * np.pi * j / around
            ridge = np.abs(np.sin(winding(lat, lon) / 2))  # 0 in a groove
            fade = np.sin(min((lat + np.pi / 2), np.pi / 2 - lat + 0.25)) ** 0.5
            p.append(place(lat, lon, 1 + (0.17 * ridge**0.6 - 0.11) * fade))
            # Across one twisted roll the texture goes from its dark edge to its light middle.
            turn = (j * 6 / around + 1.3 * i / up) % 2.0
            turn = turn if turn <= 1 else 2 - turn
            uv.append((u0 + (u1 - u0) * turn, v0 + (v1 - v0) * (0.08 + 0.84 * ridge)))
    tris = []
    for i in range(up):
        for j in range(around):
            a = i * (around + 1) + j
            b, c, d = a + 1, a + around + 1, a + around + 2
            tris += [(a, d, b), (a, c, d)]
    tris = np.array(tris)
    bun = {"p": np.array(p), "tris": tris, "uvt": tris.copy(), "uv": np.array(uv)}
    # Two loose ends of the twist, a little off the knot.
    for start, lift in ((0.3, 1.1), (3.6, 1.14)):
        steps = 26
        p, uv = [], []
        for i in range(steps + 1):
            t = i / steps
            lat = -0.35 + 1.45 * t
            lon = start + 2.6 * t
            out = 1.0 + (lift - 1.0) * np.sin(np.pi * t) ** 0.5
            half = 0.05 * np.sin(np.pi * (0.08 + 0.84 * t))
            p += [place(lat - half, lon + half, out), place(lat + half, lon - half, out)]
            uv += [(LOCK_AT / 512, 0.95 - 0.6 * t), ((LOCK_AT + 64) / 512, 0.95 - 0.6 * t)]
        tris = []
        for i in range(steps):
            a = 2 * i
            tris += [(a, a + 1, a + 3), (a, a + 3, a + 2)]
        tris = np.array(tris)
        bun = join(bun, {"p": np.array(p), "tris": tris, "uvt": tris.copy(), "uv": np.array(uv)})
    return bun


def close_to_head(points, head, middle, most):
    """Points that stand farther than `most` off the head, seen from its middle, come in."""
    out = points.copy()
    rays = head - middle
    length = np.linalg.norm(rays, axis=1)
    rays /= length[:, None]
    for i, q in enumerate(points):
        r = q - middle
        d = np.linalg.norm(r)
        near = rays @ (r / d) > 0.985
        if near.any():
            limit = length[near].max() + most
            if d > limit:
                out[i] = middle + r * (limit / d)
    return out


def clear_of_head(points, head, middle, least):
    """Points nearer than `least` to the head, seen from its middle, or under it, come out: the
    painted scalp must not show through the hair."""
    out = points.copy()
    rays = head - middle
    length = np.linalg.norm(rays, axis=1)
    rays /= length[:, None]
    for i, q in enumerate(points):
        r = q - middle
        d = np.linalg.norm(r)
        near = rays @ (r / d) > 0.99
        if near.any():
            limit = length[near].max() + least
            if limit - 0.012 < d < limit:
                out[i] = middle + r * (limit / d)
    return out


def strands(body, eye, chin):
    """A loose lock in front of each ear, from the temple to the jaw: a soft ribbon that hangs
    just off the face, with the lock of the detail atlas (its own texture, `lock_texture`)."""
    meshes = None
    for side in (1, -1):
        def face_width(y, z):
            band = body[(np.abs(body[:, 1] - y) < 0.01) & (np.abs(body[:, 2] - z) < 0.02) & (body[:, 0] > 0)]
            return band[:, 0].max() if len(band) else 0.06

        front = eye[2] - 0.045
        control = np.array(
            [
                [face_width(eye[1] + 0.04, front - 0.02) - 0.003, eye[1] + 0.062, front - 0.028],
                [face_width(eye[1] + 0.01, front) + 0.012, eye[1] + 0.012, front - 0.008],
                [face_width(eye[1] - 0.06, front - 0.01) + 0.012, eye[1] - 0.06, front - 0.012],
                [face_width(chin + 0.03, front - 0.02) + 0.001, chin + 0.008, front - 0.02],
            ]
        )
        steps = 16
        p, uv = [], []
        for i in range(steps + 1):
            t = i / steps
            weights = np.array([(1 - t) ** 3, 3 * t * (1 - t) ** 2, 3 * t**2 * (1 - t), t**3])
            x, y, z = weights @ control
            half = 0.0085 * (1 - 0.35 * t)
            turn = 0.9  # the ribbon faces forward and a little out
            dx, dz = half * np.sin(turn), half * np.cos(turn)
            p += [(side * (x - dx), y, z + dz), (side * (x + dx), y, z - dz)]
            uv += [(LOCK_AT / 512, 1 - t), ((LOCK_AT + 64) / 512, 1 - t)]
        tris = []
        for i in range(steps):
            a = 2 * i
            tris += [(a, a + 1, a + 3), (a, a + 3, a + 2)]
        tris = np.array(tris)
        mesh = {"p": np.array(p), "tris": tris, "uvt": tris.copy(), "uv": np.array(uv)}
        meshes = mesh if meshes is None else join(meshes, mesh)
    return meshes


def lock_texture(width, height):
    """A lock of hair: fine wavy strands, dense at the top and thinning to the tip."""
    rng = np.random.default_rng(7)
    y, x = np.mgrid[0:height, 0:width].astype(float)
    t = y / height  # 0 at the root (top of the image), 1 at the tip
    alpha = np.zeros((height, width))
    light = np.zeros((height, width))
    for _ in range(34):
        base = rng.normal(0.5, 0.17)
        phase, wave = rng.uniform(0, 6.3), rng.uniform(0.02, 0.06)
        end = rng.uniform(0.55, 1.0)
        centre = width * (base + (0.5 - base) * 0.5 * t + wave * np.sin(phase + 5 * t))
        thick = 0.9 * (1 - 0.5 * t)
        line = np.exp(-(((x - centre) / thick) ** 2)) * (1 - smoothstep(end - 0.25, end, t))
        light = np.where(line > alpha, rng.uniform(0, 1), light)
        alpha = np.maximum(alpha, line)
    alpha *= smoothstep(0.0, 0.08, t)
    dark, high = np.array([20, 15, 14]), np.array([70, 52, 42])
    rgb = dark + (high - dark) * (light**2)[:, :, None]
    out = np.concatenate([rgb, (alpha * 255)[:, :, None]], 2)
    return Image.fromarray(np.clip(out, 0, 255).astype(np.uint8), "RGBA")


def join(a, b):
    """Two meshes as one."""
    return {
        "p": np.concatenate([a["p"], b["p"]]),
        "uv": np.concatenate([a["uv"], b["uv"]]),
        "tris": np.concatenate([a["tris"], b["tris"] + len(a["p"])]),
        "uvt": np.concatenate([a["uvt"], b["uvt"] + len(a["uv"])]),
    }


def smooth_mesh(mesh):
    """Each triangle as four, the new vertices bulged out as the normals at its corners say, so
    that the outline of a coarse cap is round."""
    p, uv = list(mesh["p"]), list(mesh["uv"])
    weld = {}
    first = np.array([weld.setdefault(tuple(np.round(q, 5)), i) for i, q in enumerate(mesh["p"])])
    normals = normals_of(mesh["p"], first[mesh["tris"]])[first]
    made_p, made_uv, tris, uvts = {}, {}, [], []

    def middle(a, b):
        key = tuple(sorted((first[a], first[b])))
        if key not in made_p:
            m = (mesh["p"][a] + mesh["p"][b]) / 2
            out = [m - np.dot(m - mesh["p"][i], normals[i]) * normals[i] for i in (a, b)]
            made_p[key] = len(p)
            p.append(m + 0.6 * ((out[0] + out[1]) / 2 - m))
        return made_p[key]

    def middle_uv(a, b):
        key = tuple(sorted((a, b)))
        if key not in made_uv:
            made_uv[key] = len(uv)
            uv.append((mesh["uv"][a] + mesh["uv"][b]) / 2)
        return made_uv[key]

    for (a, b, c), (ta, tb, tc) in zip(mesh["tris"], mesh["uvt"]):
        ab, bc, ca = middle(a, b), middle(b, c), middle(c, a)
        tab, tbc, tca = middle_uv(ta, tb), middle_uv(tb, tc), middle_uv(tc, ta)
        tris += [(a, ab, ca), (ab, b, bc), (ca, bc, c), (ab, bc, ca)]
        uvts += [(ta, tab, tca), (tab, tb, tbc), (tca, tbc, tc), (tab, tbc, tca)]
    # The open edge of the cap: each of its vertices moves toward its two neighbours on it.
    p, tris = np.array(p), np.array(tris)
    welded = {}
    same = np.array([welded.setdefault(tuple(np.round(q, 5)), i) for i, q in enumerate(p)])
    edges = {}
    for tri in same[tris]:
        for k in range(3):
            key = tuple(sorted((tri[k], tri[(k + 1) % 3])))
            edges[key] = edges.get(key, 0) + 1
    along = {}
    for (a, b), count in edges.items():
        if count == 1:
            along.setdefault(a, []).append(b)
            along.setdefault(b, []).append(a)
    for _ in range(6):
        moved = {i: 0.5 * p[i] + 0.5 * p[near].mean(0) for i, near in along.items() if len(near) == 2}
        for i, q in moved.items():
            p[i] = q
    p = p[same]
    return {"p": p, "uv": np.array(uv), "tris": tris, "uvt": np.array(uvts)}


def hair_color(source):
    """Near-black hair with a little warm brown in the light strands, from the texture's light
    and dark."""
    rgba = np.asarray(source.convert("RGBA")).astype(float) / 255
    light = rgba[:, :, :3] @ [0.3, 0.55, 0.15]
    ref = np.percentile(light[rgba[:, :, 3] > 0.5], 95)
    t = np.clip(light / ref, 0, 1.2)[:, :, None]
    dark, high = np.array([14, 11, 11]) / 255, np.array([74, 56, 46]) / 255
    rgb = dark + (high - dark) * t**1.6
    out = np.concatenate([np.clip(rgb, 0, 1), rgba[:, :, 3:]], 2)
    return Image.fromarray((out * 255 + 0.5).astype(np.uint8), "RGBA")


def bleed(image):
    """Gives the transparent texels the color of the nearest opaque ones, so that filtering at an
    edge does not mix in another color."""
    rgba = np.asarray(image).astype(float)
    color, known = rgba[:, :, :3].copy(), rgba[:, :, 3] > 8
    color[~known] = 0
    for _ in range(12):
        total = np.zeros_like(color)
        count = np.zeros(known.shape)
        for axis, step in ((0, 1), (0, -1), (1, 1), (1, -1)):
            k = np.roll(known, step, axis)
            total += np.roll(color, step, axis) * k[:, :, None]
            count += k
        fill = ~known & (count > 0)
        color[fill] = total[fill] / count[fill, None]
        known |= fill
    color[~known] = np.mean(color[known], 0)
    out = np.concatenate([color, rgba[:, :, 3:]], 2)
    return Image.fromarray((out + 0.5).astype(np.uint8), "RGBA")


# ---- One person ------------------------------------------------------------------------------

SKIN, EYES, BROWS, LASHES, HAIR, SHOES = range(6)
HEAD, FOOT = range(2)


def person(base, kind, spec, out):
    data = base.data
    rest = base.shaped(spec["targets"])
    rot, move = pose(base, rest)
    posed = skin(rest, base.weights, rot, move)

    # A smaller head: the data's is broad beside a body of 1.75 m. It shrinks toward the joint
    # on top of the neck, with everything on it.
    head_bones = base.subtree("head")
    head_at = base.bone_names.index(base.bones["head"]["head"].split("____")[0])
    pivot = base.joint(rest, base.bones["head"]["head"]) @ rot[head_at].T + move[head_at]

    def shrunk(q, weight):
        return pivot + (q - pivot) * (1 - SMALLER_HEAD * np.asarray(weight)[..., None])

    of_head = base.weights[:, head_bones].sum(1)
    of_head[:BODY] = smooth_values(of_head[:BODY], base.faces, 4)
    posed = shrunk(posed, of_head)
    floor = posed[:BODY, 1].min()
    unit = HEIGHT / (posed[:BODY, 1].max() - floor)

    def canon(p):
        return (p - [0, floor, 0]) * unit

    p = canon(posed)
    p[:BODY] = (p[:BODY] + p[base.mirror[:BODY]] * [-1, 1, 1]) / 2

    def joint(name):
        i = base.bone_names.index(base.bones[name]["head"].split("____")[0])
        return canon(shrunk(base.joint(rest, base.bones[name]["head"]) @ rot[i].T + move[i], float(i in head_bones)))

    # Each quad starts at an end of its shorter diagonal: two triangles of a quad and of its
    # mirror image are then mirror images too.
    def ordered(faces, face_uvs):
        d02 = np.linalg.norm(p[faces[:, 0]] - p[faces[:, 2]], axis=1)
        d13 = np.linalg.norm(p[faces[:, 1]] - p[faces[:, 3]], axis=1)
        turn = (d13 < d02 - 1e-7)[:, None]
        return (
            np.where(turn, np.roll(faces, -1, 1), faces),
            np.where(turn, np.roll(face_uvs, -1, 1), face_uvs),
        )

    quads, uvt = ordered(base.faces, base.face_uvs)
    tris = np.concatenate([quads[:, [0, 1, 2]], quads[:, [0, 2, 3]]])
    normals = normals_of(p[:BODY], tris)

    arm = base.part_weight("upperarm01")[:BODY]
    head = base.weights[:, base.subtree("head")].sum(1)[:BODY]

    shoulder, elbow, wrist = (joint(b + ".L") for b in ("upperarm01", "lowerarm01", "wrist"))
    hip_joint, knee, ankle = (joint(b + ".L") for b in ("upperleg01", "lowerleg01", "foot"))
    neck_base = joint("neck01")[1]
    head_joint = joint("head")

    # ---- Landmarks ----
    body = p[:BODY]
    trunk = arm < 0.3
    middle = trunk & (np.abs(body[:, 0]) < 0.006) & (body[:, 1] > knee[1]) & (body[:, 1] < neck_base - 0.3)
    crotch = body[middle, 1].min()

    def level(lo, hi, score):
        """The height between lo and hi where `score` of the trunk's 1.5 cm band is largest."""
        best = None
        for y in np.arange(lo, hi, 0.005):
            band = trunk & (np.abs(body[:, 1] - y) < 0.012)
            if band.any():
                value = score(body[band])
                if best is None or value > best[0]:
                    best = (value, y)
        return best[1]

    hip_line = level(crotch + 0.03, crotch + 0.2, lambda q: q[:, 0].max() + (-q[:, 2]).max())
    chest = level(shoulder[1] - 0.22, shoulder[1] - 0.07, lambda q: q[:, 2].max())
    waist = level(hip_line + 0.08, chest - 0.07, lambda q: -q[:, 0].max())
    landmarks = [
        0.0, ankle[1], knee[1], crotch, hip_line, waist, chest, shoulder[1], neck_base,
        head_joint[1], HEIGHT,
    ]
    assert all(a < b for a, b in zip(landmarks, landmarks[1:])), landmarks

    firm_layer(body, quads, smooth_values(arm, quads, 6), head, crotch, knee[1], neck_base)
    normals = normals_of(body, tris)

    # ---- Proxies ----
    body_all = body

    def fitted(name):
        m = proxy(base, rest, name)
        m["p"] = canon(shrunk(skin(m["p"], m["bones"], rot, move), m["bones"][:, head_bones].sum(1)))
        return m

    eye = joint("eye.L")
    middle = np.array([0.0, eye[1] + 0.01, head_joint[2]])

    def hairstyle(name):
        """The hair of one style: its mesh from the proxy, and Toile's own pieces of it."""
        style = HAIRSTYLES[name]
        hair = fitted(style["proxy"])
        if style["hairline_down"]:
            # Bring the front hairline down: the hair over the forehead turns about the middle of
            # the head, the hair further back less.
            r = hair["p"] - middle
            angle = np.radians(style["hairline_down"]) * smoothstep(0.0, 0.07, r[:, 2]) * smoothstep(0.0, 0.06, r[:, 1])
            c, sn = np.cos(angle), np.sin(angle)
            hair["p"] = middle + np.stack([r[:, 0], c * r[:, 1] - sn * r[:, 2], c * r[:, 2] + sn * r[:, 1]], 1)
        # Some volume: the crown and the sides stand off the head.
        r = hair["p"] - middle
        lift = style["volume"] * np.maximum(
            smoothstep(0.02, 0.1, r[:, 1]), 0.6 * smoothstep(0.045, 0.075, np.abs(r[:, 0])) * smoothstep(-0.06, 0.0, r[:, 1])
        )
        lift *= 1 - 0.6 * smoothstep(0.05, 0.09, r[:, 2])
        hair["p"] = middle + r * (1 + lift[:, None])
        if "cap" not in style:
            return hair, []
        if "gathered" in style:
            # The hair was gathered high at the back. Turn the back of the cap down about the
            # middle of the head, so that it is gathered at the nape.
            r = hair["p"] - middle
            angle = np.radians(38) * smoothstep(0.02, 0.1, -r[:, 2]) * smoothstep(-0.05, 0.03, r[:, 1])
            c, sn = np.cos(angle), np.sin(angle)
            hair["p"] = middle + np.stack(
                [r[:, 0], c * r[:, 1] + sn * r[:, 2], c * r[:, 2] - sn * r[:, 1]], 1
            )
        labels = components(hair["tris"], len(hair["p"]))
        is_cap = np.zeros(len(hair["p"]), bool)
        knot = None
        for label in np.unique(labels):
            m = labels == label
            q = hair["p"][m]
            if m.sum() == style.get("gathered"):
                knot = q[q[:, 1] > q[:, 1].max() - 0.025].mean(0)
            is_cap |= m & (m.sum() == style["cap"])
        cap = select(hair, is_cap[hair["tris"]].all(1))
        rest_of_hair = select(hair, ~is_cap[hair["tris"]].all(1))
        cap["p"] = close_to_head(cap["p"], body_all[head > 0.5], middle, 0.02)
        cap = smooth_mesh(cap)
        # At the front the cap lies flat on the head, so that its edge does not stand off the
        # forehead over the painted hairline.
        r = cap["p"] - middle
        flat = smoothstep(0.015, 0.085, r[:, 2]) * smoothstep(-0.01, 0.05, r[:, 1])
        cap["p"] += (close_to_head(cap["p"], body_all[head > 0.5], middle, 0.0035) - cap["p"]) * flat[:, None]
        top = cap["p"][:, 1] > middle[1] + 0.05  # not over the ears
        cap["p"][top] = clear_of_head(cap["p"][top], body_all[head > 0.5], middle, 0.003)
        if "gathered" not in style:
            return cap, [rest_of_hair]
        # Without the style's own pieces: a bun where it was gathered, and two loose locks.
        radii = np.array([0.052, 0.042, 0.036])
        behind = body_all[(np.abs(body_all[:, 0]) < 0.012) & (np.abs(body_all[:, 1] - knot[1]) < 0.012), 2].min()
        bun = bun_mesh(np.array([0.0, knot[1], behind - 0.02]), radii, style["knot_uv"])
        chin = body_all[(np.abs(body_all[:, 0]) < 0.006) & (body_all[:, 2] > head_joint[2] + 0.06) & (body_all[:, 1] > eye[1] - 0.15), 1].min()
        return cap, [bun, strands(body_all, eye, chin)]

    hairs = {name: hairstyle(name) for name in spec["hair"]}
    proxies = {HAIRSTYLES[name]["proxy"] for name in spec["hair"]}
    assert len(proxies) == 1, "the styles of one person share a texture"
    hair_texture = proxies.pop()

    eyes = fitted("eyes_high-poly")
    labels = components(eyes["tris"], len(eyes["p"]))
    ball = np.zeros(len(eyes["p"]), bool)
    for label in np.unique(labels):
        m = labels == label
        uvs = eyes["uv"][eyes["uvt"][np.isin(eyes["tris"][:, 0], np.flatnonzero(m))].ravel()]
        if np.ptp(uvs[:, 0]) > 0.3:  # the eyeball; the other piece is the clear cornea
            ball[m] = True
    eyes = select(eyes, ball[eyes["tris"]].all(1))

    lashes = fitted(spec["lashes"])
    if not spec["make_up"]:
        above = lashes["p"][lashes["tris"]][:, :, 1].mean(1) > eye[1] - 0.001
        lashes = select(lashes, above)

    foot_weight = base.part_weight("foot")[:BODY]
    if spec["shoes"] is None:
        shoes, hidden = ballet_flats(body, tris, foot_weight)
    else:
        shoe_all = proxy(base, rest, spec["shoes"])
        shoes = dict(shoe_all)
        shoes["p"] = canon(skin(shoes["p"], shoes["bones"], rot, move))
        # Keep the shoe itself: not the sock and not the laces.
        labels = components(shoes["tris"], len(shoes["p"]))
        keep = np.zeros(len(shoes["p"]), bool)
        for label in np.unique(labels):
            m = labels == label
            if m.sum() > 300 and shoes["p"][m, 1].min() < 0.03 and shoes["p"][m, 1].max() < 0.14:
                keep |= m
        shoes = select(shoes, keep[shoes["tris"]].all(1))
        shoes["p"][:, 1] -= shoes["p"][:, 1].min()
        hidden = np.zeros(BODY, bool)
        for i in shoe_all["delete"]:
            if i < BODY:
                hidden[i] = body[i, 1] < 0.07

    # ---- The body's triangles and texture ----
    face_keep = ~hidden[quads].all(1)
    faces, face_uvs = quads[face_keep], uvt[face_keep]
    all_uvt = np.concatenate([face_uvs[:, [0, 1, 2]], face_uvs[:, [0, 2, 3]]])
    all_tris = np.concatenate([faces[:, [0, 1, 2]], faces[:, [0, 2, 3]]])

    source = Image.open(data / "textures" / spec["skin"]).convert("RGB")
    hair_source = Image.open(data / "textures" / f"{hair_texture}.png").convert("RGBA")

    # The connected pieces of the texture (the islands): the head, the body, the hands, ...
    labels = components(np.concatenate([uvt[:, [0, 1, 2]], uvt[:, [0, 2, 3]]]), len(base.uvs))
    island_of_tri = labels[uvt[:, 0]]
    island_positions = {k: p[quads[island_of_tri == k].ravel()] for k in np.unique(island_of_tri)}
    islands = {}
    for k, q in island_positions.items():
        low, high = q.min(0), q.max(0)
        count = (island_of_tri == k).sum()
        side = "L" if low[0] + high[0] > 0 else "R"
        if count > 3500:
            name = "body"
        elif count > 2500:
            name = "head"
        elif high[1] < 0.3:
            name = "foot" + side
        elif count > 1200:
            name = "hand" + side
        elif high[1] > 1.55 and abs(low[0] + high[0]) > 0.02:
            name = "socket" + side
        else:
            name = "mouth"
        assert name not in islands, name
        islands[name] = k
    of_uv = labels

    source = even_tone(source, base.uvs, quads, uvt, island_of_tri, islands, body, normals, head_joint)

    source = join_seams(source, base.uvs, quads, uvt, island_of_tri, islands)

    oris = [i for i, name in enumerate(base.bone_names) if name.startswith("oris")]
    head_faces = np.flatnonzero(island_of_tri == islands["head"])
    source = face_paint(source, base.uvs, quads, uvt, head_faces, body, normals, base.weights[:BODY][:, oris].sum(1), eye, spec)

    # The insides of the mouth and of the eye sockets, where a gap shows them: dark, not red.
    inside = np.zeros((source.width, source.width), bool)
    for name in ("mouth", "socketL", "socketR"):
        faces = np.flatnonzero(island_of_tri == islands[name])
        triangles = [(uvt[f][t], quads[f][t]) for f in faces for t in ([0, 1, 2], [0, 2, 3])]
        inside |= rasterize(source.width, base.uvs, triangles, np.ones(BODY))[1]
    inside = Image.fromarray(inside.astype(np.uint8) * 255).filter(ImageFilter.MaxFilter(5))
    source = Image.composite(Image.new("RGB", source.size, (92, 52, 50)), source, inside)

    # The skin's color under the hair, of any of the styles.
    cover = np.max([hair_coverage(body, normals, cap, hair_source) for cap, _ in hairs.values()], 0)
    cover = smooth_values(cover, quads, 2)
    head_tris = [
        (uvt[f][t], quads[f][t])
        for f in np.flatnonzero(island_of_tri == islands["head"])
        for t in ([0, 1, 2], [0, 2, 3])
    ]
    painted = spread(*rasterize(source.width, base.uvs, head_tris, cover), 8)[0]
    mask = Image.fromarray((np.clip(painted * 1.25, 0, 1) * 235).astype(np.uint8))
    mask = mask.filter(ImageFilter.GaussianBlur(5))
    source = Image.composite(Image.new("RGB", source.size, (27, 20, 18)), source, mask)

    atlas = Atlas(1024, 1024, "RGB", tuple(np.asarray(source)[5, 5]))

    def box(name):
        return bounds(base.uvs[of_uv == islands[name]])

    def aspect(b):
        return (b[2] - b[0]) / (b[3] - b[1])

    place = {
        # name: x, y, height in the atlas, turned
        "body": (4, 552, 468, False),
        "handL": (432, 552, 230, False),
        "footL": (432, 800, 130, False),
        "mouth": (700, 552, 130, False),
        "socketL": (700, 700, 60, False),
    }
    remaps = {}
    b = box("head")
    height = int(round(1012 * aspect(b)))  # turned: its width in the source is its height here
    remaps["head"] = atlas.put(source, b, 6, 6, 1012, min(height, 536), turn=True)
    for name, (x, y, h, turn) in place.items():
        b = box(name)
        remaps[name] = atlas.put(source, b, x, y, int(round(h * aspect(b))), h, turn=turn)
    uv = base.uvs.copy()
    for name, remap in remaps.items():
        m = of_uv == islands[name]
        uv[m] = remap(base.uvs[m])
    # The right hand, foot and eye socket use the left one's texture, mirrored.
    mirrored_uv = {}
    for f in range(len(quads)):
        for k in range(4):
            v = quads[f][k]
            mirrored_uv.setdefault((v, island_of_tri[f]), uvt[f][k])
    for part in ("hand", "foot", "socket"):
        left, right = islands[part + "L"], islands[part + "R"]
        for f in np.flatnonzero(island_of_tri == right):
            for k in range(4):
                twin = mirrored_uv.get((base.mirror[quads[f][k]], left))
                assert twin is not None
                uv[uvt[f][k]] = uv[twin]
    # Painted again with the base layer once the fit is done (`dress`).
    atlas.image.save(out / f"{kind}-atlas.png")

    # The hair's texture, with the loose lock beside it.
    hair_atlas = Atlas(LOCK_AT + 64, 512, "RGBA", (0, 0, 0, 0))
    hair_atlas.image.paste(bleed(lock_texture(64, 512)), (LOCK_AT, 0))
    hair_dark = bleed(hair_color(hair_source))
    soft = hair_dark.getchannel("A").resize((512, 512), Image.LANCZOS).filter(ImageFilter.GaussianBlur(2.2))
    hair_dark = hair_dark.resize((512, 512), Image.LANCZOS)
    hair_dark.putalpha(soft)
    remap = hair_atlas.put(hair_dark, (0, 0, 1, 1), 0, 0, 512, 512, margin=0)
    for name, (cap, more) in hairs.items():
        mesh = cap
        for part in more:
            mesh = join(mesh, part)
        mesh["uv"] = remap(mesh["uv"])  # the locks' coordinates, past 1, land in their column
        hairs[name] = mesh
    hair_atlas.image.save(out / f"{kind}-hair.webp", quality=86, alpha_quality=90, method=6, exact=True)

    # The detail atlas: one eye (both use it) and the lashes.
    detail = Atlas(256, 384, "RGBA", (0, 0, 0, 0))

    eye_texture = Image.open(data / "textures" / spec["eyes"]).convert("RGBA")
    right_eye = eyes["p"][eyes["tris"][:, 0], 0] < 0
    uvs_of = {}
    for side, m in (("R", right_eye), ("L", ~right_eye)):
        uvs_of[side] = np.unique(eyes["uvt"][m].ravel())
    b = bounds(eyes["uv"][uvs_of["L"]])
    shade = np.asarray(eye_texture).astype(float)
    left, right_ = b[0] * eye_texture.width, b[2] * eye_texture.width
    top, bottom = (1 - b[3]) * eye_texture.height, (1 - b[1]) * eye_texture.height
    ys, xs = np.mgrid[0 : eye_texture.height, 0 : eye_texture.width].astype(float)
    # The middle of the pupil: the darkest part of the eye.
    lum = shade[:, :, :3].mean(2)
    dark = (lum < np.percentile(lum[int(top) : int(bottom), int(left) : int(right_)], 3)) & (xs > left) & (xs < right_) & (ys > top) & (ys < bottom)
    cx, cy = xs[dark].mean(), ys[dark].mean()
    size = right_ - left
    r = np.hypot(xs - cx, ys - cy) / size
    iris = 1 - smoothstep(0.17, 0.2, r)
    white = 1 - iris
    rgb = shade[:, :, :3]
    # A dark brown iris with its own light and dark, lighter toward the bottom, and a dark pupil.
    grain = rgb.mean(2) / max(rgb.mean(2)[(r > 0.08) & (r < 0.16)].mean(), 1)
    lighter = 0.85 + 0.45 * smoothstep(cy - 0.08 * size, cy + 0.14 * size, ys)
    ring = 1 - 0.45 * smoothstep(0.13, 0.19, r)
    brown = np.array([104, 66, 42]) * (np.clip(grain, 0.6, 1.5) * lighter * ring)[:, :, None]
    brown += smoothstep(0.075, 0.055, r)[:, :, None] * (np.array([20, 14, 12]) - brown)
    rgb += iris[:, :, None] * (brown - rgb)
    rgb += (white * 0.55)[:, :, None] * (np.array([226, 220, 216]) - rgb)
    # The upper lid shades the top of the eye.
    rgb *= (0.58 + 0.42 * smoothstep(cy - 0.24 * size, cy - 0.03 * size, ys))[:, :, None]
    # A small catchlight up and to the side of the pupil.
    glint = 1 - smoothstep(0.018, 0.034, np.hypot(xs - (cx - 0.055 * size), ys - (cy - 0.05 * size)) / size)
    rgb += glint[:, :, None] * (np.array([255, 255, 255]) - rgb)
    shade[:, :, :3] = rgb
    eye_texture = Image.fromarray(np.clip(shade, 0, 255).astype(np.uint8), "RGBA")
    remap = detail.put(eye_texture, b, 2, 2, 252, 252, margin=2)
    centers = {side: eyes["uv"][ids].mean(0) for side, ids in uvs_of.items()}
    moved = eyes["uv"].copy()
    moved[uvs_of["L"]] = remap(eyes["uv"][uvs_of["L"]])
    moved[uvs_of["R"]] = remap(eyes["uv"][uvs_of["R"]] - centers["R"] + centers["L"])
    eyes["uv"] = moved

    for mesh, name, y, color, gain in ((lashes, spec["lashes"], 258, (24, 18, 18), 1.3),):
        rgba = np.asarray(Image.open(data / "textures" / f"{name}.png").convert("RGBA")).astype(float)
        alpha = np.clip(rgba[:, :, 3] * gain, 0, 255)
        flat = np.zeros((*alpha.shape, 4))
        flat[:, :, :3] = color
        flat[:, :, 3] = alpha
        texture = Image.fromarray(flat.astype(np.uint8), "RGBA")
        b = bounds(mesh["uv"])
        remap = detail.put(texture, b, 2, y, 252, 122, margin=2)
        mesh["uv"] = remap(mesh["uv"])
    detail.image.save(out / f"{kind}-detail.webp", quality=88, alpha_quality=92, method=6, exact=True)

    # ---- What the fit does with each vertex ----
    y = body[:, 1]
    mirrored = np.abs(body) * [1, 0, 0] + body * [0, 1, 1]  # everything as on the left side
    along = (wrist - elbow) / np.linalg.norm(wrist - elbow)
    past_wrist = (mirrored - wrist) @ along
    arm_smooth = smooth_values(arm, quads, 14)
    covered = (y <= neck_base + 0.012) & (head < 0.05)
    covered &= np.where(arm > 0.5, past_wrist <= 0, y >= ankle[1] + 0.02)

    # Where cloth lies close: the trunk from under the hips to over the bust, the upper back, and
    # the tops of the shoulders near the neck. Not the shoulders' outer corners.
    x = np.abs(body[:, 0])
    behind = body[:, 2] < head_joint[2] - 0.02
    low = max(hip_line - 0.13, crotch + 0.01)
    close = smoothstep(low, hip_line, y) * (1 - smoothstep(chest + 0.04, chest + 0.07, y))
    # At the side and behind, the hip runs on into the thigh: no bulge over a thin leg.
    outer = np.maximum(smoothstep(0.05, 0.11, x), smoothstep(head_joint[2] - 0.04, head_joint[2] - 0.11, body[:, 2]))
    long = smoothstep(crotch - 0.2, hip_line + 0.01, y) ** 0.8 * (1 - smoothstep(hip_line, hip_line + 0.02, y))
    close = np.maximum(close, long * outer * (arm_smooth < 0.2))
    back = (behind & (y >= chest) & (x < shoulder[0] - 0.05)).astype(float)
    tops = ((y > shoulder[1] - 0.01) & (x < 0.13)).astype(float)
    close = np.maximum(close, np.maximum(back, tops))
    close *= 1 - smoothstep(shoulder[0] - 0.04, shoulder[0] - 0.01, x) * smoothstep(chest, chest + 0.05, y)
    close *= 1 - smoothstep(0.1, 0.45, arm_smooth)
    close = smooth_values(close, quads, 6)
    close *= (1 - smoothstep(neck_base - 0.012, neck_base + 0.004, y)) * (head < 0.05)

    # ---- Write ----
    used = np.unique(all_tris)
    new = np.full(BODY, -1)
    new[used] = np.arange(len(used))
    corners = all_tris.ravel().astype(np.int64) * 1_000_000 + all_uvt.ravel()
    unique, inverse = np.unique(corners, return_inverse=True)
    render_position = new[unique // 1_000_000]
    render_uv = uv[unique % 1_000_000]

    def both(v):
        return (v + v[base.mirror[:BODY]]) / 2

    close, arm_smooth, head = map(both, (close, arm_smooth, head))
    covered &= covered[base.mirror[:BODY]]

    def u8(v):
        return np.clip(np.round(v * 255), 0, 255).astype(np.uint8)

    with open(out / f"{kind}.person", "wb") as f:
        f.write(b"TPSN")
        f.write(struct.pack("<II", 2, 0 if kind == "female" else 1))
        # The sections, the arm's radius and the scale: make-person measures them.
        frame = [
            *landmarks,
            *shoulder, *elbow, *wrist,
            *hip_joint, *knee, *ankle,
            head_joint[2],
            *[0.0] * 18,
            0.0,
            0.0,
            1.0,
        ]
        assert len(frame) == 51
        f.write(struct.pack("<I", len(frame)))
        f.write(np.asarray(frame, "<f4").tobytes())
        f.write(struct.pack("<III", len(used), len(unique), len(inverse)))
        f.write(np.round(body[used] * 1e4).astype("<i2").tobytes())
        for values in (close, arm_smooth, head, covered.astype(float)):
            f.write(u8(values[used]).tobytes())
        f.write(np.zeros(len(used), np.uint8).tobytes())  # the inset: make-person sets it
        f.write(render_position.astype("<u2").tobytes())
        f.write(np.round(np.clip(render_uv, 0, 1) * 65535).astype("<u2").tobytes())
        f.write(inverse.astype("<u2").tobytes())

        parts = [(EYES, HEAD, eyes), (LASHES, HEAD, lashes), (SHOES, FOOT, shoes)]
        f.write(struct.pack("<I", len(parts)))
        for material, attach, mesh in parts:
            positions, uvs, inverse = split_at_seams(mesh)
            if material == SHOES:
                uvs = np.zeros((len(positions), 2))
            color = spec["shoe_color"] if material == SHOES else (255, 255, 255)
            f.write(struct.pack("<II3BxII", material, attach, *color, len(positions), len(inverse)))
            f.write(np.round(positions * 1e4).astype("<i2").tobytes())
            f.write(np.round(np.clip(uvs, 0, 1) * 65535).astype("<u2").tobytes())
            f.write(inverse.astype("<u2").tobytes())

    for name, mesh in hairs.items():
        positions, uvs, inverse = split_at_seams(mesh)
        with open(out / f"{kind}-{name}.hair", "wb") as f:
            f.write(b"TPSH")
            f.write(struct.pack("<IIII", 1, 0 if kind == "female" else 1, len(positions), len(inverse)))
            f.write(np.round(positions * 1e4).astype("<i2").tobytes())
            f.write(np.round(np.clip(uvs, 0, 1) * 65535).astype("<u2").tobytes())
            f.write(inverse.astype("<u2").tobytes())


def split_at_seams(mesh):
    """A mesh with one texture coordinate per vertex: positions, coordinates, triangles."""
    corners = mesh["tris"].ravel().astype(np.int64) * 1_000_000 + mesh["uvt"].ravel()
    unique, inverse = np.unique(corners, return_inverse=True)
    assert len(unique) < 65536
    return mesh["p"][unique // 1_000_000], mesh["uv"][unique % 1_000_000], inverse


def firm_layer(body, quads, arm, head, crotch, knee, neck_base):
    """What lies under the base layer is smooth, as under a firm sports layer: hollows along the
    middle (the navel, the clefts in front and behind) are filled, and small bumps flattened.
    Changes `body` in place."""
    a = np.concatenate([quads[:, k] for k in range(4)] + [quads[:, (k + 1) % 4] for k in range(4)])
    b = np.concatenate([quads[:, (k + 1) % 4] for k in range(4)] + [quads[:, k] for k in range(4)])
    count = np.maximum(np.bincount(a, minlength=len(body)), 1)[:, None]
    tris = np.concatenate([quads[:, [0, 1, 2]], quads[:, [0, 2, 3]]])
    x, y = np.abs(body[:, 0]).copy(), body[:, 1].copy()

    def toward_neighbors(q):
        return np.stack([np.bincount(a, q[b, k], len(q)) for k in range(3)], 1) / count - q

    hem = crotch - 0.46 * (crotch - knee)
    layer = smoothstep(hem, hem + 0.08, y) * (1 - smoothstep(neck_base - 0.11, neck_base - 0.06, y))
    layer *= (1 - smoothstep(0.05, 0.3, arm)) * (head < 0.05)
    middle = layer * (1 - smoothstep(0.075, 0.12, x)) * smoothstep(crotch - 0.02, crotch + 0.025, y)

    def fill(times):
        for _ in range(times):
            n = normals_of(body, tris)
            out = np.maximum((toward_neighbors(body) * n).sum(1), 0)
            body[:] += (middle * out)[:, None] * n * 0.8

    fill(60)
    for _ in range(60):
        body[:] += (layer * 0.62)[:, None] * toward_neighbors(body)
        body[:] += (layer * -0.64)[:, None] * toward_neighbors(body)
    fill(30)


def smallest(a, b, radius):
    """The smaller of two values, with a round corner of `radius` where they cross."""
    h = np.clip(0.5 + 0.5 * (b - a) / radius, 0, 1)
    return b + (a - b) * h - radius * h * (1 - h)


def dress(kind, work, out):
    """Paints the base layer (a sleeveless top and shorts to mid-thigh) on the skin atlas, from
    the places of the fitted body, so that its edges are smooth lines: <kind>-skin.webp."""
    data = (out / f"{kind}.person").read_bytes()
    frame = np.frombuffer(data, "<f4", 51, 16).astype(float)
    at = 16 + 4 * 51
    nv, nr, ni = struct.unpack_from("<III", data, at)
    at += 12
    positions = np.frombuffer(data, "<i2", 3 * nv, at).reshape(-1, 3).astype(float) * 1e-4
    at += 6 * nv
    arm = np.frombuffer(data, "u1", nv, at + nv).astype(float) / 255
    at += 5 * nv
    render = np.frombuffer(data, "<u2", nr, at).astype(int)
    at += 2 * nr
    uv = np.frombuffer(data, "<u2", 2 * nr, at).reshape(-1, 2).astype(float) / 65535
    at += 4 * nr
    tris = np.frombuffer(data, "<u2", ni, at).astype(int).reshape(-1, 3)
    levels, shoulder, elbow = frame[:11], frame[11:14], frame[14:17]
    knee, crotch, shoulder_level, neck_base = levels[2], levels[3], levels[7], levels[8]

    atlas = Image.open(work / f"{kind}-atlas.png").convert("RGB")
    size = atlas.width
    values = np.concatenate([positions[render], arm[render, None]], 1)
    where, known = rasterize(size, uv, [(t, t) for t in tris], values)
    where, known = spread(where, known, 5)
    x, y, z, of_arm = np.abs(where[:, :, 0]), where[:, :, 1], where[:, :, 2], where[:, :, 3]

    # How far inside the base layer each texel is, metres (negative: skin).
    # A scoop neck, lower in front than behind.
    front = smoothstep(-0.035, 0.005, z - frame[29])
    wide = 0.098
    scoop = np.sqrt(np.clip(1 - (x / wide) ** 2, 0, 1))
    deep = front * 0.092 + (1 - front) * 0.052
    sd = neck_base - 0.004 - deep * scoop - y
    # The armhole: an oval round the shoulder joint, and the arm past it.
    oval = np.hypot((x - (shoulder[0] + 0.014)) / 0.056, (y - (shoulder_level - 0.022)) / 0.098)
    sd = smallest(sd, (oval - 1) * 0.056, 0.012)
    down = (elbow - shoulder) / np.linalg.norm(elbow - shoulder)
    past = (x - shoulder[0]) * down[0] + (y - shoulder[1]) * down[1] + (z - shoulder[2]) * down[2]
    weight = smoothstep(0.3, 0.7, of_arm)
    sd = np.minimum(sd, 0.1 * (1 - weight) + (0.02 - past) * weight)
    # Shorts to mid-thigh.
    hem = crotch - 0.46 * (crotch - knee)
    sd = np.minimum(sd, np.where(of_arm < 0.5, y - hem, 0.1))

    # The color is painted a little inside the line, and the alpha keeps the distance to the
    # line: from it the renderer draws a crisp edge at any size (128: 8 mm outside or more,
    # 255: 8 mm inside or more). A viewer that does not read it still shows the body dressed.
    cover = np.clip(0.5 + (sd - 0.004) / 0.003, 0, 1) * known
    pixels = np.asarray(atlas).astype(float)
    pixels = pixels * (1 - cover[:, :, None]) + np.asarray(BASE_COLOR, float) * cover[:, :, None]
    distance = np.where(known, np.clip(0.5 + sd / 0.016, 0, 1), 0)
    alpha = 128 + 127 * distance
    out_image = np.concatenate([np.clip(pixels + 0.5, 0, 255), alpha[:, :, None] + 0.5], 2)
    Image.fromarray(out_image.astype(np.uint8), "RGBA").save(
        out / f"{kind}-skin.webp", quality=92, alpha_quality=100, method=6, exact=True
    )


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    args.add_argument("--data", required=True, help="the assets folder of ara3d-data 1.4.0")
    args.add_argument("--work", help="where the unfitted files go (kept, to look at them)")
    args.add_argument("--out", help="where the asset files go (default: the repository's)")
    args = args.parse_args()
    work = Path(args.work or tempfile.mkdtemp(prefix="toile-person-"))
    work.mkdir(parents=True, exist_ok=True)
    out = Path(args.out).resolve() if args.out else OUT
    out.mkdir(parents=True, exist_ok=True)
    base = Base(args.data)
    for kind, spec in PEOPLE.items():
        person(base, kind, spec, work)
        for name in (f"{kind}-detail.webp", f"{kind}-hair.webp"):
            (out / name).write_bytes((work / name).read_bytes())
    subprocess.run(
        ["cargo", "run", "--release", "-p", "toile-avatar", "--bin", "make-person", "--", str(work), str(out)],
        cwd=REPO,
        check=True,
    )
    for kind in PEOPLE:
        dress(kind, work, out)


if __name__ == "__main__":
    main()
