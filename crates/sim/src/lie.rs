//! A piece that lies on another one it is sewn to (v2 ticket 26): a patch pocket on a front, a
//! facing inside a neckline. The two must keep their order, also without the cloth collision and
//! near the seam, where they meet. Where one lies on the other is known from the pattern: the
//! sewn points give the turn and the shift that put the upper piece on the lower one. So each
//! vertex of the upper piece gets one contact with the triangle of the lower piece under it, and
//! each vertex of the lower piece under the upper one a contact with the triangle over it: the
//! one-sided layer contacts of [`crate::fold`], with no search while the cloth moves.
//!
//! A piece lies on another one when a seam sews it to a line inside that piece, or when it was
//! traced from that piece, is sewn to it and is placed at another distance (a facing). The upper piece starts on the lower one, [`GAP`] from it.

use glam::{DVec2, Vec3};
use toile_engine::{Engine, SeamOrigin};

use crate::fold::{Folds, LayerContact};
use crate::setup::ClothPiece;
use crate::sew::ClothSeam;

/// The distance the two pieces keep, m.
pub const GAP: f32 = 0.002;

/// The stiffness of these contacts, as a share of the stiffness of a vertex against the body
/// ([`crate::setup::Contact`]). Two sheets are light and both move: at the whole stiffness the
/// garment chattered and never came to rest.
pub const STIFFNESS: f32 = 0.1;

/// From this far from the seam, mm in the pattern, the gap is whole; at the seam, half.
const NEAR_SEAM: f64 = 15.0;

/// The sewn points may miss by this much (root mean square, mm) when the upper piece is turned
/// and shifted onto the lower one: more, and the seam gathers or bends it, so the pattern does not
/// say what is under each point, and it gets no contacts.
const FIT: f64 = 8.0;

/// A contact of a vertex of one piece of the cloth with a triangle of another (indices into the
/// pieces; the contact's vertex and triangle are mesh vertices of their pieces).
#[derive(Debug, Clone, PartialEq)]
pub struct Between {
    pub vertex_piece: usize,
    pub triangle_piece: usize,
    pub contact: LayerContact,
}

/// A rotation and a shift of the pattern plane (mm).
#[derive(Debug, Clone, Copy)]
struct Turn {
    turn: DVec2,
    shift: DVec2,
}

impl Turn {
    /// The best one that takes each `pair.0` to its `pair.1`, and the root mean square of what
    /// is left.
    fn fit(pairs: &[(DVec2, DVec2)]) -> Option<(Turn, f64)> {
        if pairs.len() < 2 {
            return None;
        }
        let n = pairs.len() as f64;
        let from = pairs.iter().map(|p| p.0).sum::<DVec2>() / n;
        let to = pairs.iter().map(|p| p.1).sum::<DVec2>() / n;
        let (mut cos, mut sin) = (0.0, 0.0);
        for &(a, b) in pairs {
            let (a, b) = (a - from, b - to);
            cos += a.dot(b);
            sin += a.perp_dot(b);
        }
        let turn = DVec2::new(cos, sin).try_normalize()?;
        let shift = to - turn.rotate(from);
        let turned = Turn { turn, shift };
        let left = pairs
            .iter()
            .map(|&(a, b)| turned.apply(a).distance_squared(b))
            .sum::<f64>();
        Some((turned, (left / n).sqrt()))
    }

    fn apply(&self, p: DVec2) -> DVec2 {
        self.turn.rotate(p) + self.shift
    }

    fn back(&self, p: DVec2) -> DVec2 {
        DVec2::new(self.turn.x, -self.turn.y).rotate(p - self.shift)
    }
}

fn pattern(piece: &ClothPiece<'_>, v: u32) -> DVec2 {
    let p = piece.mesh.positions[v as usize];
    DVec2::new(p.x, p.y)
}

/// The triangle of `piece` under the pattern point `p` and the weights of its second and third
/// corner there; if none covers it, the nearest one (`false`), the weights then outside it.
fn under(piece: &ClothPiece<'_>, p: DVec2) -> Option<([u32; 3], [f64; 2], bool)> {
    let mut nearest: Option<(f64, [u32; 3], [f64; 2])> = None;
    for &t in &piece.mesh.triangles {
        let [a, b, c] = t.map(|i| pattern(piece, i));
        let den = (b - a).perp_dot(c - a);
        if den.abs() < 1.0e-9 {
            continue;
        }
        let wb = (p - a).perp_dot(c - a) / den;
        let wc = (b - a).perp_dot(p - a) / den;
        let outside = (-wb).max(-wc).max(wb + wc - 1.0);
        if outside <= 1.0e-6 {
            return Some((t, [wb, wc], true));
        }
        let away = p.distance_squared((a + b + c) / 3.0);
        if nearest.is_none_or(|n| away < n.0) {
            nearest = Some((away, t, [wb, wc]));
        }
    }
    nearest.map(|(_, t, w)| (t, w, false))
}

/// The point of the triangle at the weights, and its unit normal.
fn point(piece: &ClothPiece<'_>, t: [u32; 3], [wb, wc]: [f64; 2]) -> (Vec3, Vec3) {
    let [a, b, c] = t.map(|i| piece.positions[i as usize]);
    let q = a + (b - a) * wb as f32 + (c - a) * wc as f32;
    (q, (b - a).cross(c - a).normalize_or_zero())
}

/// The upper and lower pieces of the cloth that `seam` lays on each other, or `None`.
fn laid(engine: &Engine, pieces: &[ClothPiece<'_>], seam: &ClothSeam) -> Option<(usize, usize)> {
    let (SeamOrigin::Project(_) | SeamOrigin::Mirror(_)) = seam.origin else {
        return None;
    };
    let (a, b) = (seam.a.piece, seam.b.piece);
    if a == b {
        return None;
    }
    let sewn = engine.sewn_seams();
    let spans = sewn.iter().find(|s| s.origin == seam.origin)?;
    let on_line = |span| {
        engine
            .piece(pieces[if span == spans.a { a } else { b }].piece)
            .is_some_and(|p| p.is_on_line(&span))
    };
    let (line_a, line_b) = (on_line(spans.a), on_line(spans.b));
    if line_a != line_b {
        return Some(if line_a { (b, a) } else { (a, b) });
    }
    if line_a {
        return None;
    }
    // Two outlines: a piece traced from the other (v2 ticket 30: a facing, a yoke laid on) and
    // placed at another distance. Any other two pieces sewn along their outlines join edge to
    // edge or face each other.
    // A traced piece keeps the names of its sources.
    let traced = |upper: usize, lower: usize| {
        let (Some(upper), Some(lower)) = (
            engine.piece(pieces[upper].piece),
            engine.piece(pieces[lower].piece),
        ) else {
            return false;
        };
        upper.traced_from().iter().any(|n| n == lower.name())
    };
    let (upper, lower) = match (traced(a, b), traced(b, a)) {
        (true, false) => (a, b),
        (false, true) => (b, a),
        _ => return None,
    };
    let offset = |i: usize| {
        let piece = engine.piece(pieces[i].piece)?;
        Some(piece.placement()?.offset)
    };
    (offset(upper)? != offset(lower)?).then_some((upper, lower))
}

/// The upper and the lower piece, and their sewn vertices.
type Lie = ((usize, usize), Vec<(u32, u32)>);

/// Finds the pieces that lie on each other, puts the upper one on the lower one, and adds their
/// contacts to `folds`. A garment without such a piece is not changed.
pub fn lay(engine: &Engine, pieces: &mut [ClothPiece<'_>], seams: &[ClothSeam], folds: &mut Folds) {
    // By (upper, lower): the sewn vertices, upper and lower.
    let mut lies: Vec<Lie> = Vec::new();
    for seam in seams {
        let Some((upper, lower)) = laid(engine, pieces, seam) else {
            continue;
        };
        if seam.a.vertices.len() != seam.b.vertices.len() {
            continue;
        }
        let (of_upper, of_lower) = match seam.a.piece == upper {
            true => (&seam.a, &seam.b),
            false => (&seam.b, &seam.a),
        };
        let pairs = of_upper.vertices.iter().zip(&of_lower.vertices);
        let pairs = pairs.map(|(&u, &l)| (u, l));
        match lies.iter_mut().find(|l| l.0 == (upper, lower)) {
            Some(lie) => lie.1.extend(pairs),
            None => lies.push(((upper, lower), pairs.collect())),
        }
    }
    // Over a dart or a pleat the pattern does not say what lies where: no contacts for two
    // pieces with such a seam between them.
    let jumps = |of: (usize, usize)| {
        seams.iter().any(|s| {
            let between = (s.a.piece, s.b.piece);
            (between == of || between == (of.1, of.0))
                && !(s.a.jumps.is_empty() && s.b.jumps.is_empty())
        })
    };
    lies.retain(|lie| !jumps(lie.0));
    for ((upper, lower), sewn) in lies {
        // Farther from the body than the lower piece, or as far: outside it.
        let offset = |i: usize| {
            let piece = engine.piece(pieces[i].piece);
            piece.and_then(|p| p.placement()).map_or(0.0, |p| p.offset)
        };
        let outside = offset(upper) >= offset(lower);
        lay_on(pieces, (upper, lower), &sewn, outside, folds);
    }
}

fn lay_on(
    pieces: &mut [ClothPiece<'_>],
    (upper, lower): (usize, usize),
    sewn: &[(u32, u32)],
    outside: bool,
    folds: &mut Folds,
) {
    let (above, below) = (&pieces[upper], &pieces[lower]);
    if above.positions.len() != above.mesh.vertex_count()
        || below.positions.len() != below.mesh.vertex_count()
    {
        return;
    }
    let pairs: Vec<(DVec2, DVec2)> = sewn
        .iter()
        .map(|&(u, l)| (pattern(above, u), pattern(below, l)))
        .collect();
    let Some((turn, left)) = Turn::fit(&pairs) else {
        return;
    };
    if left > FIT {
        return;
    }
    let found: Vec<_> = (0..above.mesh.vertex_count() as u32)
        .map(|v| under(below, turn.apply(pattern(above, v))))
        .collect();
    // The side the upper piece is placed on, along the lower one's triangles.
    let placed: f32 = found
        .iter()
        .zip(&above.positions)
        .filter_map(|(f, &p)| {
            let (t, w, inside) = (*f)?;
            let (q, n) = point(below, t, w);
            inside.then(|| n.dot(p - q).clamp(-GAP, GAP))
        })
        .sum();
    let side = if placed < 0.0 { -1.0 } else { 1.0 };
    let gap_at = |p: DVec2| {
        let near = pairs
            .iter()
            .map(|&(_, l)| l.distance(p))
            .fold(f64::MAX, f64::min);
        GAP * (near / NEAR_SEAM).clamp(0.5, 1.0) as f32
    };
    let mut starts = above.positions.clone();
    let mut contacts = Vec::new();
    for (v, f) in found.iter().enumerate() {
        let Some((triangle, weights, inside)) = *f else {
            continue;
        };
        let v = v as u32;
        let (q, n) = point(below, triangle, weights);
        if sewn.iter().any(|s| s.0 == v) {
            starts[v as usize] = q;
            continue;
        }
        let offset = side * gap_at(turn.apply(pattern(above, v)));
        starts[v as usize] = q + n * offset;
        // Outside, it also rests that much farther from the body.
        if outside && inside {
            folds.lifted.push((upper, v, offset.abs()));
        }
        if inside {
            contacts.push(Between {
                vertex_piece: upper,
                triangle_piece: lower,
                contact: LayerContact {
                    vertex: v,
                    triangle,
                    weights: weights.map(|w| w as f32),
                    offset,
                },
            });
        }
    }
    for v in 0..below.mesh.vertex_count() as u32 {
        if sewn.iter().any(|s| s.1 == v) {
            continue;
        }
        let p = pattern(below, v);
        let Some((triangle, weights, true)) = under(above, turn.back(p)) else {
            continue;
        };
        contacts.push(Between {
            vertex_piece: lower,
            triangle_piece: upper,
            contact: LayerContact {
                vertex: v,
                triangle,
                weights: weights.map(|w| w as f32),
                offset: -side * gap_at(p),
            },
        });
    }
    pieces[upper].positions = starts;
    // Inside, the lower piece rests farther from the body instead: the upper one is between.
    if !outside {
        for between in contacts.iter().filter(|c| c.vertex_piece == lower) {
            folds
                .lifted
                .push((lower, between.contact.vertex, between.contact.offset.abs()));
        }
    }
    folds.between.extend(contacts);
}
