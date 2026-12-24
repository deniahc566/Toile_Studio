//! A line inside a piece that folds (v2 ticket 23): a pressed crease, a roll line, a turned edge.
//!
//! **The angle.** The fold angle φ of a hinge is signed: 0 flat, positive toward the right side
//! of the fabric (the right sides come together), negative toward the wrong side, ±π folded flat.
//! It is `atan2` of the two triangle normals, written with + − × ÷ only ([`angle`]), so that the
//! CPU and the GPU get the same bits.
//!
//! **Why a new energy.** The bending energy of [`crate::energy::hinge_energy`] has no sign (it
//! does not know the side) and grows without bound at π, so a flat fold did not close. A hinge on
//! a fold line has `½ K (φ − φ0)²` instead: `φ0` the fold angle asked for, `K` the strength times
//! the edge's length. It is smooth and bounded at π. Its force stops growing at [`REACH`] radians
//! from φ0 (the energy goes on linearly): a Newton step then moves a vertex at most about
//! `REACH` triangle heights, so a fold that starts far from its angle does not overshoot. The
//! Hessian block is `K ∇φ ∇φᵀ` (Gauss–Newton, positive semi-definite). The energy check
//! (ticket 42) counts it like any other element.
//!
//! **Layers.** Two layers that a flat fold lays on each other are held apart by one-sided
//! contacts, a vertex of the lower layer against the triangle over it ([`LayerContact`]): the
//! pairs are known from the pattern ([`folded_shape`]), so no search runs and the cloth collision
//! can stay off.
//!
//! Both are records in [`crate::ClothSetup::hinges`], marked by a negative `w[3]`:
//!
//! | record | `v` | `w` |
//! |---|---|---|
//! | crease | edge `e0 e1`, then the opposite vertices `o0 o1`; `(e0, e1, o0)` counterclockwise seen from the right side | `φ0`, `K` (N·m), 0, −1 |
//! | layer contact | the vertex, then the triangle `a b c` | the weights of `b` and `c`, side × least distance (m, never 0), −k (N/m) |
//!
//! **The folded start.** Cloth that starts flat and is folded by forces ends crumpled, so a
//! folded piece starts folded by geometry ([`folded_shape`]), and the creases only hold it.

use glam::{DVec2, DVec3, Mat3, Vec3};

use crate::collide::cross3;
use crate::energy::outer;
use crate::setup::Hinge;

/// Beyond this many radians from the fold angle the force of a crease stops growing.
pub const REACH: f32 = 0.5;

/// A layer contact acts only while the vertex is within this far of its point on the triangle,
/// sideways (m): farther, the layers do not lie on each other, and the triangle's plane would
/// push from beside (a flap that swings onto its base from flat blew up).
pub const SLIDE: f32 = 0.015;

/// The default strength of a crease, N (N·m of torque per metre of line and per radian).
pub const STRENGTH: f32 = 0.05;

const HALF_PI: f32 = std::f32::consts::FRAC_PI_2;
const PI: f32 = std::f32::consts::PI;
const TAU: f32 = std::f32::consts::TAU;

/// The share of the fold angle that the creases have in frame `frame` (from 0) of a ramp over
/// `ramp` frames.
pub fn ramp_share(frame: u64, ramp: u32) -> f32 {
    ((frame + 1) as f32 / ramp.max(1) as f32).min(1.0)
}

/// The angle of the point `(c, s)`, radians in −π … π: `atan2(s, c)` with a polynomial of the
/// ratio (within 1e-5 rad), the same operations as `fold_angle` in `solver.wgsl`.
pub fn angle(s: f32, c: f32) -> f32 {
    let a = s.abs();
    let b = c.abs();
    let large = a.max(b);
    if large.is_nan() || large <= 0.0 {
        return 0.0;
    }
    let z = a.min(b) / large;
    let z2 = z * z;
    let mut r = z
        * (0.999_866
            + z2 * (-0.330_299_5 + z2 * (0.180_141 + z2 * (-0.085_133 + z2 * 0.020_835_1))));
    if a > b {
        r = HALF_PI - r;
    }
    if c < 0.0 {
        r = PI - r;
    }
    if s < 0.0 {
        r = -r;
    }
    r
}

/// The record of a crease on the edge `e0 e1` with the opposite vertices `o0 o1` (`(e0, e1, o0)`
/// counterclockwise seen from the right side): fold angle `rest` (radians), stiffness `k` (N·m).
pub fn crease(v: [u32; 4], rest: f32, k: f32) -> Hinge {
    Hinge {
        v,
        w: [rest, k, 0.0, -1.0],
    }
}

/// True for a crease or a layer contact (not a bending hinge).
pub fn is_fold(hinge: &Hinge) -> bool {
    hinge.w[3] < 0.0
}

/// True for a crease.
pub fn is_crease(hinge: &Hinge) -> bool {
    hinge.w[3] < 0.0 && hinge.w[2] == 0.0
}

/// The fold angle of the hinge `[e0, e1, o0, o1]` at these positions, radians.
pub fn fold_angle(x: [Vec3; 4]) -> f32 {
    let e = x[1] - x[0];
    let len = e.dot(e).sqrt();
    let n0 = cross3(e, x[2] - x[0]);
    let n1 = cross3(x[3] - x[0], e);
    if len.is_nan() || len <= 1.0e-9 {
        return 0.0;
    }
    angle(-cross3(n0, n1).dot(e) / len, n0.dot(n1))
}

/// `φ − φ0` of a crease, the branch cut of φ a quarter turn on the far side of flat from φ0: a
/// fold that goes a little past ±π reads as over-folded, not as folded the other way.
fn crease_error(hinge: &Hinge, x: [Vec3; 4]) -> f32 {
    let rest = hinge.w[0];
    let mut phi = fold_angle(x);
    if rest > 0.0 && phi < -HALF_PI {
        phi += TAU;
    }
    if rest < 0.0 && phi > HALF_PI {
        phi -= TAU;
    }
    phi - rest
}

/// The unit normal of the triangle of a layer contact (`x[1..4]`) and the vertex's depth inside
/// its least distance, or `None` if it is outside.
fn contact_depth(hinge: &Hinge, x: [Vec3; 4]) -> Option<(Vec3, f32)> {
    let n = cross3(x[2] - x[1], x[3] - x[1]);
    let l = n.dot(n).sqrt();
    if l.is_nan() || l <= 1.0e-12 {
        return None;
    }
    let n = n * (1.0 / l);
    let q = x[1] + (x[2] - x[1]) * hinge.w[0] + (x[3] - x[1]) * hinge.w[1];
    let side = if hinge.w[2] < 0.0 { -1.0 } else { 1.0 };
    let apart = x[0] - q;
    let along = n.dot(apart);
    let beside = apart - n * along;
    if beside.dot(beside) > SLIDE * SLIDE {
        return None;
    }
    let depth = hinge.w[2].abs() - along * side;
    if depth.is_nan() || depth <= 0.0 {
        return None;
    }
    Some((n * side, depth))
}

/// The energy of a crease or a layer contact, J.
pub fn energy(hinge: &Hinge, x: [Vec3; 4]) -> f32 {
    let (k, error, reach) = if hinge.w[2] == 0.0 {
        (hinge.w[1], crease_error(hinge, x).abs(), REACH)
    } else {
        let Some((_, depth)) = contact_depth(hinge, x) else {
            return 0.0;
        };
        (-hinge.w[3], depth, 2.0 * hinge.w[2].abs())
    };
    if error <= reach {
        0.5 * k * error * error
    } else {
        k * reach * (error - 0.5 * reach)
    }
}

/// The gradient of a crease's or a layer contact's energy for `corner` and its Hessian block
/// (positive semi-definite). The same operations as `fold_block` in `solver.wgsl`.
pub fn force(hinge: &Hinge, corner: u32, x: [Vec3; 4]) -> (Vec3, Mat3) {
    if hinge.w[2] != 0.0 {
        let Some((n, depth)) = contact_depth(hinge, x) else {
            return (Vec3::ZERO, Mat3::ZERO);
        };
        let k = -hinge.w[3];
        let weight = match corner {
            0 => -1.0,
            1 => 1.0 - hinge.w[0] - hinge.w[1],
            2 => hinge.w[0],
            _ => hinge.w[1],
        };
        let gradient = n * (k * depth.min(2.0 * hinge.w[2].abs()) * weight);
        // `2 k |w|`, not the Gauss–Newton `k w²`: the weights' sizes add up to 2, so this bounds the
        // block of the whole contact, and no corner steps more than half the depth (with `k w²` a
        // corner of weight 1/30 stepped 16 times the depth, and a silk strip blew up).
        return (gradient, outer(n, n * (2.0 * k * weight.abs())));
    }
    let e = x[1] - x[0];
    let len = e.dot(e).sqrt();
    let n0 = cross3(e, x[2] - x[0]);
    let n1 = cross3(x[3] - x[0], e);
    let nn0 = n0.dot(n0);
    let nn1 = n1.dot(n1);
    if !(len > 1.0e-9 && nn0 > 1.0e-20 && nn1 > 1.0e-20) {
        return (Vec3::ZERO, Mat3::ZERO);
    }
    let a = n0 * (1.0 / nn0);
    let b = n1 * (1.0 / nn1);
    // ∇φ for the corner.
    let g = match corner {
        0 => a * ((x[2] - x[1]).dot(e) / len) + b * ((x[3] - x[1]).dot(e) / len),
        1 => a * (-(x[2] - x[0]).dot(e) / len) + b * (-(x[3] - x[0]).dot(e) / len),
        2 => a * len,
        _ => b * len,
    };
    let k = hinge.w[1];
    let error = crease_error(hinge, x).clamp(-REACH, REACH);
    (g * (k * error), outer(g, g * k))
}

/// A crease: the hinges along a line of a piece's mesh fold by `angle` (radians, positive toward
/// the right side) with `strength` (N, see [`STRENGTH`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Crease {
    /// The piece: an index into the pieces of the cloth.
    pub piece: usize,
    /// The mesh vertices along the line, in order (`Mesh::constraints`).
    pub line: Vec<u32>,
    pub angle: f32,
    pub strength: f32,
}

/// The folds of a cloth: its creases, and the layer contacts of each piece (by its index).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Folds {
    pub creases: Vec<Crease>,
    pub contacts: Vec<(usize, LayerContact)>,
}

/// A vertex of a lower layer and the triangle over it (mesh vertex indices).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerContact {
    pub vertex: u32,
    pub triangle: [u32; 3],
    /// The barycentric weights of the triangle's second and third corner at the point under the
    /// vertex.
    pub weights: [f32; 2],
    /// The side of the triangle the vertex stays on (the sign, along the triangle's normal by its
    /// corners' order) times the least distance, m.
    pub offset: f32,
}

/// A straight fold line of the pattern (mm, y down) and its fold angle (radians, positive toward
/// the right side), for the start shape.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoldLine {
    pub a: DVec2,
    pub b: DVec2,
    pub angle: f64,
}

/// How a piece starts folded.
#[derive(Debug, Clone, PartialEq)]
pub struct FoldedShape {
    /// Each mesh vertex, mm: x right and y up (the pattern's `(x, −y)`), z toward the right side.
    pub positions: Vec<DVec3>,
    /// How many layers lie over each vertex (0 on top; a half on a flat fold line).
    pub depth: Vec<f64>,
    /// The layer contacts that hold the flat folds apart.
    pub contacts: Vec<LayerContact>,
}

/// The distance to a fold line within which a vertex is on it, mm.
const ON_LINE: f64 = 0.01;
/// From this fold angle (radians) a fold lays its layers flat on each other: the start shape
/// gives them their order, not the rotation.
const FLAT: f64 = 3.0;
/// The share of the layers' gap that the contacts keep.
const KEEP: f64 = 0.6;

/// The start shape of a piece folded at `lines`, by geometry: the part of the piece that has
/// `base` (mm) stays, and each line turns what is beyond it (seen from `base`) by its angle.
/// The lines go across the piece and do not cross each other in it; a line farther from the base
/// comes after a nearer one. Where a flat fold lays layers on each other, the top layer stays at
/// z = 0 and each layer under it is `gap` mm lower; a vertex on a fold line is half way.
///
/// `points` are the mesh vertices in the pattern (mm, y down), `triangles` the mesh's.
pub fn folded_shape(
    points: &[DVec2],
    triangles: &[[u32; 3]],
    lines: &[FoldLine],
    base: DVec2,
    gap: f64,
) -> FoldedShape {
    // In x right, y up.
    let up = |p: DVec2| DVec2::new(p.x, -p.y);
    let base = up(base);
    // Each line: a point, the unit direction and the unit normal away from the base.
    let lines: Vec<(DVec2, DVec2, DVec2, f64)> = lines
        .iter()
        .map(|l| {
            let (a, b) = (up(l.a), up(l.b));
            let d = (b - a).normalize_or_zero();
            let mut m = DVec2::new(-d.y, d.x);
            if m.dot(base - a) > 0.0 {
                m = -m;
            }
            (a, d, m, l.angle)
        })
        .collect();
    let beyond = |p: DVec2, l: &(DVec2, DVec2, DVec2, f64)| (p - l.0).dot(l.2);
    // The rigid map of the part of the piece that holds `at` (not on a line), applied to `p`:
    // the turns of the lines beyond which `at` is, the farthest first.
    let fold = |p: DVec2, at: DVec2| {
        let mut q = p.extend(0.0);
        for line in lines.iter().rev() {
            let (a, d, m, angle) = *line;
            let side = beyond(at, line);
            let turn = if side > ON_LINE {
                angle
            } else if side > -ON_LINE {
                0.5 * angle
            } else {
                continue;
            };
            let axis = (a + d * (q.truncate() - a).dot(d)).extend(0.0);
            let r = q - axis;
            let u = r.truncate().dot(m);
            let along = r.truncate().dot(d);
            let (sin, cos) = turn.sin_cos();
            let (u2, z2) = (u * cos - r.z * sin, u * sin + r.z * cos);
            q = axis + (d * along + m * u2).extend(z2);
        }
        q
    };
    let mut positions: Vec<DVec3> = points.iter().map(|&p| fold(up(p), up(p))).collect();
    let flat: Vec<bool> = lines.iter().map(|l| l.3.abs() > FLAT).collect();
    if !flat.contains(&true) {
        return FoldedShape {
            depth: vec![0.0; points.len()],
            positions,
            contacts: Vec::new(),
        };
    }

    // The layers. A triangle's order among the layers: the turns it went through, as a height
    // that the fold's side gives (a layer turned toward the right side lies over its neighbour).
    let height = |p: DVec2| {
        // Folding toward the right side adds one layer above; each later turn is in the frame
        // of the earlier ones (a turned frame looks down, so its "above" is below).
        let mut h = 0.0;
        for line in lines.iter().rev() {
            if beyond(p, line) > ON_LINE && line.3.abs() > FLAT {
                h = line.3.signum() - h;
            }
        }
        h
    };
    let centres: Vec<DVec2> = triangles
        .iter()
        .map(|t| t.iter().map(|&v| up(points[v as usize])).sum::<DVec2>() / 3.0)
        .collect();
    let heights: Vec<f64> = centres.iter().map(|&c| height(c)).collect();
    // The triangles in the folded plane.
    let planes: Vec<[DVec2; 3]> = triangles
        .iter()
        .zip(&centres)
        .map(|(t, &c)| t.map(|v| fold(up(points[v as usize]), c).truncate()))
        .collect();
    let covers = |p: DVec2, t: usize| -> Option<[f64; 3]> {
        let [a, b, c] = planes[t];
        let den = (b - a).perp_dot(c - a);
        if den.abs() < 1.0e-9 {
            return None;
        }
        let wb = (p - a).perp_dot(c - a) / den;
        let wc = (b - a).perp_dot(p - a) / den;
        let wa = 1.0 - wb - wc;
        (wa >= -1.0e-6 && wb >= -1.0e-6 && wc >= -1.0e-6).then_some([wa, wb, wc])
    };
    let on_line: Vec<bool> = points
        .iter()
        .map(|&p| {
            lines
                .iter()
                .zip(&flat)
                .any(|(l, &f)| f && beyond(up(p), l).abs() <= ON_LINE)
        })
        .collect();
    // For each vertex off the lines: the layers over it (their heights, one each), and the
    // nearest triangle over it.
    let mut depth = vec![0.0f64; points.len()];
    let mut over: Vec<Option<(usize, [f64; 3])>> = vec![None; points.len()];
    for (v, p) in points.iter().enumerate() {
        if on_line[v] {
            continue;
        }
        let at = positions[v].truncate();
        let own = height(up(*p));
        let mut layers: Vec<f64> = Vec::new();
        let mut nearest = f64::INFINITY;
        for t in 0..triangles.len() {
            if heights[t] <= own || triangles[t].contains(&(v as u32)) {
                continue;
            }
            let Some(weights) = covers(at, t) else {
                continue;
            };
            if !layers.contains(&heights[t]) {
                layers.push(heights[t]);
            }
            if heights[t] < nearest {
                nearest = heights[t];
                over[v] = Some((t, weights));
            }
        }
        depth[v] = layers.len() as f64;
    }
    // A vertex on a flat fold line is half way between its neighbours' depths.
    let mut sum = vec![(0.0, 0usize); points.len()];
    for t in triangles {
        for &a in t {
            for &b in t {
                if on_line[a as usize] && !on_line[b as usize] {
                    sum[a as usize].0 += depth[b as usize];
                    sum[a as usize].1 += 1;
                }
            }
        }
    }
    for v in 0..points.len() {
        if on_line[v] && sum[v].1 > 0 {
            depth[v] = sum[v].0 / sum[v].1 as f64;
        }
    }
    for (p, &d) in positions.iter_mut().zip(&depth) {
        p.z -= gap * d;
    }
    let mut contacts = Vec::new();
    for v in 0..points.len() {
        let Some((t, [_, wb, wc])) = over[v] else {
            continue;
        };
        let tri = triangles[t];
        let [a, b, c] = tri.map(|i| positions[i as usize]);
        let n = (b - a).cross(c - a).normalize_or_zero();
        let q = a + (b - a) * wb + (c - a) * wc;
        let apart = n.dot(positions[v] - q);
        // Next to a fold line the two layers meet: no contact where they start nearer than the
        // contact keeps.
        if apart.abs() < KEEP * gap {
            continue;
        }
        contacts.push(LayerContact {
            vertex: v as u32,
            triangle: tri,
            weights: [wb as f32, wc as f32],
            offset: (apart.signum() * KEEP * gap * 1.0e-3) as f32,
        });
    }
    FoldedShape {
        positions,
        depth,
        contacts,
    }
}
