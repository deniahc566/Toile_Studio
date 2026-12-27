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
//! **Layers.** Two layers that a flat fold lays on each other are held apart by contacts, a vertex
//! of one against a triangle of the other (both ways) ([`LayerContact`]): the pairs are known from
//! the pattern ([`folded_shape`]), so no search runs and the cloth collision can stay off. A
//! contact pushes apart with the body's stiffness and, the layers being pressed, pulls together
//! very softly ([`HOLD`]). Its force is the whole gradient of its energy, also the turn of the
//! triangle's plane ([`contact_slopes`]): without it a mesh of 7 mm pumped itself apart.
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

/// The room between the layers of folds that stack (pleats), mm: the start shape puts them this
/// far apart and the contacts keep 60 % of it.
pub const LAYER_GAP: f64 = 2.0;
/// The same where one layer only lies on another (a turned edge, a lapel). With [`LAYER_GAP`]
/// there, the two layers, meshed apart, show through each other where a hem curves round the
/// hips; with this gap, stacked pleats open by 11° more.
pub const TURNED_GAP: f64 = 4.0;

/// A layer contact acts only while the vertex is within this far of its point on the triangle,
/// sideways (m): farther, the layers do not lie on each other, and the triangle's plane would
/// push from beside (a flap that swings onto its base from flat blew up).
pub const SLIDE: f32 = 0.015;

/// The same for a contact of a free edge of a piece that lies on another (v2 ticket 41): a
/// vertex on the outline and in no seam, which only this contact holds on its side. The free end
/// of a neck facing slid 30 mm over the shoulder while the garment wrapped, was let go, and came
/// to rest outside. A small triangle lets it be farther beside as well ([`AREA_BETWEEN`] times
/// the area).
pub const SLIDE_BETWEEN: f32 = 0.025;
pub const AREA_BETWEEN: f32 = 3.0;
/// The mark of such a contact, added to its first weight (which is at most 1).
pub const BETWEEN: f32 = 2.0;

/// The weights of the triangle's second and third corner of a layer contact.
fn weights(hinge: &Hinge) -> [f32; 2] {
    let first = if hinge.w[0] >= BETWEEN - 0.5 {
        hinge.w[0] - BETWEEN
    } else {
        hinge.w[0]
    };
    [first, hinge.w[1]]
}

/// Layers that a flat fold pressed stay together: a contact whose vertex is farther than its
/// least distance from the triangle pulls it back with this share of the contact's stiffness.
pub const HOLD: f32 = 5.0e-5;

/// Beyond this far from the least distance the pull stops growing (m): at most 15 Pa between the
/// layers, several times the weight of a fabric and far less than a seam.
pub const HOLD_REACH: f32 = 0.003;

/// The layers of a pressed pleat hold each other more than other folds ([`HOLD`]): the seams
/// that pull the skirt round the body drag a knife pleat open, and its flap then stands off the
/// hips. A second contact from the other side does this, with this share of the contact's
/// stiffness, from this far beyond the vertex (m).
pub const PRESSED_HOLD: f32 = 1.0e-2;
pub const PRESSED_HOLD_REACH: f32 = 0.0015;

/// The default strength of a crease, N (N·m of torque per metre of line and per radian).
pub const STRENGTH: f32 = 0.05;

/// The fold angle of a pressed pleat's folds, degrees: flat, short of the wrap at 180°.
pub const PLEAT_ANGLE: f64 = 178.0;

/// The strength of a pressed pleat's fold line, N: a pressed crease holds against the cloth that
/// wants to fall open.
pub const PLEAT_STRENGTH: f32 = 0.7;

/// The layers of a pressed pleat are drawn this far apart, mm: the solver holds them only at
/// their vertices, so an under layer comes through the one over it between them. Each vertex is
/// drawn out by the number of layers under it; the drape itself is the solver's.
pub const DRAWN_GAP: f64 = 3.0;

/// A pressed pleat's layers end at the hem a little above or below each other: a vertex on the
/// outline this near to a layer's edge counts as over or under it, mm. Without it the layer under
/// came through at the hem.
pub const EDGE_REACH: f64 = 5.0;

const HALF_PI: f32 = std::f32::consts::FRAC_PI_2;
const PI: f32 = std::f32::consts::PI;
const TAU: f32 = std::f32::consts::TAU;
const PI_64: f64 = std::f64::consts::PI;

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

/// A layer contact whose vertex is over its triangle.
struct Depth {
    /// The unit normal of the triangle toward the vertex's side.
    normal: Vec3,
    /// What is left to the least distance, m (negative: farther).
    depth: f32,
    /// The vertex from its point on the triangle, the part along the plane.
    beside: Vec3,
    /// The length of the triangle's normal before it was made a unit one (twice its area).
    area: f32,
}

/// The contact of the triangle `x[1..4]` and the vertex `x[0]`, or `None` if the vertex is not
/// over its point ([`SLIDE`]).
fn contact_depth(hinge: &Hinge, x: [Vec3; 4]) -> Option<Depth> {
    let n = cross3(x[2] - x[1], x[3] - x[1]);
    let area = n.dot(n).sqrt();
    if area.is_nan() || area <= 1.0e-12 {
        return None;
    }
    let n = n * (1.0 / area);
    let [wb, wc] = weights(hinge);
    let q = x[1] + (x[2] - x[1]) * wb + (x[3] - x[1]) * wc;
    let side = if hinge.w[2] < 0.0 { -1.0 } else { 1.0 };
    let apart = x[0] - q;
    let along = n.dot(apart);
    let beside = apart - n * along;
    // Also not farther beside than the triangle is wide (`area` is twice its area): the slopes of
    // its turn stay near 1, on a fine mesh and on a crumpled triangle.
    let (slide, wide) = if hinge.w[0] >= BETWEEN - 0.5 {
        (SLIDE_BETWEEN, AREA_BETWEEN)
    } else {
        (SLIDE, 1.0)
    };
    if beside.dot(beside) > (slide * slide).min(area * wide) {
        return None;
    }
    let depth = hinge.w[2].abs() - along * side;
    if depth.is_nan() {
        return None;
    }
    Some(Depth {
        normal: n * side,
        depth,
        beside,
        area,
    })
}

/// The stiffness of a contact at this depth (N/m), how far its force grows (m) and the depth
/// within that: the push of the contact, or the pull of pressed layers ([`HOLD`]).
fn contact_law(hinge: &Hinge, depth: f32) -> (f32, f32, f32) {
    let (k, reach) = if depth > 0.0 {
        (-hinge.w[3], 2.0 * hinge.w[2].abs())
    } else {
        (-hinge.w[3] * HOLD, HOLD_REACH)
    };
    (k, reach, depth.clamp(-reach, reach))
}

/// How the vertex's distance from the triangle grows with each of the four: the whole derivative,
/// also how a corner turns the triangle's plane. Without that turn the force is not the gradient of
/// the energy where the vertex is not over its point, and a mesh of 7 mm pumped itself apart.
fn contact_slopes(hinge: &Hinge, x: [Vec3; 4], c: &Depth) -> [Vec3; 4] {
    // A corner turns the plane by the opposite edge crossed with `beside`; to the vertex's side.
    let side = if hinge.w[2] < 0.0 { -1.0 } else { 1.0 };
    let t = c.beside * (side / c.area);
    let [wb, wc] = weights(hinge);
    let weight = [1.0 - wb - wc, wb, wc];
    [
        c.normal,
        cross3(x[2] - x[3], t) - c.normal * weight[0],
        cross3(x[3] - x[1], t) - c.normal * weight[1],
        cross3(x[1] - x[2], t) - c.normal * weight[2],
    ]
}

/// The energy of a crease or a layer contact, J.
pub fn energy(hinge: &Hinge, x: [Vec3; 4]) -> f32 {
    let (k, error, reach) = if hinge.w[2] == 0.0 {
        (hinge.w[1], crease_error(hinge, x).abs(), REACH)
    } else {
        let Some(c) = contact_depth(hinge, x) else {
            return 0.0;
        };
        let (k, reach, _) = contact_law(hinge, c.depth);
        (k, c.depth.abs(), reach)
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
        let Some(c) = contact_depth(hinge, x) else {
            return (Vec3::ZERO, Mat3::ZERO);
        };
        let (k, _, depth) = contact_law(hinge, c.depth);
        let slopes = contact_slopes(hinge, x, &c);
        let sizes = slopes.map(|g| g.dot(g).sqrt());
        let i = corner.min(3) as usize;
        if sizes[i] <= 0.0 {
            return (Vec3::ZERO, Mat3::ZERO);
        }
        let g = slopes[i];
        let gradient = g * -(k * depth);
        // Not the Gauss–Newton `k g gᵀ` but that times the sum of the four slopes' sizes over this
        // one's (2 over the weight where the vertex is over its point): it bounds the block of
        // the whole contact, and no corner steps more than half the depth (with `k g gᵀ` a corner
        // of weight 1/30 stepped 16 times the depth, and a silk strip blew up).
        let sum = sizes[0] + sizes[1] + sizes[2] + sizes[3];
        return (gradient, outer(g, g * (k * sum / sizes[i])));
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
    /// The mesh edges between two halves of a turned line, creased as the line is. They are no
    /// lines of their own to draw: the halves already tell the two sides apart there.
    pub bridges: Vec<Crease>,
    pub contacts: Vec<(usize, LayerContact)>,
    /// Per piece that has layers to show: how far each of its mesh vertices is drawn out from
    /// where the solver has it, m ([`DRAWN_GAP`]).
    pub lifts: Vec<(usize, Vec<Vec3>)>,
    /// The contacts between pieces that lie on each other (v2 ticket 26, [`crate::lie`]).
    pub between: Vec<crate::lie::Between>,
    /// Vertices (piece, mesh vertex) that rest this much farther from the body, m: they lie on
    /// another piece.
    pub lifted: Vec<(usize, u32, f32)>,
    /// The creases along seams with a fold angle (v2 ticket 25, [`crate::lie`]).
    pub turns: Vec<SeamCrease>,
    /// Where the vertices (piece, mesh vertex) of a turned part lie once it is turned, mm in the
    /// pattern: mirrored over its fold ([`crate::ClothSetup::lies`]).
    pub lies: Vec<(usize, u32, [f32; 2])>,
}

/// A crease across a seam: on the edge `edge` of one piece of the cloth, with the vertex beside it
/// in that piece and the one beside the sewn edge in the other piece. Pieces are indices into the
/// pieces of the cloth, vertices mesh vertices of their piece.
#[derive(Debug, Clone, PartialEq)]
pub struct SeamCrease {
    pub base: usize,
    /// The edge and the vertex opposite it, `(edge[0], edge[1], beside)` counterclockwise seen
    /// from the right side of the base.
    pub edge: [u32; 2],
    pub beside: u32,
    pub turned: usize,
    pub across: u32,
    /// Radians, positive toward the base's right side.
    pub angle: f32,
    pub strength: f32,
}

/// A vertex of a layer and a triangle of the layer next to it (mesh vertex indices).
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
    /// The share of the contact's stiffness (1: a contact as any other).
    pub strength: f32,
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
    /// The layer of each vertex among the flat folds: 0 the part with the base, one more for
    /// each layer over it toward the right side, one less under it (a half more or less on a
    /// flat fold line).
    pub level: Vec<f64>,
    /// The layer contacts that hold the flat folds apart.
    pub contacts: Vec<LayerContact>,
    /// Per vertex: how many layers lie under it where it is, seen from the right side, and how
    /// many over it (0 everywhere without a flat fold).
    pub stack: Vec<[f64; 2]>,
}

/// The distance to a fold line within which a vertex is on it, mm.
const ON_LINE: f64 = 0.01;
/// From this fold angle (radians) a fold lays its layers flat on each other: the start shape
/// turns it half a turn and gives the layers their order by their levels.
pub const FLAT: f64 = 3.0;
/// The share of the layers' gap that the contacts keep.
const KEEP: f64 = 0.6;

/// A fold line in x right, y up: a point, the unit direction, the unit normal away from the base
/// and the fold angle.
struct Turn {
    a: DVec2,
    d: DVec2,
    m: DVec2,
    angle: f64,
}

impl Turn {
    fn new(line: &FoldLine, base: DVec2) -> Turn {
        let (a, b) = (up(line.a), up(line.b));
        let d = (b - a).normalize_or_zero();
        let mut m = DVec2::new(-d.y, d.x);
        if m.dot(base - a) > 0.0 {
            m = -m;
        }
        Turn {
            a,
            d,
            m,
            angle: line.angle,
        }
    }

    /// How far `p` of the pattern is beyond the line, mm (negative: on the base's side).
    fn beyond(&self, p: DVec2) -> f64 {
        (p - self.a).dot(self.m)
    }

    fn is_flat(&self) -> bool {
        self.angle.abs() > FLAT
    }

    /// Turns `q` round the line by `angle`, what is beyond the line toward +z.
    fn turn(&self, q: DVec3, angle: f64) -> DVec3 {
        let axis = (self.a + self.d * (q.truncate() - self.a).dot(self.d)).extend(0.0);
        let r = q - axis;
        let u = r.truncate().dot(self.m);
        let along = r.truncate().dot(self.d);
        let (sin, cos) = angle.sin_cos();
        let (u2, z2) = (u * cos - r.z * sin, u * sin + r.z * cos);
        axis + (self.d * along + self.m * u2).extend(z2)
    }
}

/// The pattern's point (y down) with y up.
fn up(p: DVec2) -> DVec2 {
    DVec2::new(p.x, -p.y)
}

/// The start shape of a piece folded at `lines`, by geometry: the part of the piece that has
/// `base` (mm) stays, and each line turns what is beyond it (seen from `base`) by its angle.
/// The lines go across the piece and do not cross each other in it; a line farther from the base
/// comes after a nearer one. A flat fold turns half a turn, and the layers that such folds lay on
/// each other start `gap` mm apart in their order ([`FoldedShape::level`]): a part of the piece is
/// flat at one level from fold line to fold line, so that no layer starts through another one.
///
/// `points` are the mesh vertices in the pattern (mm, y down), `triangles` the mesh's.
pub fn folded_shape(
    points: &[DVec2],
    triangles: &[[u32; 3]],
    lines: &[FoldLine],
    base: DVec2,
    gap: f64,
    reach: f64,
) -> FoldedShape {
    let turns: Vec<Turn> = lines.iter().map(|l| Turn::new(l, up(base))).collect();
    // The rigid map of the part of the piece that holds `at` (not on a line), applied to `q`:
    // the turns of the lines beyond which `at` is, the farthest first.
    let fold = |mut q: DVec3, at: DVec2| {
        for line in turns.iter().rev() {
            let side = line.beyond(at);
            let angle = if line.is_flat() {
                PI_64.copysign(line.angle)
            } else {
                line.angle
            };
            if side > ON_LINE {
                q = line.turn(q, angle);
            } else if side > -ON_LINE {
                q = line.turn(q, 0.5 * angle);
            }
        }
        q
    };
    // The level of the part that holds `at`, and its way up (the base's z through the folds that
    // are not flat). A fold toward the right side puts what is beyond it over its neighbour;
    // each later turn is in the frame of the earlier ones (a turned frame looks down, so its
    // "over" is under).
    let layer = |at: DVec2| {
        let (mut level, mut over) = (0.0, DVec3::Z);
        for line in turns.iter().rev() {
            if line.beyond(at) <= ON_LINE {
                continue;
            }
            if line.is_flat() {
                level = line.angle.signum() - level;
            } else {
                over = line.turn(over + line.a.extend(0.0), line.angle) - line.a.extend(0.0);
            }
        }
        (level, over)
    };
    let mut level = vec![0.0; points.len()];
    let positions: Vec<DVec3> = points
        .iter()
        .enumerate()
        .map(|(v, &p)| {
            let p = up(p);
            let q = fold(p.extend(0.0), p);
            // A vertex on a fold line is half way between the two parts.
            let (mut lift, mut sides) = (DVec3::ZERO, 0.0);
            let on = turns.iter().find(|l| l.beyond(p).abs() <= ON_LINE);
            for at in match on {
                Some(line) => vec![p + line.m * 2.0 * ON_LINE, p - line.m * 2.0 * ON_LINE],
                None => vec![p],
            } {
                let (l, over) = layer(at);
                level[v] += l;
                lift += over * (l * gap);
                sides += 1.0;
            }
            level[v] /= sides;
            q + lift / sides
        })
        .collect();
    if !turns.iter().any(Turn::is_flat) {
        return FoldedShape {
            positions,
            level,
            contacts: Vec::new(),
            stack: vec![[0.0; 2]; points.len()],
        };
    }

    // For each vertex off the flat fold lines: the nearest triangle over it in the folded plane.
    let centres: Vec<DVec2> = triangles
        .iter()
        .map(|t| t.iter().map(|&v| up(points[v as usize])).sum::<DVec2>() / 3.0)
        .collect();
    let levels: Vec<f64> = centres.iter().map(|&c| layer(c).0).collect();
    let planes: Vec<[DVec2; 3]> = triangles
        .iter()
        .zip(&centres)
        .map(|(t, &c)| t.map(|v| fold(up(points[v as usize]).extend(0.0), c).truncate()))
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
    // The sides of the outline: those of one triangle only.
    let mut sides = std::collections::BTreeMap::new();
    for t in triangles {
        for i in 0..3 {
            let [a, b] = [t[i], t[(i + 1) % 3]];
            *sides.entry((a.min(b), a.max(b))).or_insert(0) += 1;
        }
    }
    let on_outline = |a: u32, b: u32| sides[&(a.min(b), a.max(b))] == 1;
    let mut outline = vec![false; points.len()];
    for (&(a, b), &count) in &sides {
        if count == 1 {
            (outline[a as usize], outline[b as usize]) = (true, true);
        }
    }
    // The closest point to `p` on the outline sides of triangle `t`, and how far it is. Only
    // those: a layer ends there, and at a fold line it goes on in the next one.
    let past = |p: DVec2, t: usize| -> (f64, [f64; 3]) {
        (0..3)
            .filter(|&i| on_outline(triangles[t][i], triangles[t][(i + 1) % 3]))
            .filter_map(|i| {
                let j = (i + 1) % 3;
                let [a, b] = [planes[t][i], planes[t][j]];
                let u = (p - a).dot(b - a) / (b - a).length_squared();
                // Beside the side, not past its end.
                if !(-1.0e-6..=1.0 + 1.0e-6).contains(&u) {
                    return None;
                }
                let mut weights = [0.0; 3];
                (weights[i], weights[j]) = (1.0 - u, u);
                Some((p.distance(a.lerp(b, u)), weights))
            })
            .fold((f64::MAX, [0.0; 3]), |best, side| {
                if side.0 < best.0 { side } else { best }
            })
    };
    let mut contacts = Vec::new();
    let mut stack = vec![[0.0; 2]; points.len()];
    let mut on_line = vec![false; points.len()];
    for (v, &p) in points.iter().enumerate() {
        if turns
            .iter()
            .any(|l| l.is_flat() && l.beyond(up(p)).abs() <= ON_LINE)
        {
            on_line[v] = true;
            continue;
        }
        // The nearest layer over the vertex and the nearest under it: with the one alone, a
        // vertex of the other layer between its points went through.
        let at = positions[v].truncate();
        let reach = if outline[v] { reach } else { 0.0 };
        for side in [1.0, -1.0] {
            // The levels of this side that have cloth here, each with its nearest triangle:
            // how far past its edge the vertex is (0: over it), the triangle and the weights.
            let mut layers: Vec<(f64, f64, usize, [f64; 3])> = Vec::new();
            for t in 0..triangles.len() {
                let over = (levels[t] - level[v]) * side;
                if over <= 0.0 || triangles[t].contains(&(v as u32)) {
                    continue;
                }
                let known = layers.iter().position(|l| l.0 == over);
                if known.is_some_and(|k| layers[k].1 == 0.0) {
                    continue;
                }
                let found = match covers(at, t) {
                    Some(weights) => (0.0, weights),
                    None if reach > 0.0 => past(at, t),
                    None => continue,
                };
                if found.0 > reach {
                    continue;
                }
                match known {
                    None => layers.push((over, found.0, t, found.1)),
                    Some(k) if found.0 < layers[k].1 => layers[k] = (over, found.0, t, found.1),
                    Some(_) => {}
                }
            }
            let nearest = layers
                .iter()
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|&(over, _, t, weights)| (over, t, weights));
            stack[v][usize::from(side > 0.0)] = layers.len() as f64;
            let Some((_, t, [_, wb, wc])) = nearest else {
                continue;
            };
            let tri = triangles[t];
            let [a, b, c] = tri.map(|i| positions[i as usize]);
            let n = (b - a).cross(c - a).normalize_or_zero();
            let q = a + (b - a) * wb + (c - a) * wc;
            let apart = n.dot(positions[v] - q);
            // Next to a fold line the two layers meet: no contact where they start nearer than
            // the contact keeps.
            if apart.abs() < KEEP * gap {
                continue;
            }
            contacts.push(LayerContact {
                strength: 1.0,
                vertex: v as u32,
                triangle: tri,
                weights: [wb as f32, wc as f32],
                offset: (apart.signum() * KEEP * gap * 1.0e-3) as f32,
            });
        }
    }
    // A vertex on a fold line joins two layers: between its neighbours' places.
    let mut around = vec![([0.0; 2], 0.0); points.len()];
    for t in triangles {
        for &a in t {
            for &b in t {
                let (a, b) = (a as usize, b as usize);
                if on_line[a] && !on_line[b] {
                    around[a].0 = [around[a].0[0] + stack[b][0], around[a].0[1] + stack[b][1]];
                    around[a].1 += 1.0;
                }
            }
        }
    }
    for (v, (sum, count)) in around.into_iter().enumerate() {
        if count > 0.0 {
            stack[v] = sum.map(|s| s / count);
        }
    }
    FoldedShape {
        positions,
        level,
        contacts,
        stack,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The force of each corner against the energy a little to each side of it.
    fn gradient_holds(hinge: &Hinge, x: [Vec3; 4], tolerance: f32) {
        assert!(energy(hinge, x) > 0.0, "the element does nothing here");
        let step = 2.0e-5;
        for corner in 0..4u32 {
            let (gradient, _) = force(hinge, corner, x);
            let mut numeric = Vec3::ZERO;
            for axis in 0..3 {
                let mut moved = [x, x];
                moved[0][corner as usize][axis] += step;
                moved[1][corner as usize][axis] -= step;
                numeric[axis] = (energy(hinge, moved[0]) - energy(hinge, moved[1])) / (2.0 * step);
            }
            assert!(
                gradient.distance(numeric) <= tolerance * numeric.length().max(1.0e-3),
                "corner {corner}: the force {gradient}, the energy {numeric}"
            );
        }
    }

    #[test]
    fn the_force_of_a_layer_contact_is_the_gradient_of_its_energy() {
        let contact = Hinge {
            v: [0, 1, 2, 3],
            w: [0.3, 0.3, 0.0012, -1000.0],
        };
        // A tilted triangle of 10 mm, and the vertex 4 mm beside its point: what turns the
        // plane is a large part of the force there.
        let [a, b, c] = [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.01, 0.0, 0.001),
            Vec3::new(0.002, 0.009, -0.001),
        ];
        let n = (b - a).cross(c - a).normalize();
        let point = a + (b - a) * 0.3 + (c - a) * 0.3 + (b - a).normalize() * 0.004;
        // Nearer than the least distance (it pushes), and farther (the pressed layers hold).
        for height in [0.0005f32, 0.0025] {
            gradient_holds(&contact, [point + n * height, a, b, c], 0.02);
        }
        // Too far beside: nothing.
        let far = point + (b - a).normalize() * 0.02;
        assert_eq!(energy(&contact, [far, a, b, c]), 0.0);
    }

    #[test]
    fn the_contact_of_a_free_edge_acts_farther_beside_its_point() {
        // A triangle of 30 mm, so that the slide is what ends the contact, not its area.
        let [a, b, c] = [
            Vec3::ZERO,
            Vec3::new(0.03, 0.0, 0.0),
            Vec3::new(0.0, 0.03, 0.0),
        ];
        let layer = Hinge {
            v: [0, 1, 2, 3],
            w: [0.3, 0.3, 0.0012, -1000.0],
        };
        let free = Hinge {
            w: [layer.w[0] + BETWEEN, layer.w[1], layer.w[2], layer.w[3]],
            ..layer
        };
        let at = |beside: f32| {
            let q = a + (b - a) * 0.3 + (c - a) * 0.3;
            [q + Vec3::new(beside, 0.0, 0.0005), a, b, c]
        };
        assert!(energy(&layer, at(0.014)) > 0.0);
        assert_eq!(energy(&layer, at(0.02)), 0.0);
        // The mark is not part of the weight: the same force at the same place.
        assert_eq!(force(&free, 0, at(0.014)).0, force(&layer, 0, at(0.014)).0);
        gradient_holds(&free, at(0.02), 0.02);
        assert_eq!(energy(&free, at(0.026)), 0.0);
    }

    #[test]
    fn the_force_of_a_crease_is_the_gradient_of_its_energy() {
        let x = [
            Vec3::ZERO,
            Vec3::new(0.01, 0.0, 0.0),
            Vec3::new(0.004, 0.008, 0.002),
            Vec3::new(0.006, -0.007, 0.003),
        ];
        for degrees in [90.0f32, -45.0, 180.0] {
            gradient_holds(&crease([0, 1, 2, 3], degrees.to_radians(), 5.0e-4), x, 0.02);
        }
    }

    /// Folds that lean (the pleats of a waist line that dips) lay the hem of one layer a little
    /// above or below the next one's. A vertex on the outline still counts the layers that end
    /// just short of it, so that it is drawn as far out as the cloth beside it (v2 ticket 24).
    #[test]
    fn a_vertex_on_the_outline_counts_a_layer_that_ends_just_short_of_it() {
        // Rows 5 mm inside each hem.
        let (wide, rows) = (32usize, [0.0, 5.0, 20.0, 35.0, 40.0]);
        let (high, step) = (rows.len() - 1, 5.0);
        let points: Vec<DVec2> = rows
            .iter()
            .flat_map(|&y| (0..=wide).map(move |i| DVec2::new(i as f64 * step, y)))
            .collect();
        let at = |i: usize, j: usize| (j * (wide + 1) + i) as u32;
        let triangles: Vec<[u32; 3]> = (0..high)
            .flat_map(|j| {
                (0..wide).flat_map(move |i| {
                    [
                        [at(i, j), at(i + 1, j + 1), at(i + 1, j)],
                        [at(i, j), at(i, j + 1), at(i + 1, j + 1)],
                    ]
                })
            })
            .collect();
        // Two folds of a knife pleat, both leaning 1 mm over the height of the piece.
        let lines = [(63.0, -180.0f64), (93.0, 180.0)].map(|(x, degrees)| FoldLine {
            a: DVec2::new(x, 0.0),
            b: DVec2::new(x + 1.0, 40.0),
            angle: degrees.to_radians(),
        });
        // Where the stack of an outline vertex differs from the vertex a row inside it, away
        // from the corners where a layer turns at a fold (x from 40 to 125 mm).
        let differs = |reach: f64| {
            let shape = folded_shape(&points, &triangles, &lines, DVec2::ZERO, 2.0, reach);
            [(0, 1), (high, high - 1)]
                .into_iter()
                .flat_map(|(hem, inside)| (8..=25).map(move |i| (at(i, hem), at(i, inside))))
                .filter(|&(a, b)| shape.stack[a as usize] != shape.stack[b as usize])
                .count()
        };
        assert!(differs(0.0) > 10, "the hems end at the same height");
        assert_eq!(differs(EDGE_REACH), 0);
    }

    /// Two knife pleats of three layers each: every part of the piece is flat at its level, and
    /// each vertex under or over another layer has a contact toward it.
    #[test]
    fn the_start_shape_of_knife_folds_has_each_layer_at_its_level() {
        let (wide, high) = (20usize, 2usize);
        let step = 10.0;
        let points: Vec<DVec2> = (0..=high)
            .flat_map(|j| (0..=wide).map(move |i| DVec2::new(i as f64 * step, j as f64 * step)))
            .collect();
        let at = |i: usize, j: usize| (j * (wide + 1) + i) as u32;
        let triangles: Vec<[u32; 3]> = (0..high)
            .flat_map(|j| {
                (0..wide).flat_map(move |i| {
                    [
                        [at(i, j), at(i + 1, j + 1), at(i + 1, j)],
                        [at(i, j), at(i, j + 1), at(i + 1, j + 1)],
                    ]
                })
            })
            .collect();
        let line = |x: f64, degrees: f64| FoldLine {
            a: DVec2::new(x, 0.0),
            b: DVec2::new(x, high as f64 * step),
            angle: degrees.to_radians(),
        };
        let lines = [
            line(50.0, -180.0),
            line(80.0, 180.0),
            line(130.0, -180.0),
            line(160.0, 180.0),
        ];
        let shape = folded_shape(&points, &triangles, &lines, DVec2::new(0.0, 0.0), 2.0, 0.0);
        for (v, p) in shape.positions.iter().enumerate() {
            let x = points[v].x;
            assert!(
                (p.z - 2.0 * shape.level[v]).abs() < 1.0e-9,
                "vertex {v} at {p}"
            );
            let level = match x as u32 {
                0..50 => 0.0,
                50 => -0.5,
                51..80 => -1.0,
                80 => -1.5,
                81..130 => -2.0,
                130 => -2.5,
                131..160 => -3.0,
                160 => -3.5,
                _ => -4.0,
            };
            assert_eq!(shape.level[v], level, "at {x} mm");
        }
        // The first pleat: 50..80 lies from 50 back to 20, and 80.. goes on from 20.
        assert!((shape.positions[at(7, 0) as usize].x - 30.0).abs() < 1.0e-9);
        assert!((shape.positions[at(10, 0) as usize].x - 40.0).abs() < 1.0e-9);
        // Contacts both ways, each at the side it starts on.
        let over = |c: &LayerContact| {
            shape.level[c.triangle[0] as usize]
                + shape.level[c.triangle[1] as usize]
                + shape.level[c.triangle[2] as usize]
                > 3.0 * shape.level[c.vertex as usize]
        };
        assert!(shape.contacts.iter().any(over));
        assert!(shape.contacts.iter().any(|c| !over(c)));
    }
}
