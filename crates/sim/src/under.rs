//! A garment worn under another one (v2 ticket 34). The inner garment is draped alone and then
//! held still. The outer garment drapes on the body **and** the inner garment: [`over`] adds the
//! space under the inner garment to the body's distance field, so the solver and the shader are
//! the same as for one garment, and so is the time of a frame.
//!
//! - **What is under it.** A node of the field is under the inner garment where the nearest point
//!   of its cloth has the node on the body's side. Past a free edge (a hem, a neckline) the node is
//!   outside, so the outer garment goes to the body below a short top. The outer garment rests
//!   [`Contact::radius`] of the inner cloth farther out than its own contact distance.
//! - **Pressed** ([`press`]). A loose inner garment would hold a fitted one off the body and pull
//!   its seams open. So, before the outer garment drapes, the inner one is pressed to the body
//!   where the outer one covers it (between its hem and its top, inside its width), and a little
//!   above its top edge: a shirt goes into a skirt's waistband as when it is tucked in. The other
//!   order of the outfit wears the shirt over the skirt.
//! - **What is hidden** ([`cover`]). The flat triangles of two layers can cross each other, so the
//!   drawing leaves out the inner triangles that are well under the outer garment, and draws the
//!   rest of the covered ones below it. Nothing of this moves the cloth of the solver.

use std::collections::{HashMap, HashSet};

use glam::{DVec3, Vec2, Vec3};
use toile_engine::PieceId;

use crate::body::{Body, f16_bits, f32_from_f16};
use crate::collide::nearest_on_triangle;
use crate::setup::{ClothSetup, Contact};

/// A node farther than this from the inner cloth keeps the body's value, m: the outer garment
/// does not get deeper than that.
const BAND: f32 = 0.04;
/// Without contacts (a test's surface), a vertex's side of a contact, m.
const RADIUS: f32 = 0.0013;
/// Cloth folded back at the body: this near the body, m; its other layer this near it, m, and
/// that near in the pattern, mm.
const FOLD_ON_BODY: f32 = 0.01;
const FOLD_GAP: f32 = 0.008;
const FOLD_REACH: f32 = 40.0;
/// The inner cloth is drawn at least this far under the outer one, m.
pub const DRAWN_UNDER: f32 = 0.003;
/// How far out from the inner cloth the outer one is looked for, m, and how far in (the outer
/// cloth came through).
const COVER_OUT: f32 = 0.08;
const COVER_IN: f32 = 0.02;
/// An inner vertex is left out of the drawing if every vertex within this many edges of it is
/// covered too: about 4 cm from an opening of the outer garment at 2 cm edges.
const COVER_RINGS: usize = 2;
/// An inner vertex under outer cloth that stands this far off stays in the drawing, m: the two
/// cannot cross there, and one can see in under an opening that stands off the body (the
/// armhole of a waistcoat at the shoulder, v2 ticket 35).
const STANDS_OFF: f32 = 0.012;
/// Where the outer garment covers the inner one, its cloth lies at most this much farther from
/// the body than a garment alone would, m.
const PRESSED: f32 = 0.002;
/// The inner garment is pressed up to this far above the outer one's top edge, m, and is as it
/// draped [`PRESS_BLEND`] higher. At the outer hem it is as it draped too, so no step shows below.
const PRESS_UP: f32 = 0.02;
const PRESS_BLEND: f32 = 0.06;
/// The height of the bands in which the outer garment's width is taken, m.
const BAND_HEIGHT: f32 = 0.05;

/// The unit normal of each vertex of the pieces of `setup` that `counted` takes, away from the
/// body (zero for the others). A piece's triangles all turn one way; the body says which.
fn outward(
    body: &Body,
    setup: &ClothSetup,
    positions: &[Vec3],
    counted: &impl Fn(PieceId) -> bool,
) -> (Vec<Vec3>, Vec<[u32; 3]>) {
    let mut normals = vec![Vec3::ZERO; positions.len()];
    let mut triangles = Vec::new();
    for piece in setup.pieces.iter().filter(|p| counted(p.piece)) {
        let range = piece.triangles.start as usize..piece.triangles.end as usize;
        let list: Vec<[u32; 3]> = setup.triangles[range]
            .iter()
            .map(|t| [t.v[0], t.v[1], t.v[2]])
            .collect();
        let mut side = 0.0;
        for t in &list {
            let [a, b, c] = t.map(|v| positions[v as usize]);
            let away = body.sample((a + b + c) / 3.0).truncate();
            side += (b - a).cross(c - a).dot(away.normalize_or_zero());
        }
        for t in list {
            let t = if side < 0.0 { [t[0], t[2], t[1]] } else { t };
            let [a, b, c] = t.map(|v| positions[v as usize]);
            let n = (b - a).cross(c - a);
            for v in t {
                normals[v as usize] += n;
            }
            triangles.push(t);
        }
    }
    for n in &mut normals {
        *n = n.normalize_or_zero();
    }
    (normals, triangles)
}

/// The body with the garment of `setup` at `positions` on it: the field that a garment over it
/// drapes on. `counted`: the pieces that the outer garment touches (not a lining inside).
pub fn over(
    body: &Body,
    setup: &ClothSetup,
    positions: &[Vec3],
    counted: impl Fn(PieceId) -> bool,
) -> Body {
    let (_, triangles) = outward(body, setup, positions, &counted);
    let sewn: HashSet<u32> = setup
        .springs
        .iter()
        .flat_map(|s| s.slots().iter().copied())
        .collect();
    // The free edges: of one triangle, and not sewn.
    let key = |a: u32, b: u32| (a.min(b), a.max(b));
    let mut uses: HashMap<(u32, u32), u32> = HashMap::new();
    for &[a, b, c] in &triangles {
        for e in [key(a, b), key(b, c), key(c, a)] {
            *uses.entry(e).or_default() += 1;
        }
    }
    let free: HashSet<(u32, u32)> = uses
        .into_iter()
        .filter(|&((a, b), n)| n == 1 && !(sewn.contains(&a) && sewn.contains(&b)))
        .map(|(e, _)| e)
        .collect();
    let corners: HashSet<u32> = free.iter().flat_map(|&(a, b)| [a, b]).collect();

    let [nx, ny, nz] = body.size.map(|n| n as usize);
    // Per node: the distance squared to the nearest point so far, how straight it looks at its
    // triangle (the sign is the side), and the radius there; `f32::MAX`: none.
    let mut near = vec![(f32::MAX, 0.0f32, 0.0f32); nx * ny * nz];
    let size = [nx, ny, nz];
    for &t in &triangles {
        let [a, b, c] = t.map(|v| positions[v as usize]);
        let n = (b - a).cross(c - a).normalize_or_zero();
        if n == Vec3::ZERO {
            continue;
        }
        // Cloth folded back on itself at the body (a hem that turned) faces it: its outer side
        // is still the one away from the body.
        let n = if folded_back(body, setup, positions, &triangles, t, n) {
            -n
        } else {
            n
        };
        let radius = t
            .iter()
            .map(|&v| {
                setup
                    .contacts
                    .get(v as usize)
                    .map_or(RADIUS, |c: &Contact| c.radius)
            })
            .sum::<f32>()
            / 3.0;
        let lo = (a.min(b).min(c) - Vec3::splat(BAND) - body.origin) / body.cell;
        let hi = (a.max(b).max(c) + Vec3::splat(BAND) - body.origin) / body.cell;
        let from = [lo.x, lo.y, lo.z].map(|v| v.ceil().max(0.0) as usize);
        let to: [usize; 3] = std::array::from_fn(|k| {
            let v = [hi.x, hi.y, hi.z][k].floor();
            if v < 0.0 {
                0
            } else {
                (v as usize + 1).min(size[k])
            }
        });
        for k in from[2]..to[2] {
            for j in from[1]..to[1] {
                for i in from[0]..to[0] {
                    let p = body.origin + Vec3::new(i as f32, j as f32, k as f32) * body.cell;
                    // Far from the triangle's plane: no need to look further.
                    let plane = n.dot(p - a);
                    let node = &mut near[(k * ny + j) * nx + i];
                    let limit = node.0.min(BAND * BAND);
                    if plane * plane > limit + 1.0e-8 {
                        continue;
                    }
                    let (_, wb, wc) = nearest_on_triangle(p, a, b, c);
                    let q = a + (b - a) * wb + (c - a) * wc;
                    let d2 = (p - q).length_squared();
                    if d2 > limit + 1.0e-8 {
                        continue;
                    }
                    let wa = 1.0 - wb - wc;
                    let on = |w: f32| w.abs() < 1.0e-5;
                    let edge = match (on(wa), on(wb), on(wc)) {
                        (true, false, false) => free.contains(&key(t[1], t[2])),
                        (false, true, false) => free.contains(&key(t[2], t[0])),
                        (false, false, true) => free.contains(&key(t[0], t[1])),
                        (false, true, true) => corners.contains(&t[0]),
                        (true, false, true) => corners.contains(&t[1]),
                        (true, true, false) => corners.contains(&t[2]),
                        _ => false,
                    };
                    let cos = plane / d2.sqrt().max(1.0e-9);
                    // Past a free edge is outside.
                    let cos = if edge && d2 > 1.0e-8 { cos.abs() } else { cos };
                    // At the same distance (a shared edge) the triangle seen most straight says.
                    let tie = (d2 - node.0).abs() <= 1.0e-8;
                    if (!tie && d2 < node.0) || (tie && cos.abs() > node.1.abs()) {
                        *node = (d2.min(node.0), cos, radius);
                    }
                }
            }
        }
    }
    let mut covered = body.clone();
    for (value, &(d2, cos, radius)) in covered.values.iter_mut().zip(&near) {
        if d2 == f32::MAX {
            continue;
        }
        let d = if cos < 0.0 { -d2.sqrt() } else { d2.sqrt() } - radius;
        if d < f32_from_f16(*value) {
            *value = f16_bits(d);
        }
    }
    covered
}

/// Whether the triangle `t` (normal `n`) lies on the body, faces it, and is a layer of a fold:
/// cloth near it in the pattern lies on it and faces away. Cloth that only faces the part of the
/// body nearest to it (a sleeve's underside beside the trunk) has no such layer.
fn folded_back(
    body: &Body,
    setup: &ClothSetup,
    positions: &[Vec3],
    triangles: &[[u32; 3]],
    t: [u32; 3],
    n: Vec3,
) -> bool {
    let middle = |t: [u32; 3]| t.iter().map(|&v| positions[v as usize]).sum::<Vec3>() / 3.0;
    let cut = |t: [u32; 3]| {
        t.iter()
            .map(|&v| {
                setup
                    .pattern
                    .get(v as usize)
                    .map_or(Vec2::ZERO, |&p| p.into())
            })
            .sum::<Vec2>()
            / 3.0
    };
    let at = middle(t);
    let on = body.sample(at);
    let away = on.truncate().normalize_or_zero();
    if on.w >= FOLD_ON_BODY || n.dot(away) >= -0.5 {
        return false;
    }
    let piece = |v: u32| setup.pieces.iter().position(|p| p.slots.contains(&v));
    let (own, here) = (piece(t[0]), cut(t));
    triangles.iter().any(|&other| {
        if cut(other).distance(here) > FOLD_REACH || piece(other[0]) != own {
            return false;
        }
        let [a, b, c] = other.map(|v| positions[v as usize]);
        if (b - a).cross(c - a).normalize_or_zero().dot(away) <= 0.5 {
            return false;
        }
        let (_, wb, wc) = nearest_on_triangle(at, a, b, c);
        at.distance(a + (b - a) * wb + (c - a) * wc) < FOLD_GAP
    })
}

/// Presses the garment of `setup` at `positions` to the body where `outer` (at its first
/// positions, where its pieces are round the body) covers it: see the module docs.
pub fn press(body: &Body, setup: &ClothSetup, positions: &mut [Vec3], outer: &ClothSetup) {
    let lowest = outer.positions.iter().map(|p| p.y).fold(f32::MAX, f32::min);
    let highest = outer.positions.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    // The half width of the outer garment in each band of height: beside it, a sleeve stays.
    let band = |y: f32| (y / BAND_HEIGHT).floor() as i32;
    let mut half: HashMap<i32, f32> = HashMap::new();
    for p in &outer.positions {
        let h = half.entry(band(p.y)).or_default();
        *h = h.max(p.x.abs());
    }
    for (slot, p) in positions.iter_mut().enumerate() {
        let above = ((highest + PRESS_UP + PRESS_BLEND - p.y) / PRESS_BLEND).clamp(0.0, 1.0);
        let below = ((p.y - lowest) / PRESS_BLEND).clamp(0.0, 1.0);
        let width = half.get(&band(p.y.min(highest))).copied().unwrap_or(0.0);
        let beside = ((width + PRESS_BLEND - p.x.abs()) / PRESS_BLEND).clamp(0.0, 1.0);
        let share = above.min(below).min(beside);
        if share <= 0.0 {
            continue;
        }
        let lie = setup
            .contacts
            .get(slot)
            .map_or(2.0 * RADIUS, |c| c.distance)
            + PRESSED;
        for _ in 0..3 {
            let field = body.sample(*p);
            let away = field.truncate().normalize_or_zero();
            if away == Vec3::ZERO || field.w <= lie || field.w >= 0.5 * crate::body::FAR {
                break;
            }
            *p -= away * ((field.w - lie) * share);
            if share < 1.0 {
                break;
            }
        }
    }
}

/// How an inner garment is drawn under an outer one ([`cover`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Covered {
    /// The positions of its slots as drawn: as given, or below the outer cloth.
    pub positions: Vec<Vec3>,
    /// Which of its triangles (those of `setup.triangles`) are not drawn.
    pub hidden: Vec<bool>,
    /// Which of its slots have the outer cloth over them: a button or a zipper there is not
    /// drawn (it would stand through the outer garment).
    pub covered: Vec<bool>,
}

/// How far from `p` along `n` the nearest of `triangles` is, between `-COVER_IN` and `COVER_OUT`.
fn hit(p: Vec3, n: Vec3, triangles: &[[DVec3; 3]], boxes: &[[Vec3; 2]]) -> Option<f32> {
    let (from, to) = (p - n * COVER_IN, p + n * COVER_OUT);
    let (lo, hi) = (from.min(to), from.max(to));
    let (origin, dir) = (p.as_dvec3(), n.as_dvec3());
    let mut nearest: Option<f64> = None;
    for (t, [min, max]) in triangles.iter().zip(boxes) {
        if min.cmpgt(hi).any() || max.cmplt(lo).any() {
            continue;
        }
        let [a, b, c] = *t;
        let (e1, e2) = (b - a, c - a);
        let h = dir.cross(e2);
        let det = e1.dot(h);
        if det.abs() < 1.0e-12 {
            continue;
        }
        let s = origin - a;
        let u = s.dot(h) / det;
        let q = s.cross(e1);
        let v = dir.dot(q) / det;
        // A little past the edges: a ray through an edge is not lost.
        if u < -1.0e-3 || v < -1.0e-3 || u + v > 1.001 {
            continue;
        }
        let d = e2.dot(q) / det;
        if d < -f64::from(COVER_IN) || d > f64::from(COVER_OUT) {
            continue;
        }
        // The lowest one: a layer of the outer garment that came through is the one to go under.
        if nearest.is_none_or(|x| d < x) {
            nearest = Some(d);
        }
    }
    nearest.map(|d| d as f32)
}

/// How the garment of `setup` at `positions` is drawn under the garment of `outer` at
/// `outer_positions`: see the module docs.
pub fn cover(
    body: &Body,
    setup: &ClothSetup,
    positions: &[Vec3],
    outer: &ClothSetup,
    outer_positions: &[Vec3],
) -> Covered {
    let (normals, _) = outward(body, setup, positions, &|_| true);
    let triangles: Vec<[DVec3; 3]> = outer
        .triangles
        .iter()
        .map(|t| [0, 1, 2].map(|k| outer_positions[t.v[k] as usize].as_dvec3()))
        .collect();
    let boxes: Vec<[Vec3; 2]> = triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|v| v.as_vec3());
            [a.min(b).min(c), a.max(b).max(c)]
        })
        .collect();
    let mut drawn = positions.to_vec();
    let mut covered = vec![false; positions.len()];
    // Covered, with the outer cloth near: the two can cross there.
    let mut near = vec![false; positions.len()];
    for (slot, (&p, &n)) in positions.iter().zip(&normals).enumerate() {
        if n == Vec3::ZERO {
            continue;
        }
        if let Some(d) = hit(p, n, &triangles, &boxes) {
            covered[slot] = true;
            near[slot] = d < STANDS_OFF;
            if d < DRAWN_UNDER {
                drawn[slot] = p + n * (d - DRAWN_UNDER);
            }
        }
    }
    // A vertex with an uncovered one within COVER_RINGS edges stays in the drawing. The two
    // sides of a seam are one place.
    let mut deep = near;
    for _ in 0..COVER_RINGS {
        let mut next = deep.clone();
        for t in &setup.triangles {
            let v = [t.v[0], t.v[1], t.v[2]].map(|v| v as usize);
            if v.iter().any(|&v| !deep[v]) {
                v.iter().for_each(|&v| next[v] = false);
            }
        }
        for spring in &setup.springs {
            if spring.slots().iter().any(|&s| !deep[s as usize]) {
                spring
                    .slots()
                    .iter()
                    .for_each(|&s| next[s as usize] = false);
            }
        }
        deep = next;
    }
    let hidden = setup
        .triangles
        .iter()
        .map(|t| t.v[..3].iter().all(|&v| deep[v as usize]))
        .collect();
    Covered {
        positions: drawn,
        hidden,
        covered,
    }
}

#[cfg(test)]
mod tests;
