#!/usr/bin/env python3
"""Makes the person's asset files (v2 ticket 22) from MakeHuman's CC0 data.

    python3 -I scripts/make-person.py --data <ara3d-data>/assets [--work <dir>]

The data is the folder `assets` of the npm package `ara3d-data` 1.4.0 (CC0-1.0: MakeHuman's base
mesh, targets, rig, skins, eyes, brows, lashes, hair and shoes). The script needs numpy and
Pillow on the machine that makes the files; the app needs neither.

Steps: shape the base mesh with the targets, make it symmetric, pose it (arms 35 degrees from the
body, legs as the mannequin's, the hands at rest), warp the face (`face_warp`, `eye_grow`,
`jaw_warp`, `nose_warp`), fit the hair, eyes and shoes to it, pack the textures into two
atlases, and mark for each vertex what the run-time fit does with it. Then the Rust binary
`make-person` lays the body on the default mannequin and writes `<kind>.person` and the hair.

Written to crates/avatar/assets/person/: <kind>.person, <kind>-<style>.hair, <kind>-skin.webp,
<kind>-detail.webp and hair.webp (the strands, one for all).
"""

import argparse
import gzip
import importlib.util
import json
import struct
import subprocess
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

REPO = Path(__file__).resolve().parent.parent
OUT = REPO / "crates" / "avatar" / "assets" / "person"

# The vertices of MakeHuman's base mesh that are the body (the rest are helpers for clothes and
# joints).
BODY = 13380

# The passes of smoothing at the top of the shin (`fair`).
SHIN_SMOOTHING = 12

# ---- The two people --------------------------------------------------------------------------

def both_sides(name, value):
    """A target of one side of the face, on both."""
    return {name.replace("*", "l"): value, name.replace("*", "r"): value}


# A soft face: a round jaw and a short round chin, larger eyes, a small nose, lips that rest
# closed with the corners a little up.
FACE_FEMALE = {
    "expression/units/asian/mouth-open": -0.12,
    "expression/units/asian/mouth-corner-puller": 0.1,
    "mouth/mouth-upperlip-volume-decr": 0.1,
    "mouth/mouth-lowerlip-volume-incr": 0.3,
    "mouth/mouth-scale-horiz-decr": 0.25,
    "mouth/mouth-angles-up": 0.7,
    "expression/units/asian/eye-left-opened-up": -0.6,
    "expression/units/asian/eye-right-opened-up": -0.6,
    **both_sides("ears/*-ear-wing-decr", 0.65),
    **both_sides("ears/*-ear-scale-decr", 0.3),
    **both_sides("eyes/*-eye-scale-incr", 0.55),
    **both_sides("eyes/*-eye-height2-incr", 0.3),
    **both_sides("cheek/*-cheek-bones-incr", 0.15),
    "nose/nose-scale-horiz-decr": 0.35,
    "nose/nose-scale-vert-decr": 0.25,
    "chin/chin-height-decr": 0.15,
    "chin/chin-width-incr": 0.1,
    "head/head-oval": 0.2,
    "head/head-round": 0.5,
    "head/head-age-decr": 0.4,
    "neck/neck-scale-horiz-incr": 0.2,
}

# A calm face with a defined jaw and chin.
FACE_MALE = {
    "head/head-oval": 0.2,
    "head/head-square": 0.45,
    "head/head-fat-decr": 0.45,
    "chin/chin-prominent-incr": 0.3,
    "chin/chin-height-decr": 0.3,
    "chin/chin-width-incr": 0.35,
    "chin/chin-bones-incr": 0.2,
    **both_sides("cheek/*-cheek-volume-decr", 0.55),
    **both_sides("cheek/*-cheek-bones-incr", 0.45),
    **both_sides("eyes/*-eye-scale-incr", 0.3),
    **both_sides("eyes/*-eye-height2-incr", 0.1),
    "nose/nose-scale-horiz-decr": 0.15,
    "nose/nose-volume-decr": 0.1,
    "nose/nose-scale-depth-incr": 0.4,
    "nose/nose-width2-decr": 0.2,
    "mouth/mouth-angles-up": 0.4,
    "expression/units/asian/mouth-open": -0.16,
    "expression/units/asian/mouth-compression": 0.08,
    "mouth/mouth-lowerlip-volume-decr": 0.2,
    "mouth/mouth-upperlip-volume-decr": 0.15,
    "expression/units/asian/eye-left-opened-up": -0.14,
    "expression/units/asian/eye-right-opened-up": -0.14,
    "neck/neck-scale-horiz-incr": 0.45,
    "neck/neck-scale-depth-incr": 0.2,
    **both_sides("ears/*-ear-wing-decr", 0.7),
    **both_sides("ears/*-ear-scale-decr", 0.3),
}

PEOPLE = {
    "female": {
        "targets": {
            "macrodetails/asian-female-young": 0.8,
            "macrodetails/caucasian-female-young": 0.2,
            "macrodetails/universal-female-young-averagemuscle-averageweight": 0.65,
            "macrodetails/universal-female-young-averagemuscle-minweight": 0.35,
            "macrodetails/proportions/female-young-averagemuscle-averageweight-idealproportions": 0.65,
            "macrodetails/proportions/female-young-averagemuscle-minweight-idealproportions": 0.35,
            "macrodetails/height/female-young-averagemuscle-averageweight-maxheight": 0.35,
            **FACE_FEMALE,
            # A little fuller arms: the data's read as sticks beside the dress.
            **both_sides("armslegs/*-upperarm-fat-incr", 0.7),
            **both_sides("armslegs/*-upperarm-muscle-incr", 0.7),
            **both_sides("armslegs/*-lowerarm-fat-incr", 0.6),
            **both_sides("armslegs/*-lowerarm-muscle-incr", 0.7),
        },
        "skin": "skin_young_asian_female_bare.jpg",
        "eyes": "eyes_darkbrown.png",
        "brows": ("eyebrows_eyebrow004", (44, 31, 24), 2.0),
        # Long, nearly straight and soft, the inner ends low: a calm look.
        "brow_line": ((0.0145, 0.0199, 0.55), (0.023, 0.0201, 1.3), (0.035, 0.0205, 1.55), (0.048, 0.0204, 1.4), (0.062, 0.0188, 0.9)),
        "brow_shade": 1.25,
        "lashes": ("eyelashes_eyelashes03", 1.1),
        # The first one is the default. They share one texture.
        "hair": ["bun", "ponytail"],
        # Ballet flats, made from the foot.
        "shoes": None,
        "shoe_color": (32, 28, 30),
        "make_up": True,
        # The jaw's outline, one round line from the ear to the chin: how far under the eyes the
        # ear lobes end (m), the two powers of the curve, its half width there as a share of what
        # the data gives, and how far the under-chin rises toward the back (`rise`, m).
        "jaw": (0.048, 2.15, 1.8, 0.99, 0.003),
        # The nose's tip: how far back, how far up (m), and how much narrower.
        "nose": (0.0, 0.0, 0.0),
        # How much narrower each side of the face is (m), at heights under the eyes (m): most
        # at the cheekbones and the jaw, nothing where a hat sits.
        "taper": ((-0.025, 0.0, 0.02, 0.04, 0.055, 0.07, 0.09, 0.11), (0.0, 0.003, 0.0065, 0.005, 0.0055, 0.0045, 0.002, 0.0)),
        # The eyes and the lids round them, larger.
        "eye_grow": 1.05,
        # The face outside the eyes narrower (`face_warp`): by height about the eyes (m), a factor.
        "narrow": ((-0.14, -0.11, -0.092, -0.075, -0.055, -0.035, 0.0, 0.12), (1.0, 1.0, 1.03, 0.99, 0.93, 0.95, 0.99, 1.0)),
        "longer": 0.0,
        "slim": 1.0,
        # The whole head, about the top of the head: an eighth and a half of the height.
        "head": 0.985,
        "pivot": 0.115,
    },
    "male": {
        "targets": {
            "macrodetails/asian-male-young": 0.65,
            "macrodetails/caucasian-male-young": 0.35,
            "macrodetails/universal-male-young-averagemuscle-averageweight": 1.0,
            "macrodetails/proportions/male-young-averagemuscle-averageweight-idealproportions": 0.8,
            "macrodetails/height/male-young-averagemuscle-averageweight-maxheight": 0.25,
            **FACE_MALE,
            **both_sides("armslegs/*-upperarm-muscle-incr", 0.8),
            **both_sides("armslegs/*-lowerarm-muscle-incr", 0.9),
            # Calves and thighs with some form under a hem.
            **both_sides("armslegs/*-upperleg-muscle-incr", 0.8),
            **both_sides("armslegs/*-lowerleg-muscle-incr", 0.9),
        },
        "skin": "skin_young_asian_male_bare.jpg",
        "eyes": "eyes_darkbrown.png",
        "brows": ("eyebrows_eyebrow012", (44, 32, 26), 1.1),
        # A slight arch: relaxed, not drawn down to the nose.
        "brow_line": ((0.0135, 0.0174, 0.65), (0.025, 0.0183, 1.05), (0.038, 0.0201, 1.15), (0.049, 0.0203, 1.0), (0.062, 0.0182, 0.65)),
        # How strong the shade under the brows' hairs is.
        "brow_shade": 0.65,
        "lashes": ("eyelashes_eyelashes01", 1.1),
        "hair": ["short"],
        "shoes": "shoes_shoes04",
        "shoe_color": (38, 30, 27),
        "make_up": False,
        "jaw": (0.048, 2.0, 1.7, 0.98, 0.006),
        "nose": (0.0035, 0.002, 0.13),
        "narrow": ((-0.14, -0.105, -0.07, -0.03, 0.0, 0.06, 0.12), (0.96, 0.95, 0.955, 0.945, 0.945, 0.96, 0.975)),
        "longer": -0.015,
        "slim": 0.98,
        "head": 0.975,
        "pivot": 0.115,
    },
}

# The base layer: a soft warm light gray.
BASE_COLOR = (193, 186, 179)

# The mannequin's joints (crates/avatar/src/mannequin.rs), left side: the pose's directions.
ARM_ANGLE = 35.0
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

# The hand at rest: how far the wrist lets it hang from the line of the forearm toward straight
# down (0 to 1), how much of the spread of the fingers is closed (0 to 1), and the bend of each
# finger's three joints, degrees, from the index to the little finger.
HAND_HANG = 0.35
FINGERS_TOGETHER = 0.8
FINGER_CURL = ((8, 14, 8), (11, 17, 10), (13, 20, 11), (16, 22, 12))
# The thumb: how far it comes to the index finger, and the bend of its two outer joints.
THUMB_IN = 0.35
THUMB_CURL = (8, 12)


def about(axis, degrees):
    """The rotation by `degrees` about `axis`."""
    x, y, z = axis / np.linalg.norm(axis)
    k = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]])
    a = np.radians(degrees)
    return np.eye(3) + np.sin(a) * k + (1 - np.cos(a)) * (k @ k)


def unit(v):
    return v / np.linalg.norm(v)


def relax_hand(base, p, side, local):
    """Adds to `local` the turns of the wrist and the fingers of one hand: it hangs, the fingers
    lie together and are a little curled, the thumb is near the index finger."""
    at = lambda bone, end="head": base.joint(p, base.bones[f"{bone}.{side}"][end])
    wrist = at("wrist")
    way = {k: unit(at(f"finger{k}-3", "tail") - at(f"finger{k}-1")) for k in range(1, 6)}
    # Out of the palm: the side of the hand that the thumb's tip is on.
    palm = unit(np.cross(at("finger2-1") - wrist, at("finger5-1") - wrist))
    if palm @ (at("finger1-3", "tail") - wrist) < 0:
        palm = -palm
    hand = unit(at("finger3-1") - wrist)
    down = unit(np.array([0.12 if side == "L" else -0.12, -1.0, 0.12]))
    local[f"wrist.{side}"] = lambda r: rotation(r @ hand, unit((1 - HAND_HANG) * (r @ hand) + HAND_HANG * down))

    def first(k, toward, share, bend):
        d = way[k]
        closed = unit((1 - share) * d + share * way[toward])
        axis = np.cross(d, palm)
        def turn(r):
            close = rotation(r @ d, r @ closed)
            return about(close @ r @ axis, bend) @ close
        return turn

    for k, curl in zip((2, 3, 4, 5), FINGER_CURL):
        local[f"finger{k}-1.{side}"] = first(k, 3, FINGERS_TOGETHER, curl[0])
        for joint, bend in ((2, curl[1]), (3, curl[2])):
            axis = np.cross(way[k], palm)
            local[f"finger{k}-{joint}.{side}"] = lambda r, axis=axis, bend=bend: about(r @ axis, bend)
    local[f"finger1-1.{side}"] = first(1, 2, THUMB_IN, 0)
    for joint, bend in zip((2, 3), THUMB_CURL):
        axis = np.cross(way[1], palm)
        local[f"finger1-{joint}.{side}"] = lambda r, axis=axis, bend=bend: about(r @ axis, bend)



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
        relax_hand(base, p, side, local)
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
    slices, around = 44, 65
    room = 0.006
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
    rings = list(points)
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
        oval = smallest(1 - np.hypot(across, along), (q[1] - low) / 0.02, 0.35)
        # And a level edge round the heel and the sides: nothing of the shoe stands over it.
        top = np.interp(t, [0.0, 0.2, 0.4, 1.0], [0.056, 0.052, 0.068, 0.068])
        return -smallest(-oval, (top - q[1]) / 0.02, 0.1)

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


def smooth_values(values, faces, times):
    a = np.concatenate([faces[:, k] for k in range(4)] + [faces[:, (k + 1) % 4] for k in range(4)])
    b = np.concatenate([faces[:, (k + 1) % 4] for k in range(4)] + [faces[:, k] for k in range(4)])
    for _ in range(times):
        total = np.bincount(a, values[b], len(values))
        count = np.bincount(a, minlength=len(values))
        values = np.where(count > 0, 0.5 * values + 0.5 * total / np.maximum(count, 1), values)
    return values


def fair(points, faces, weight, times):
    """Smooths the places with `weight` above 0 without shrinking them (Taubin: a step toward the
    neighbours' middle, then a slightly longer step back)."""
    a = np.concatenate([faces[:, k] for k in range(4)] + [faces[:, (k + 1) % 4] for k in range(4)])
    b = np.concatenate([faces[:, (k + 1) % 4] for k in range(4)] + [faces[:, k] for k in range(4)])
    count = np.bincount(a, minlength=len(points))
    for _ in range(times):
        for step in (0.6, -0.62):
            total = np.stack([np.bincount(a, points[b, k], len(points)) for k in range(3)], 1)
            to = np.where(count[:, None] > 0, total / np.maximum(count, 1)[:, None], points)
            points = points + (step * weight)[:, None] * (to - points)
    return points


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
    gain = face / np.maximum(slow, 1)
    out = pixels.copy()
    # The legs' hairs and blotches are softened: seen whole, they read as a mottled stocking.
    soft = np.asarray(source.filter(ImageFilter.GaussianBlur(6))).astype(float)
    for name, k in islands.items():
        if name.startswith(("body", "hand", "foot")):
            q = uvs[uvt[island_of_tri == k].ravel()]
            x0, x1 = int(q[:, 0].min() * size), int(np.ceil(q[:, 0].max() * size))
            y0, y1 = int((1 - q[:, 1].max()) * size), int(np.ceil((1 - q[:, 1].min()) * size))
            x0, y0, x1, y1 = max(x0 - 12, 0), max(y0 - 12, 0), min(x1 + 12, size), min(y1 + 12, size)
            own = pixels[y0:y1, x0:x1] * 0.25 + soft[y0:y1, x0:x1] * 0.75
            out[y0:y1, x0:x1] = np.clip(own * gain[y0:y1, x0:x1], 0, 255)
    # The data's skin is more orange than a studio photograph's.
    grey = out @ [0.3, 0.55, 0.15]
    out = grey[:, :, None] + (out - grey[:, :, None]) * 0.87
    return Image.fromarray((np.clip(out, 0, 255) + 0.5).astype(np.uint8), "RGB")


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


def one_color(source, uvs, quads, uvt, island_of_tri, islands, body, eye):
    """The face, the neck and the body in one color: the slow change of color over the body
    (measured in space, not in the texture, so it crosses the seams) is taken out, toward the
    color of the cheeks and the jaw. Pores, lips and nostrils stay: only the color's slow
    part is changed."""
    size = source.width
    skin_islands = [k for name, k in islands.items() if name.startswith(("head", "body", "hand", "foot"))]
    faces = np.flatnonzero(np.isin(island_of_tri, skin_islands))
    triangles = [(uvt[f][t], quads[f][t]) for f in faces for t in ([0, 1, 2], [0, 2, 3])]
    where, known = rasterize(size, uvs, triangles, body)
    pixels = np.asarray(source).astype(float)
    at, color = where[known], pixels[known]
    # Not the lips, the nostrils and the lids: their red and dark are not the skin's color.
    plain = (color[:, 0] < color[:, 1] * 1.45) & (color.mean(1) > 110)
    cell = 0.012
    low = at.min(0) - 3 * cell
    index = ((at - low) / cell).astype(int)
    shape = tuple(index.max(0) + 4)
    total, count = np.zeros((*shape, 3)), np.zeros(shape)
    np.add.at(total, tuple(index[plain].T), color[plain])
    np.add.at(count, tuple(index[plain].T), 1)
    for _ in range(5):
        for axis in range(3):
            total = 0.5 * total + 0.25 * (np.roll(total, 1, axis) + np.roll(total, -1, axis))
            count = 0.5 * count + 0.25 * (np.roll(count, 1, axis) + np.roll(count, -1, axis))
    spot = (at - low) / cell - 0.5
    base = np.floor(spot).astype(int)
    part = spot - base
    near, weight = np.zeros((len(at), 3)), np.zeros(len(at))
    for corner in np.ndindex(2, 2, 2):
        w = np.prod(np.where(corner, part, 1 - part), 1)
        i = tuple((base + corner).T)
        near += w[:, None] * total[i]
        weight += w * count[i]
    near /= np.maximum(weight, 1e-9)[:, None]
    ax = np.abs(at[:, 0])
    face = plain & (at[:, 2] > eye[2] - 0.045) & (ax > 0.025) & (ax < 0.055)
    face &= (at[:, 1] < eye[1] - 0.025) & (at[:, 1] > eye[1] - 0.085)
    want = np.median(color[face], 0)
    gain = np.where(weight[:, None] > 1e-6, want / np.maximum(near, 1), 1.0)
    out = pixels.copy()
    out[known] = np.clip(color * np.clip(gain, 0.8, 1.25) ** 0.9, 0, 255)
    filled, painted = spread(out - pixels, known, 12)
    out = pixels + filled * painted[:, :, None]
    return Image.fromarray(np.clip(out + 0.5, 0, 255).astype(np.uint8), "RGB")


def noise(at, cell, seed):
    """Smooth noise in -1..1 at the places `at` (m), with features of about `cell`."""
    values = np.random.default_rng(seed).uniform(-1, 1, (64, 64, 64))
    spot = at / cell
    base = np.floor(spot).astype(int)
    part = spot - base
    part = part * part * (3 - 2 * part)
    out = np.zeros(len(at))
    for corner in np.ndindex(2, 2, 2):
        weight = np.prod(np.where(corner, part, 1 - part), 1)
        out += weight * values[tuple((base + corner).T % 64)]
    return out


def skin_color(source, uvs, quads, uvt, island_of_tri, islands, body, normals, marks):
    """The skin's own uneven color, which `even_tone` and `one_color` take out: warmer and a
    little darker at the knees, the elbows, the knuckles, the finger tips and the ankles, and a
    faint mottle, so that an arm or a leg is not one flat tone. `marks`: places on the left side
    (the body is symmetric)."""
    size = source.width
    skin_islands = [k for name, k in islands.items() if name.startswith(("body", "hand", "foot"))]
    faces = np.flatnonzero(np.isin(island_of_tri, skin_islands))
    triangles = [(uvt[f][t], quads[f][t]) for f in faces for t in ([0, 1, 2], [0, 2, 3])]
    values = np.concatenate([body, normals], 1)
    where, known = rasterize(size, uvs, triangles, values)
    where, known = spread(where, known, 8)
    at, normal = where[known][:, :3].copy(), where[known][:, 3:]
    facing = normal * np.where(at[:, :1] < 0, [-1, 1, 1], [1, 1, 1])
    at[:, 0] = np.abs(at[:, 0])
    color = np.asarray(source).astype(float)[known]

    def spot(places, radius, side=None):
        """How much of a warm spot of `radius` round the nearest of `places` each texel takes,
        only where the skin faces `side`."""
        near = np.min([np.linalg.norm(at - q, axis=1) for q in places], axis=0)
        weight = np.exp(-((near / radius) ** 2))
        if side is not None:
            weight *= smoothstep(-0.25, 0.6, facing @ unit(side))
        return weight

    def toward(rgb, amount):
        nonlocal color
        color = color + (np.asarray(rgb, float) - color) * np.clip(amount, 0, 1)[:, None]

    # Warm and ruddy where the skin is thin over a joint.
    warm = color * [1.0, 0.86, 0.84]
    for places, radius, side, amount in (
        ([marks["knee"] + [0, 0.012, 0.04]], 0.034, (0, 0, 1), 0.27),
        ([marks["knee"] + [-0.012, -0.045, 0.035]], 0.024, (0, 0, 1), 0.14),
        ([marks["elbow"] + [0, -0.008, -0.03]], 0.028, (0, 0, -1), 0.35),
        (marks["knuckles"], 0.0095, -marks["palm"], 0.42),
        (marks["middle joints"], 0.0075, -marks["palm"], 0.3),
        (marks["tips"], 0.012, None, 0.45),
        ([marks["ankle"] + [0.03, 0, 0], marks["ankle"] + [-0.03, 0.01, 0]], 0.018, None, 0.5),
    ):
        weight = spot(places, radius, side) * amount
        color += (warm - color) * weight[:, None]
    # The hollow of the knee and the crook of the arm a little in shade, the shin's ridge lit.
    toward((120, 82, 70), 0.14 * spot([marks["knee"] + [0, 0, -0.045]], 0.035, (0, 0, -1)))
    toward((120, 82, 70), 0.1 * spot([marks["elbow"] + [0, 0, 0.032]], 0.026, (0, 0, 1)))
    shin = [marks["knee"] + (marks["ankle"] - marks["knee"]) * t + [0, 0, 0.035] for t in np.linspace(0.3, 0.75, 9)]
    toward((240, 208, 188), 0.1 * spot(shin, 0.018, (0, 0, 1)))
    # A faint mottle: patches a little pinker, more yellow, lighter or darker.
    color *= 1 + 0.014 * noise(at, 0.018, 11)[:, None] + 0.01 * noise(at, 0.006, 12)[:, None]
    color *= 1 + np.outer(noise(at, 0.03, 13), [0.01, -0.006, -0.006])
    color *= 1 + 0.012 * noise(at, 0.0022, 14)[:, None]

    out = np.asarray(source).astype(float)
    out[known] = np.clip(color, 0, 255)
    return Image.fromarray((out + 0.5).astype(np.uint8), "RGB")


def skin_marks(joint):
    """The places of the left side where the skin's color changes (`skin_color`)."""
    wrist = joint("wrist.L")
    palm = unit(np.cross(joint("finger2-1.L") - wrist, joint("finger5-1.L") - wrist))
    if palm @ (joint("finger1-3.L", "tail") - wrist) < 0:
        palm = -palm
    return {
        "knee": joint("lowerleg01.L"),
        "ankle": joint("foot.L"),
        "elbow": joint("lowerarm01.L"),
        "knuckles": [joint(f"finger{k}-1.L") for k in range(2, 6)],
        "middle joints": [joint(f"finger{k}-2.L") for k in range(1, 6)],
        "tips": [joint(f"finger{k}-3.L", "tail") for k in range(1, 6)],
        "palm": palm,
    }


def segment_distance(points, line):
    """The distance from each point to the polyline `line`, and how far along it the nearest
    place is (0 to 1)."""
    a, b = line[:-1], line[1:]
    e = b - a
    length = np.linalg.norm(e, axis=1)
    before = np.concatenate([[0], np.cumsum(length)])
    best, along = np.full(len(points), np.inf), np.zeros(len(points))
    for k in range(len(a)):
        t = np.clip((points - a[k]) @ e[k] / max(length[k] ** 2, 1e-12), 0, 1)
        d = np.linalg.norm(points - a[k] - t[:, None] * e[k], axis=1)
        nearer = d < best
        best[nearer] = d[nearer]
        along[nearer] = (before[k] + t[nearer] * length[k]) / before[-1]
    return best, along


def face_paint(source, uvs, quads, uvt, head_faces, body, weights, eye, lids, head, spec):
    """Paints the face in the source texture: the lips, a soft blush and a lid line (make-up) or
    natural lips, and the scalp under the hair. Every texel knows its place on the head. `lids`:
    the upper and the lower lid's edge of the left eye, each from the inner corner out. Returns the texture and the
    shine of the lips."""
    size = source.width
    triangles = [(uvt[f][t], quads[f][t]) for f in head_faces for t in ([0, 1, 2], [0, 2, 3])]
    values = np.concatenate([body, weights[:, None]], 1)
    where, known = rasterize(size, uvs, triangles, values)
    where, known = spread(where, known, 6)
    pixels = np.asarray(source).astype(float)
    place = where[:, :, :3]
    x, y, z, lips = (where[:, :, k] for k in range(4))
    x = np.abs(x)
    red = np.clip((pixels[:, :, 0] / np.maximum(pixels[:, :, 1], 1) - 1.3) / 0.22, 0, 1)
    center = np.average(body[weights > 0.6], axis=0, weights=weights[weights > 0.6])
    # The lips: near the mouth and redder than the skin.
    lip = np.exp(-(((x / 0.026) ** 4) + (((y - center[1]) / 0.0115) ** 4))) * (z > center[2] - 0.022) * known
    lip *= smoothstep(0.1, 0.6, red) * 0.55 + 0.45 * (lips > 0.45)
    lip = blur(np.clip(lip, 0, 1), 2.5)

    def toward(color, amount):
        a = amount[:, :, None]
        return pixels * (1 - a) + np.asarray(color, float) * a

    def blob(cx, cy, rx, ry, front=0.035):
        front_of = smoothstep(eye[2] - front - 0.02, eye[2] - front + 0.015, z)
        return np.exp(-(((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2)) * front_of * known

    # Near the upper lid's edge: a fine dark line, a little past the outer corner.
    face = known & (np.abs(x - eye[0]) < 0.03) & (np.abs(y - eye[1]) < 0.022) & (z > eye[2] - 0.02)
    edge = np.stack([x[face], y[face], z[face]], 1)
    lid, under = lids
    below = segment_distance(edge, under)[0]
    margin = np.zeros(known.shape)
    margin[face] = 1 - smoothstep(0.0012, 0.0045, below)
    # The lower lid's own rim looks up into the light: darker, or it is a pale line.
    rim = np.zeros(known.shape)
    # And where the lids meet at the outer corner.
    corner = np.linalg.norm(edge - under[-1], axis=1)
    rim[face] = np.maximum(1 - smoothstep(0.0008, 0.0018, below), 1 - smoothstep(0.0012, 0.003, corner))
    flick = lid[-1] + [0.0032, 0.0016, -0.002]
    line = np.concatenate([lid, flick[None]])
    distance, along = segment_distance(edge, line)
    liner = np.zeros(known.shape)
    liner[face] = (1 - smoothstep(0.0005, 0.0019, distance - 0.0007 * along)) * (0.35 + 0.65 * smoothstep(0.1, 0.6, along))
    # And a soft shade above it, in the fold of the lid.
    shade = np.zeros(known.shape)
    above = segment_distance(edge, lid + [0.0006, 0.0042, 0.0012])[0]
    shade[face] = np.exp(-((above / 0.0042) ** 2))
    # A lid is a little darker and warmer than the cheek: left as light, the lashes cross a
    # white patch.
    over = np.zeros(known.shape)
    over[face] = np.exp(-((segment_distance(edge, lid + [0.0, 0.0022, 0.0006])[0] / 0.004) ** 2))
    pixels = pixels * (1 - (over * known)[:, :, None] * [0.09, 0.15, 0.16])

    grain = blur(np.random.default_rng(4).uniform(-1, 1, known.shape), 1.2) * 2.5
    # The skin of the cheeks: what the face's color is evened toward.
    cheek = known & (x > 0.028) & (x < 0.05) & (y < eye[1] - 0.025) & (y > eye[1] - 0.06) & (z > eye[2] - 0.045)
    even = np.median(pixels[cheek], axis=0)
    soft_of = lambda radius: np.asarray(source.filter(ImageFilter.GaussianBlur(radius)), float)
    # No dark ring round the eyes: it reads as a night without sleep.
    ring = np.exp(-((((x - eye[0]) / 0.027) ** 2 + ((y - eye[1] - 0.001) / 0.019) ** 2) ** 2))
    ring *= known * smoothstep(eye[2] - 0.035, eye[2] - 0.015, z) * (1 - 0.7 * over)
    pixels = pixels + np.clip(even - soft_of(9), 0, None) * ((0.8 if spec["make_up"] else 0.45) * ring)[:, :, None]
    if spec["make_up"]:
        # The freckles and blotches of the nose and the cheeks, softened; not the lips.
        soft = np.asarray(source.filter(ImageFilter.GaussianBlur(4))).astype(float)
        middle = blob(0.0, eye[1] - 0.025, 0.016, 0.022, 0.02) + blob(0.038, eye[1] - 0.03, 0.026, 0.02)
        smooth = (0.6 * np.clip(middle, 0, 1) * (1 - np.clip(2 * lip, 0, 1)))[:, :, None]
        pixels = pixels * (1 - smooth) + soft * smooth
        # A mole of the source under the ear: from a few steps it reads as a smudge on the jaw.
        spot = np.sqrt((x - 0.0634) ** 2 + (y - eye[1] + 0.046) ** 2 + (z - eye[2] + 0.046) ** 2)
        heal = (smoothstep(0.008, 0.005, spot) * known)[:, :, None]
        pixels = pixels * (1 - heal) + np.asarray(source.filter(ImageFilter.GaussianBlur(14))).astype(float) * heal
        tone = np.clip(pixels @ [0.3, 0.55, 0.15] / 165, 0.86, 1.14)[:, :, None]
        folds = np.zeros(known.shape)
        folds[known] = noise(place[known] * [1.0, 0.25, 0.25], 0.0011, 33) - 0.5
        upper = smoothstep(center[1] - 0.002, center[1] + 0.003, y)
        rose = np.array([172, 90, 88]) * tone * (1 - 0.13 * upper + 0.14 * folds)[:, :, None]
        # The lower lip a little lighter in its middle.
        rose = rose + (np.exp(-((x / 0.011) ** 2 + ((y - center[1] + 0.005) / 0.003) ** 2)) * 30)[:, :, None]
        pixels = pixels * (1 - 0.6 * lip[:, :, None]) + rose * (0.6 * lip[:, :, None])
        # A very faint blush, and light on the bone under the eyes.
        pixels = toward((214, 116, 108), 0.11 * blob(0.044, eye[1] - 0.032, 0.022, 0.016))
        pixels = toward((244, 206, 184), 0.1 * blob(0.046, eye[1] - 0.026, 0.017, 0.008))
        pixels = toward((244, 206, 184), 0.08 * blob(0.0, eye[1] - 0.012, 0.005, 0.024, 0.02))
        pixels = toward((150, 102, 88), 0.05 * shade)
        pixels = toward((58, 38, 32), 0.6 * liner)
        pixels = toward((132, 90, 80), 0.6 * margin)
        pixels = toward((96, 62, 56), 0.7 * rim)
    else:
        # Even skin: the red of the nose and the cheeks and the blotches are taken out, the
        # pores stay.
        whole = known & (z > eye[2] - 0.075) & (y > eye[1] - 0.13) & (y < eye[1] + 0.07)
        eyes = np.exp(-((((x - eye[0]) / 0.019) ** 2 + ((y - eye[1]) / 0.01) ** 2) ** 2))
        keep = whole * (1 - np.clip(2 * lip, 0, 1)) * (1 - eyes)
        # On the jaw, the chin and over the lip half of that stays: stubble.
        jaw = smoothstep(eye[1] - 0.038, eye[1] - 0.062, y) * smoothstep(center[2] - 0.085, center[2] - 0.05, z) * known
        pixels = pixels + (soft_of(6) - soft_of(1)) * (0.7 * keep * (1 - 0.2 * jaw))[:, :, None]
        excess = np.maximum(pixels[:, :, 0] - pixels[:, :, 1] * (even[0] / even[1]), 0)
        pixels[:, :, 0] -= excess * 0.85 * keep
        slow = soft_of(18) @ [0.3, 0.55, 0.15]
        pixels = pixels + (np.clip(even @ [0.3, 0.55, 0.15] - slow, -14, 14) * 0.6 * keep)[:, :, None]
        grey = pixels.mean(2, keepdims=True)
        folds = np.zeros(known.shape)
        folds[known] = noise(place[known] * [1.0, 0.25, 0.25], 0.0011, 33) - 0.5
        upper = smoothstep(center[1] - 0.002, center[1] + 0.003, y)
        natural = (grey + (pixels - grey) * 0.95) * (0.98 - 0.09 * upper + 0.1 * folds)[:, :, None]
        pixels = pixels * (1 - lip[:, :, None]) + natural * lip[:, :, None]
        pixels = toward((140, 100, 86), 0.05 * shade)
        pixels = toward((52, 36, 30), 0.45 * liner)
        pixels = toward((122, 86, 76), 0.65 * margin)
        pixels = toward((90, 60, 52), 0.7 * rim)
        # A close shave: a faint cool shade on the jaw, the chin and over the lip.
        jaw = blur(jaw * (1 - lip), 3) * (1 - 0.8 * blob(0.0, eye[1] - 0.038, 0.022, 0.014, 0.0))
        hairs = np.zeros(known.shape)
        hairs[known] = smoothstep(0.0, 0.7, noise(place[known], 0.0008, 21))
        pixels = toward((112, 92, 84), jaw * (0.14 + 0.05 * hairs))
    # Warmth where the blood is near: the tip of the nose and the ears.
    pixels = toward((206, 112, 100), (0.09 if spec["make_up"] else 0.04) * blob(0.0, eye[1] - 0.033, 0.011, 0.01, 0.0))
    ears = known * smoothstep(0.066, 0.078, x)
    pixels = toward((200, 106, 96), 0.16 * ears)
    # A soft shade under the brows' hairs: a full brow with soft ends, not single strokes.
    along, over, thick = (np.array(v) for v in zip(*spec["brow_line"]))
    at = np.clip(x, along[0], along[-1])
    off = (y - eye[1] - np.interp(at, along, over)) / (0.0019 * np.interp(at, along, thick))
    brow = np.exp(-(off**2)) * known * (z > eye[2] - 0.02)
    brow *= smoothstep(along[0] - 0.004, along[0] + 0.015, x) * (1 - smoothstep(along[-1] - 0.013, along[-1] + 0.002, x))
    pixels = toward(np.asarray(spec["brows"][1], float) * 1.9, spec["brow_shade"] * (0.36 + 0.08 * grain) * brow)
    # The scalp under the hair.
    hair = person_hair.scalp(head, spec["hair"], place, known)
    # Thin toward the hairline: a warm brown, not a dark band.
    deep = smoothstep(0.45, 0.9, hair)[:, :, None]
    pixels = toward(np.array([96, 66, 50]) * (1 - deep) + np.array([27, 19, 16]) * deep, 0.95 * hair)
    # Where skin shines a little: the forehead, the bridge and the tip of the nose, the bone
    # under the eyes and the chin.
    zones = (
        0.3 * blob(0.0, eye[1] + 0.043, 0.024, 0.017)
        + 0.34 * blob(0.0, eye[1] - 0.012, 0.0055, 0.022, 0.02)
        + 0.42 * blob(0.0, eye[1] - 0.031, 0.0085, 0.008, 0.0)
        + 0.22 * blob(0.045, eye[1] - 0.023, 0.014, 0.007)
        + 0.18 * blob(0.0, eye[1] - 0.092, 0.011, 0.008)
    )
    gloss = np.clip(np.maximum(lip * (0.85 if spec["make_up"] else 0.35), zones * (1 - hair)), 0, 1)
    out = Image.fromarray(np.clip(pixels + 0.5, 0, 255).astype(np.uint8), "RGB")
    return out, Image.fromarray((gloss * 255 + 0.5).astype(np.uint8), "L")


def blur(values, radius):
    """A Gaussian blur of an image of numbers in [-1, 1]."""
    image = Image.fromarray(np.clip(values * 127 + 128, 0, 255).astype(np.uint8), "L")
    return (np.asarray(image.filter(ImageFilter.GaussianBlur(radius)), float) - 128) / 127


def lid_edges(body, quads, island_of_tri, islands):
    """The edges of the lids of the left eye: where the skin of the head meets the socket, over
    the eye's middle and under it; each from the inner corner out."""
    of = lambda name: set(quads[island_of_tri == islands[name]].ravel())
    ring = np.array(sorted(of("head") & of("socketL")))
    assert len(ring) > 8, "the eye's opening"
    q = body[ring]
    inner, outer = q[q[:, 0].argmin()], q[q[:, 0].argmax()]
    t = (q[:, 0] - inner[0]) / (outer[0] - inner[0])
    upper = q[q[:, 1] >= inner[1] + (outer[1] - inner[1]) * t - 1e-6]
    lower = q[q[:, 1] <= inner[1] + (outer[1] - inner[1]) * t + 1e-6]
    return upper[np.argsort(upper[:, 0])], lower[np.argsort(lower[:, 0])]


def paint_eye(texture, box):
    """The eye's texture repainted: a warm brown iris with a dark rim and fine rays, a dark
    pupil, a warm white, the lid's shade and a small catchlight."""
    u0, v0, u1, v1 = box
    shade = np.asarray(texture).astype(float)
    left, right = u0 * texture.width, u1 * texture.width
    top, bottom = (1 - v1) * texture.height, (1 - v0) * texture.height
    ys, xs = np.mgrid[0 : texture.height, 0 : texture.width].astype(float)
    # The middle of the pupil: the darkest part of the eye.
    lum = shade[:, :, :3].mean(2)
    dark = (lum < np.percentile(lum[int(top) : int(bottom), int(left) : int(right)], 3))
    dark &= (xs > left) & (xs < right) & (ys > top) & (ys < bottom)
    cx, cy = xs[dark].mean(), ys[dark].mean()
    size = right - left
    r = np.hypot(xs - cx, ys - cy) / size
    angle = np.arctan2(ys - cy, xs - cx)
    iris = 1 - smoothstep(0.222, 0.238, r)
    rgb = shade[:, :, :3]
    # The white: warm, a little pink toward the corners, darker far from the iris.
    corner = smoothstep(0.24, 0.46, np.abs(xs - cx) / size)
    white = np.array([204, 196, 191]) + corner[:, :, None] * (np.array([182, 142, 134]) - [204, 196, 191])
    white = white + (rgb - rgb[r > 0.3].mean(0)) * 0.35
    rgb = rgb + (white - rgb) * (0.75 * (1 - iris))[:, :, None]
    # Rays from the pupil.
    rng = np.random.default_rng(5)
    rays = rng.uniform(0, 1, 180)
    rays = 0.5 * rays + 0.25 * (np.roll(rays, 1) + np.roll(rays, -1))
    ray = np.interp((angle + np.pi) / (2 * np.pi) * 180, np.arange(180), rays, period=180)
    lower = smoothstep(cy - 0.05 * size, cy + 0.15 * size, ys)
    brown = np.array([70, 40, 26]) * (0.65 + 0.6 * ray + 0.5 * lower)[:, :, None]
    # A lighter ring round the pupil, a dark rim round the iris.
    brown += (np.exp(-(((r - 0.085) / 0.022) ** 2)) * (0.5 + ray))[:, :, None] * [30, 18, 8]
    brown *= (1 - 0.7 * smoothstep(0.165, 0.228, r))[:, :, None]
    brown += smoothstep(0.09, 0.072, r)[:, :, None] * (np.array([12, 8, 8]) - brown)
    rgb = rgb + (brown - rgb) * iris[:, :, None]
    # The upper lid shades the top of the eye.
    rgb *= (0.68 + 0.32 * smoothstep(cy - 0.22 * size, cy + 0.02 * size, ys))[:, :, None]
    glint = 1 - smoothstep(0.024, 0.038, np.hypot(xs - (cx - 0.07 * size), ys - (cy - 0.03 * size)) / size)
    rgb = rgb + (np.array([255, 255, 255]) - rgb) * glint[:, :, None]
    shade[:, :, :3] = rgb
    return Image.fromarray(np.clip(shade, 0, 255).astype(np.uint8), "RGBA")


def face_warp(p, eye_y, spec, pivot_z):
    """The face narrower outside the eyes and the lower face a little longer (the head of the
    data is broad and short beside a fashion model's): for positions of the posed body, m."""
    out = np.array(p, float)
    dy = out[..., 1] - eye_y
    head = smoothstep(-0.165, -0.12, dy)
    heights, factors = spec["narrow"]
    keep = 0.026
    ax = np.abs(out[..., 0])
    # A soft corner where the narrowing starts.
    past = 0.5 * (ax - keep + np.sqrt((ax - keep) ** 2 + 0.008**2))
    factor = np.interp(dy, heights, factors)
    out[..., 0] = np.sign(out[..., 0]) * (ax - (1 - factor) * past * head)
    out[..., 0] *= 1 - (1 - spec["slim"]) * head
    low = 0.5 * (dy - np.sqrt(dy**2 + 0.012**2)) + 0.006
    out[..., 1] += spec["longer"] * np.maximum(low, -0.12) * head
    if "taper" in spec:
        under, shifts = spec["taper"]
        side = smoothstep(0.02, 0.065, np.abs(out[..., 0]))
        out[..., 0] -= np.sign(out[..., 0]) * np.interp(eye_y - out[..., 1], under, shifts) * side
    pivot = np.array([0.0, eye_y + spec["pivot"], pivot_z])
    return pivot + (out - pivot) * (1 + (spec["head"] - 1) * head[..., None])


def eye_grow(p, centers, scale):
    """Points within 15 mm of an eye's middle `scale` times as far from it, fading out to 30 mm."""
    out = np.array(p, float)
    for center in centers:
        off = out - center
        weight = 1 - smoothstep(0.015, 0.03, np.linalg.norm(off, axis=-1))
        out += off * ((scale - 1) * weight)[..., None]
    return out


def jaw_outline(p, tris, eye, level):
    """The front outline of the jaw, from the height `level` by the ear lobes down to the middle
    of the chin, as (angle below the level, distance from the point of the middle at it). The
    upper part is where the slices end at the sides; the lower part is the jaw's lower border:
    in each upright slice the point farthest down and forward."""
    at = []

    def cut(axis, value):
        side = p[:, axis][tris] - value
        hit = tris[(side.min(1) < 0) & (side.max(1) >= 0)]
        points = []
        for k in range(3):
            a, b = p[hit[:, k]], p[hit[:, (k + 1) % 3]]
            cross = (a[:, axis] < value) != (b[:, axis] < value)
            t = (value - a[cross, axis]) / (b[cross, axis] - a[cross, axis])
            points.append(a[cross] + t[:, None] * (b[cross] - a[cross]))
        return np.vstack(points)

    for y in np.arange(level, level - 0.031, -0.003):
        q = cut(1, y)
        q = q[(q[:, 2] > eye[2] - 0.085) & (np.abs(q[:, 0]) < 0.09)]
        at.append((np.abs(q[:, 0]).max(), y))
    for x in np.arange(0.0005, at[-1][0] - 0.006, 0.003):
        q = cut(0, x)
        q = q[(q[:, 2] > eye[2] - 0.045) & (q[:, 1] > eye[1] - 0.128) & (q[:, 1] < level)]
        at.append((x, q[np.argmax(0.7 * q[:, 2] - q[:, 1]), 1]))
    x, y = np.array(at).T
    angle, distance = np.arctan2(level - y, x), np.hypot(x, level - y)
    order = np.argsort(angle)
    even = np.linspace(0, np.pi / 2, 46)
    distance = np.interp(even, angle[order], distance[order])
    for _ in range(3):
        distance[1:-1] = (distance[:-2] + 2 * distance[1:-1] + distance[2:]) / 4
    return even, distance


def jaw_warp(p, tris, eye, spec):
    """Moves the lower face so that the front outline from the ear lobe to the chin is one convex
    curve, (x / half)^a + (depth / height)^b = 1 with a, b >= 1. The mouth and the nose stay.
    Before that, the underside of the jaw is raised more the farther back it is, so that the jaw
    line rises from the chin to the ear."""
    drop, a, b, wide, rise = spec["jaw"]
    level = eye[1] - drop
    chin = eye[1] - 0.1
    y, z = p[:, 1], p[:, 2]
    back = np.clip((eye[2] - 0.008 - z) / 0.062, 0, 1)
    under = smoothstep(chin - 0.045, chin - 0.004, y) * (1 - smoothstep(chin + 0.006, chin + 0.03, y))
    under *= smoothstep(eye[2] - 0.135, eye[2] - 0.095, z) * (1 - smoothstep(0.05, 0.075, np.abs(p[:, 0])))
    p = p.copy()
    p[:, 1] = y + rise * back * under
    angle, now = jaw_outline(p, tris, eye, level)
    half, height = now[0] * wide, now[-1]
    low, high = np.zeros(len(angle)), np.full(len(angle), 0.2)
    for _ in range(40):
        r = (low + high) / 2
        inside = (r * np.cos(angle) / half) ** a + (r * np.sin(angle) / height) ** b < 1
        low, high = np.where(inside, r, low), np.where(inside, high, r)
    factor = low / now
    across, depth = np.abs(p[:, 0]), level - p[:, 1]
    theta = np.arctan2(np.maximum(depth, 0), across)
    share = np.hypot(across, depth) / np.interp(theta, angle, now)
    weight = smoothstep(0.42, 0.95, share) * (1 - smoothstep(1.05, 1.7, share))
    weight *= smoothstep(-0.02, 0.008, depth) * smoothstep(eye[2] - 0.13, eye[2] - 0.095, p[:, 2])
    scale = 1 + (np.interp(theta, angle, factor) - 1) * weight
    out = p.copy()
    out[:, 0] = p[:, 0] * scale
    out[:, 1] = level - depth * np.where(depth > 0, scale, 1)
    return out


def nose_warp(p, eye, spec):
    """The nose's tip back, up and narrower."""
    back, up, narrow = spec["nose"]
    front = p[(np.abs(p[:, 0]) < 0.004) & (np.abs(p[:, 1] - eye[1] + 0.033) < 0.014)]
    tip = front[np.argmax(front[:, 2])]
    off = p - tip
    weight = np.exp(-(((off[:, 0] / 0.02) ** 2 + (off[:, 1] / 0.016) ** 2 + (off[:, 2] / 0.022) ** 2) ** 2))
    out = p.copy()
    out[:, 0] *= 1 - narrow * weight
    out[:, 1] += up * weight
    out[:, 2] -= back * weight
    return out


def shape_brows(brows, body, tris, eye_y, line):
    """Lays the brow cards along `line`: (from the middle, over the eyes, how thick against the
    data's), m, from the inner end to the tail; the card stays as far off the skin as it was."""
    t = body[tris]
    near = (np.abs(t[:, :, 0]).max(1) < 0.1) & (np.abs(t[:, :, 1] - eye_y - 0.02).min(1) < 0.04)
    near &= np.cross(t[:, 1] - t[:, 0], t[:, 2] - t[:, 0])[:, 2] > 0
    a, b, c = (t[near, k] for k in range(3))

    def skin_z(q):
        """The front of the skin at the places (x, y)."""
        e1, e2, d = (b - a)[:, :2], (c - a)[:, :2], q[:, None, :] - a[None, :, :2]
        det = e1[:, 0] * e2[:, 1] - e1[:, 1] * e2[:, 0]
        det = np.where(np.abs(det) > 1e-12, det, 1e-12)
        u = (d[:, :, 0] * e2[:, 1] - d[:, :, 1] * e2[:, 0]) / det
        v = (e1[:, 0] * d[:, :, 1] - e1[:, 1] * d[:, :, 0]) / det
        z = a[:, 2] + u * (b - a)[:, 2] + v * (c - a)[:, 2]
        z = np.where((u >= -1e-3) & (v >= -1e-3) & (u + v <= 1.001), z, -np.inf)
        found = z.max(1)
        assert np.isfinite(found).all(), "a brow off the face"
        return found

    p = brows["p"]
    off = p[:, 2] - skin_z(p[:, :2])
    x, side = np.abs(p[:, 0]), np.sign(p[:, 0])
    low, high = x.min(), x.max()
    edges = np.linspace(low, high, 9)
    at = 0.5 * (edges[:-1] + edges[1:])
    middle = np.array([(p[(x >= l) & (x <= h), 1].max() + p[(x >= l) & (x <= h), 1].min()) / 2 for l, h in zip(edges, edges[1:])])
    along, over, thick = (np.array(v) for v in zip(*line))
    new_x = along[0] + (x - low) / (high - low) * (along[-1] - along[0])
    new_y = eye_y + np.interp(new_x, along, over) + (p[:, 1] - np.interp(x, at, middle)) * np.interp(new_x, along, thick)
    brows["p"] = np.stack([new_x * side, new_y, p[:, 2]], 1)
    brows["p"][:, 2] = skin_z(brows["p"][:, :2]) + np.clip(off, 0.0021, 0.0029)


# ---- One person ------------------------------------------------------------------------------

SKIN, EYES, BROWS, LASHES, HAIR, SHOES = range(6)
HEAD, FOOT = range(2)


def load(name):
    """A module beside this script (the script runs with `-I`, which leaves its folder out)."""
    spec = importlib.util.spec_from_file_location(name, Path(__file__).with_name(f"{name}.py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


person_hair = load("person_hair")


def person(base, kind, spec, out):
    data = base.data
    rest = base.shaped(spec["targets"])
    rot, move = pose(base, rest)
    posed = skin(rest, base.weights, rot, move)
    head_bones = base.subtree("head")
    floor = posed[:BODY, 1].min()
    unit = HEIGHT / (posed[:BODY, 1].max() - floor)

    def canon(p):
        return (p - [0, floor, 0]) * unit

    # The height of the eyes, from the eyeballs.
    eyeballs = proxy(base, rest, "eyes_high-poly")
    at_eyes = canon(skin(eyeballs["p"], eyeballs["bones"], rot, move))
    eye_y = at_eyes[:, 1].mean()
    pivot_z = at_eyes[:, 2].mean() - 0.075

    p = canon(posed)
    p[:BODY] = (p[:BODY] + p[base.mirror[:BODY]] * [-1, 1, 1]) / 2
    p = face_warp(p, eye_y, spec, pivot_z)
    face = np.concatenate([base.faces[:, [0, 1, 2]], base.faces[:, [0, 2, 3]]])
    marks_at = np.array([0.0, eye_y, at_eyes[:, 2].max()])
    p[:BODY] = nose_warp(jaw_warp(p[:BODY], face, marks_at, spec), marks_at, spec)

    def joint(name, end="head"):
        key = base.bones[name][end]
        i = base.bone_names.index(key.split("____")[0])
        at = canon(base.joint(rest, key) @ rot[i].T + move[i])
        return face_warp(at, eye_y, spec, pivot_z)

    eye_middles = [joint("eye.L"), joint("eye.R")]
    grow = spec.get("eye_grow", 1.0)
    p[:BODY] = eye_grow(p[:BODY], eye_middles, grow)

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

    # The source has a corner at the top of the shin, under the knee (8 mm between two rings of
    # vertices), which shows in the outline of the leg.
    y = body[:, 1]
    shin = smoothstep(knee[1] - 0.13, knee[1] - 0.08, y) * (1 - smoothstep(knee[1] + 0.01, knee[1] + 0.05, y))
    body[:] = fair(body, quads[(quads < BODY).all(1)], shin * (arm < 0.1), SHIN_SMOOTHING)
    firm_layer(body, quads, smooth_values(arm, quads, 6), head, crotch, knee[1], neck_base)
    normals = normals_of(body, tris)

    # ---- Proxies ----
    def fitted(name, warp=True):
        m = proxy(base, rest, name)
        m["p"] = canon(skin(m["p"], m["bones"], rot, move))
        if warp:
            m["p"] = face_warp(m["p"], eye_y, spec, pivot_z)
        return m

    eye = joint("eye.L")

    # The eyeballs move with the face, but stay round.
    eyes = fitted("eyes_high-poly", warp=False)
    for side in (eyes["p"][:, 0] > 0, eyes["p"][:, 0] < 0):
        middle = eyes["p"][side].mean(0)
        # And lie a little deeper: where an eyeball and a lid nearly touch, the edge of the
        # eye is jagged.
        eyes["p"][side] += face_warp(middle, eye_y, spec, pivot_z) - middle - [0, 0, 0.0007]
        eyes["p"][side] = eye_grow(eyes["p"][side], eye_middles, grow)
    labels = components(eyes["tris"], len(eyes["p"]))
    ball = np.zeros(len(eyes["p"]), bool)
    for label in np.unique(labels):
        m = labels == label
        uvs = eyes["uv"][eyes["uvt"][np.isin(eyes["tris"][:, 0], np.flatnonzero(m))].ravel()]
        if np.ptp(uvs[:, 0]) > 0.3:  # the eyeball; the other piece is the clear cornea
            ball[m] = True
    eyes = select(eyes, ball[eyes["tris"]].all(1))

    brows = fitted(spec["brows"][0])
    shape_brows(brows, body, tris, eye[1], spec["brow_line"])

    # The hair, of the head's own shape.
    ear = sum(np.linalg.norm(base.target(f"ears/{side}-ear-scale-incr"), axis=1) for side in "lr")[:BODY]
    of_head = base.weights[:, head_bones].sum(1)[:BODY] > 0.5
    # The middle of an ear is where the hairline goes over it.
    ear_at = body[of_head & (ear > 0.85 * ear.max()) & (body[:, 0] > 0)].mean(0)
    # Without the ears: their rims would make the head there as wide as they are.
    on_head = (of_head & (ear < 0.25 * ear.max()))[quads].all(1)
    head_tris = np.concatenate([quads[on_head][:, [0, 1, 2]], quads[on_head][:, [0, 2, 3]]])
    hair_head = person_hair.Head(body, head_tris, eye[1], kind, ear_at)
    hairs = {name: person_hair.STYLES[name](hair_head, clip) for name in spec["hair"]}
    lashes = fitted(spec["lashes"][0])
    lashes["p"] = eye_grow(lashes["p"], eye_middles, grow)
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
    source = one_color(source, base.uvs, quads, uvt, island_of_tri, islands, body, eye)
    source = skin_color(source, base.uvs, quads, uvt, island_of_tri, islands, body, normals, skin_marks(joint))

    oris = [i for i, name in enumerate(base.bone_names) if name.startswith("oris")]
    head_faces = np.flatnonzero(island_of_tri == islands["head"])
    lids = lid_edges(body, quads, island_of_tri, islands)
    # Upper lashes that lie forward, not up over the lid: there the lit skin between them reads
    # as pale strokes in a fine picture.
    mirrored = np.abs(lashes["p"]) * [1, 0, 0] + lashes["p"] * [0, 1, 1]
    near = lids[0][np.linalg.norm(mirrored[:, None] - lids[0][None], axis=2).argmin(1)]
    top = (mirrored[:, 1] > lids[0][:, 1].min())[:, None]
    mirrored = np.where(top, near + (mirrored - near) * [0.9, 0.4, 1.2] + [0, 0, 0.0005], mirrored)
    lashes["p"] = mirrored * np.where(lashes["p"][:, :1] < 0, [-1, 1, 1], [1, 1, 1])
    source, gloss = face_paint(
        source, base.uvs, quads, uvt, head_faces, body, base.weights[:BODY][:, oris].sum(1), eye, lids, hair_head, spec
    )

    # The insides of the mouth and of the eye sockets, where a gap shows them: dark, not red.
    inside = np.zeros((source.width, source.width), bool)
    for name in ("mouth", "socketL", "socketR"):
        faces = np.flatnonzero(island_of_tri == islands[name])
        triangles = [(uvt[f][t], quads[f][t]) for f in faces for t in ([0, 1, 2], [0, 2, 3])]
        inside |= rasterize(source.width, base.uvs, triangles, np.ones(BODY))[1]
    inside = Image.fromarray(inside.astype(np.uint8) * 255).filter(ImageFilter.MaxFilter(5))
    source = Image.composite(Image.new("RGB", source.size, (92, 52, 50)), source, inside)

    atlas = Atlas(2048, 2048, "RGB", tuple(np.asarray(source)[10, 10]))
    shine = Atlas(2048, 2048, "L", 0)

    def box(name):
        return bounds(base.uvs[of_uv == islands[name]])

    def aspect(b):
        return (b[2] - b[0]) / (b[3] - b[1])

    place = {
        # name: x, y, height in the atlas, turned
        "body": (8, 1104, 936, False),
        "handL": (864, 1104, 460, False),
        "footL": (864, 1600, 260, False),
        "mouth": (1400, 1104, 260, False),
        "socketL": (1400, 1400, 120, False),
    }
    remaps = {}
    b = box("head")
    height = int(round(2024 * aspect(b)))  # turned: its width in the source is its height here
    remaps["head"] = atlas.put(source, b, 12, 12, 2024, min(height, 1072), turn=True, margin=12)
    shine.put(gloss, b, 12, 12, 2024, min(height, 1072), turn=True, margin=12)
    for name, (x, y, h, turn) in place.items():
        b = box(name)
        remaps[name] = atlas.put(source, b, x, y, int(round(h * aspect(b))), h, turn=turn, margin=12)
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
    shine.image.save(out / f"{kind}-shine.png")

    person_hair.texture().save(out / "hair.webp", quality=88, alpha_quality=92, method=6, exact=True)

    # The detail atlas: one eye (both use it), the lashes and the brows.
    detail = Atlas(512, 768, "RGBA", (0, 0, 0, 0))
    eye_texture = Image.open(data / "textures" / spec["eyes"]).convert("RGBA")
    right_eye = eyes["p"][eyes["tris"][:, 0], 0] < 0
    uvs_of = {}
    for side, m in (("R", right_eye), ("L", ~right_eye)):
        uvs_of[side] = np.unique(eyes["uvt"][m].ravel())
    b = bounds(eyes["uv"][uvs_of["L"]])
    remap = detail.put(paint_eye(eye_texture, b), b, 4, 4, 504, 504, margin=2)
    centers = {side: eyes["uv"][ids].mean(0) for side, ids in uvs_of.items()}
    moved = eyes["uv"].copy()
    moved[uvs_of["L"]] = remap(eyes["uv"][uvs_of["L"]])
    moved[uvs_of["R"]] = remap(eyes["uv"][uvs_of["R"]] - centers["R"] + centers["L"])
    eyes["uv"] = moved

    name, gain = spec["lashes"]
    brow_name, brow_color, brow_gain = spec["brows"]
    for mesh, name, y, color, gain in (
        (lashes, name, 516, (20, 14, 14), gain),
        (brows, brow_name, 644, brow_color, brow_gain),
    ):
        rgba = np.asarray(Image.open(data / "textures" / f"{name}.png").convert("RGBA")).astype(float)
        flat = np.zeros_like(rgba)
        # The color, with a little of the texture's own light and dark.
        light = rgba[:, :, :3].mean(2, keepdims=True) / 255
        flat[:, :, :3] = np.asarray(color, float) * (0.8 + 1.2 * light)
        flat[:, :, 3] = np.clip(rgba[:, :, 3] * gain, 0, 255)
        if mesh is brows:
            # The inner ends thin out and are lighter: not two dark blocks.
            x = np.abs(mesh["p"][:, :1])
            where, known = rasterize(rgba.shape[0], mesh["uv"], list(zip(mesh["uvt"], mesh["tris"])), x)
            where, known = spread(where, known, 4)
            full = np.where(known, smoothstep(x.min() + 0.002, x.min() + 0.022, where[:, :, 0]), 1.0)
            flat[:, :, 3] *= full
            flat[:, :, :3] += (1 - full)[:, :, None] * [58, 42, 34]
            # The card's own outline cuts hairs off in straight lines: fade to it.
            _, known = rasterize(rgba.shape[0], mesh["uv"], list(zip(mesh["uvt"], mesh["tris"])), np.ones(len(mesh["p"])))
            inner = Image.fromarray(known.astype(np.uint8) * 255).filter(ImageFilter.MinFilter(13))
            flat[:, :, 3] *= np.asarray(inner.filter(ImageFilter.GaussianBlur(5)), float) / 255
        texture = Image.fromarray(np.clip(flat, 0, 255).astype(np.uint8), "RGBA")
        b = bounds(mesh["uv"])
        remap = detail.put(texture, b, 4, y, 504, 120, margin=2)
        mesh["uv"] = remap(mesh["uv"])
    detail.image.save(out / f"{kind}-detail.webp", quality=90, alpha_quality=95, method=6, exact=True)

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

    def both(v):
        return (v + v[base.mirror[:BODY]]) / 2

    close, arm_smooth, head = map(both, (close, arm_smooth, head))
    covered &= covered[base.mirror[:BODY]]

    # ---- Write ----
    used = np.unique(all_tris)
    new = np.full(BODY, -1)
    new[used] = np.arange(len(used))
    corners = all_tris.ravel().astype(np.int64) * 1_000_000 + all_uvt.ravel()
    unique, inverse = np.unique(corners, return_inverse=True)
    render_position = new[unique // 1_000_000]
    render_uv = uv[unique % 1_000_000]

    def u8(v):
        return np.clip(np.round(v * 255), 0, 255).astype(np.uint8)

    with open(out / f"{kind}.person", "wb") as f:
        f.write(b"TPSN")
        f.write(struct.pack("<II", 5, 0 if kind == "female" else 1))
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
            1.0,  # the lower leg's factor: make-person sets it
            0.0,  # how far out the thigh is: the same
        ]
        assert len(frame) == 53
        f.write(struct.pack("<I", len(frame)))
        f.write(np.asarray(frame, "<f4").tobytes())
        f.write(struct.pack("<III", len(used), len(unique), len(inverse)))
        f.write(np.round(body[used] * 1e4).astype("<i2").tobytes())
        for values in (close, arm_smooth, head, covered.astype(float)):
            f.write(u8(values[used]).tobytes())
        f.write(np.zeros(len(used), np.uint8).tobytes())  # the inset: make-person sets it
        f.write(np.full(len(used), 255, np.uint8).tobytes())  # the occlusion: the same
        f.write(render_position.astype("<u2").tobytes())
        f.write(np.round(np.clip(render_uv, 0, 1) * 65535).astype("<u2").tobytes())
        f.write(inverse.astype("<u2").tobytes())
        f.write(struct.pack("<I", 0))  # the live view's triangles: make-person makes them

        parts = [(EYES, HEAD, eyes), (BROWS, HEAD, brows), (LASHES, HEAD, lashes), (SHOES, FOOT, shoes)]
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
            f.write(struct.pack("<I", 0))  # the live view's triangles
            f.write(np.full(len(positions), 255, np.uint8).tobytes())  # occlusion

    for name, mesh in hairs.items():
        positions, uvs, inverse = split_at_seams(mesh)
        with open(out / f"{kind}-{name}.hair", "wb") as f:
            f.write(b"TPSH")
            f.write(struct.pack("<IIII", 2, 0 if kind == "female" else 1, len(positions), len(inverse)))
            f.write(np.round(positions * 1e4).astype("<i2").tobytes())
            f.write(np.round(np.clip(uvs, 0, 1) * 65535).astype("<u2").tobytes())
            f.write(inverse.astype("<u2").tobytes())
            f.write(np.full(len(positions), 255, np.uint8).tobytes())  # occlusion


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
    frame = np.frombuffer(data, "<f4", 53, 16).astype(float)
    at = 16 + 4 * 53
    nv, nr, ni = struct.unpack_from("<III", data, at)
    at += 12
    positions = np.frombuffer(data, "<i2", 3 * nv, at).reshape(-1, 3).astype(float) * 1e-4
    at += 6 * nv
    arm = np.frombuffer(data, "u1", nv, at + nv).astype(float) / 255
    at += 6 * nv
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
    # A crew neck at the base of the neck, a little lower in front than behind.
    front = smoothstep(-0.035, 0.005, z - frame[29])
    wide = 0.085
    scoop = np.sqrt(np.clip(1 - (x / wide) ** 2, 0, 1))
    deep = front * 0.03 + (1 - front) * 0.008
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
    # line: from it the renderer draws a crisp edge at any size (192: 8 mm outside or more,
    # 255: 8 mm inside or more). A viewer that does not read it still shows the body dressed.
    # No alpha is under 128: a browser that decodes the file through a 2D canvas, which keeps
    # colors multiplied by alpha, would lose the colors of low alpha.
    cover = np.clip(0.5 + (sd - 0.004) / 0.003, 0, 1) * known
    pixels = np.asarray(atlas).astype(float)
    pixels = pixels * (1 - cover[:, :, None]) + np.asarray(BASE_COLOR, float) * cover[:, :, None]
    # Far from the skin that shows, the file holds nothing of the data's body: the layer's color.
    shows = Image.fromarray(((known & (sd < 0.006)) * 255).astype(np.uint8))
    near = np.asarray(shows.filter(ImageFilter.MaxFilter(17))) > 0
    pixels[~near] = BASE_COLOR
    distance = np.where(known, np.clip(0.5 + sd / 0.016, 0, 1), 0)
    # Over 192: how far inside the layer. Under it, on the skin: the shine of the lips.
    shine = np.asarray(Image.open(work / f"{kind}-shine.png"), float) / 255
    alpha = np.where(distance > 0, 192 + 63 * distance, 192 - 64 * shine)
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
        for name in (f"{kind}-detail.webp", "hair.webp"):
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
