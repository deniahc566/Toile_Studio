//! A piece that lies on another one it is sewn to (v2 ticket 26): a patch pocket on a front, a
//! facing inside a neckline. The two must keep their order, also without the cloth collision and
//! near the seam, where they meet. Where one lies on the other is known from the pattern: the
//! sewn points give the turn and the shift that put the upper piece on the lower one. So each
//! vertex of the upper piece gets one contact with the triangle of the lower piece under it, and
//! each vertex of the lower piece under the upper one a contact with the triangle over it: the
//! one-sided layer contacts of [`crate::fold`], with no search while the cloth moves.
//!
//! A piece lies on another one when a seam sews it to a line inside that piece (outside it), or
//! when it was traced from that piece, is sewn to it and is placed nearer to the body (a facing,
//! inside it). The upper piece starts on the lower one, [`GAP`] from it.
//!
//! A seam with a fold angle (v2 ticket 25, `Seam::fold`) also gets a crease along it, across the
//! two pieces. From [`crate::fold::FLAT`] on it says itself which way one piece lies on the other,
//! wherever the two are placed: negative inside (a facing turned in), positive outside.

use glam::{DVec2, Vec3};
use toile_engine::{Engine, SeamOrigin, SewnSeam};
use toile_mesher::Mesh;

use crate::fold::{self, Folds, LayerContact, SeamCrease};
use crate::setup::ClothPiece;
use crate::sew::ClothSeam;

/// The distance the two pieces keep, m.
pub const GAP: f32 = 0.002;

/// The distance a lining keeps from its piece, m (v2 ticket 27): more than [`GAP`], as the two
/// are large and slide on each other, and the contact's triangle is the one of the pattern.
const LINING_GAP: f32 = 0.004;

/// The stiffness of these contacts, as a share of the stiffness of a vertex against the body
/// ([`crate::setup::Contact`]). Two sheets are light and both move: at the whole stiffness the
/// garment chattered and never came to rest.
pub const STIFFNESS: f32 = 0.1;

/// The same for a lining and its piece (v2 ticket 27): large sheets that slide on each other; at
/// [`STIFFNESS`] the lining came through at the side of the XL dress.
const LINING_STIFFNESS: f32 = 0.3;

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
    /// The share of a body contact's stiffness: [`STIFFNESS`], or a lining's.
    pub stiffness: f32,
    pub contact: LayerContact,
    /// The vertex is on a free edge of the upper piece (on its outline and in no seam): nothing
    /// but this contact holds it on its side, so it acts farther beside its point
    /// ([`fold::SLIDE_BETWEEN`]).
    pub free: bool,
}

/// A rotation and a shift of the pattern plane (mm).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Turn {
    turn: DVec2,
    shift: DVec2,
}

impl Turn {
    /// The best one that takes each `pair.0` to its `pair.1`, and the root mean square of what
    /// is left.
    pub(crate) fn fit(pairs: &[(DVec2, DVec2)]) -> Option<(Turn, f64)> {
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

    pub(crate) fn apply(&self, p: DVec2) -> DVec2 {
        self.turn.rotate(p) + self.shift
    }

    fn back(&self, p: DVec2) -> DVec2 {
        DVec2::new(self.turn.x, -self.turn.y).rotate(p - self.shift)
    }
}

pub(crate) fn pattern(piece: &ClothPiece<'_>, v: u32) -> DVec2 {
    let p = piece.mesh.positions[v as usize];
    DVec2::new(p.x, p.y)
}

/// The triangle of `piece` under the pattern point `p` and the weights of its second and third
/// corner there; if none covers it, the nearest one (`false`), the weights then outside it.
pub(crate) fn under(piece: &ClothPiece<'_>, p: DVec2) -> Option<([u32; 3], [f64; 2], bool)> {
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

/// The upper and lower pieces of the cloth that `seam` lays on each other, and whether the upper
/// one is outside the lower one; or `None`. `sewn` is [`Engine::sewn_seams`].
fn laid(
    engine: &Engine,
    sewn: &[SewnSeam],
    pieces: &[ClothPiece<'_>],
    seam: &ClothSeam,
) -> Option<(usize, usize, bool)> {
    let (SeamOrigin::Project(_) | SeamOrigin::Mirror(_)) = seam.origin else {
        return None;
    };
    let (a, b) = (seam.a.piece, seam.b.piece);
    if a == b {
        return None;
    }
    let spans = sewn.iter().find(|s| s.origin == seam.origin)?;
    if spans.fold.to_radians().abs() > fold::FLAT {
        let (upper, lower) = turned_of(engine, pieces, a, b)?;
        return Some((upper, lower, spans.fold > 0.0));
    }
    let on_line = |index: usize, span| {
        engine
            .piece(pieces[index].piece)
            .is_some_and(|p| p.is_on_line(span))
    };
    let (line_a, line_b) = (on_line(a, &spans.a), on_line(b, &spans.b));
    // A piece sewn onto a line of another one is on the outside of it, wherever its own place on
    // the avatar is.
    if line_a != line_b {
        return Some(if line_a { (b, a, true) } else { (a, b, true) });
    }
    if line_a {
        return None;
    }
    // Two outlines: a piece traced from the other (v2 ticket 30: a facing) and placed nearer to
    // the body. Any other two pieces sewn along their outlines join edge to edge or face each
    // other.
    // A traced piece keeps the names of its sources.
    let offset = |i: usize| {
        let piece = engine.piece(pieces[i].piece)?;
        Some(piece.placement()?.offset)
    };
    let facing = |upper: usize, lower: usize| {
        let (Some(traced), Some(source)) = (
            engine.piece(pieces[upper].piece),
            engine.piece(pieces[lower].piece),
        ) else {
            return false;
        };
        traced.traced_from().iter().any(|n| n == source.name())
            && offset(upper).zip(offset(lower)).is_some_and(|(u, l)| u < l)
    };
    match (facing(a, b), facing(b, a)) {
        (true, false) => Some((a, b, false)),
        (false, true) => Some((b, a, false)),
        _ => None,
    }
}

/// Of two pieces sewn with a fold angle, the one that is turned and the one it is turned on: a
/// piece traced from the other (a facing), else the smaller one.
fn turned_of(
    engine: &Engine,
    pieces: &[ClothPiece<'_>],
    a: usize,
    b: usize,
) -> Option<(usize, usize)> {
    let [first, second] = [a, b].map(|i| engine.piece(pieces[i].piece));
    let (first, second) = (first?, second?);
    let traced = |p: &toile_engine::Piece, from: &toile_engine::Piece| {
        p.traced_from().iter().any(|n| n == from.name())
    };
    let area = |i: usize| {
        let mesh = pieces[i].mesh;
        (mesh.triangles.iter())
            .map(|t| {
                let [a, b, c] = t.map(|v| pattern(&pieces[i], v));
                (b - a).perp_dot(c - a).abs()
            })
            .sum::<f64>()
    };
    Some(match (traced(first, second), traced(second, first)) {
        (true, false) => (a, b),
        (false, true) => (b, a),
        _ if area(a) < area(b) => (a, b),
        _ => (b, a),
    })
}

/// The creases along the seams with a fold angle (v2 ticket 25): one for each mesh edge of the
/// seam, where both sides have the same vertices.
fn turns(
    engine: &Engine,
    sewn: &[SewnSeam],
    pieces: &[ClothPiece<'_>],
    seams: &[ClothSeam],
    folds: &mut Folds,
) {
    for seam in seams {
        let Some(spans) = sewn.iter().find(|s| s.origin == seam.origin) else {
            continue;
        };
        if spans.fold == 0.0 || seam.a.piece == seam.b.piece {
            continue;
        }
        let Some((turned, base)) = turned_of(engine, pieces, seam.a.piece, seam.b.piece) else {
            continue;
        };
        let (of_base, of_turned) = match seam.a.piece == base {
            true => (&seam.a, &seam.b),
            false => (&seam.b, &seam.a),
        };
        if of_base.vertices.len() != of_turned.vertices.len() {
            continue;
        }
        let flipped = engine
            .piece(pieces[base].piece)
            .and_then(|p| p.placement())
            .is_some_and(|p| p.flip);
        let angle = (spans.fold.to_radians() * if flipped { -1.0 } else { 1.0 }) as f32;
        let beside = |i: usize, e: [u32; 2]| {
            (pieces[i].mesh.triangles.iter())
                .find(|t| e.iter().all(|v| t.contains(v)))
                .and_then(|t| t.iter().copied().find(|v| !e.contains(v)))
        };
        for (at, (x, y)) in of_base
            .vertices
            .windows(2)
            .zip(of_turned.vertices.windows(2))
            .enumerate()
        {
            if of_base.jumps.contains(&at) || of_turned.jumps.contains(&at) {
                continue;
            }
            let mut edge = [x[0], x[1]];
            let (Some(near), Some(across)) = (beside(base, edge), beside(turned, [y[0], y[1]]))
            else {
                continue;
            };
            let [e0, e1, o] = [edge[0], edge[1], near].map(|v| pattern(&pieces[base], v));
            if (e1 - e0).perp_dot(o - e0) > 0.0 {
                edge.swap(0, 1);
            }
            folds.turns.push(SeamCrease {
                base,
                edge,
                beside: near,
                turned,
                across,
                angle,
                strength: fold::STRENGTH,
            });
        }
    }
}

/// A vertex of the upper piece's sewn side and where it is sewn on the lower piece: at `t`
/// between two of its vertices.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Sewn {
    pub(crate) upper: u32,
    pub(crate) lower: [u32; 2],
    pub(crate) t: f64,
}

/// What is sewn of two pieces that lie on each other.
struct Lie {
    pieces: (usize, usize),
    outside: bool,
    /// The upper piece is the lining of the lower one (v2 ticket 27).
    lining: bool,
    /// The lower piece is flipped: its right side faces the body.
    flipped: bool,
    pairs: Vec<Sewn>,
    /// The vertices of the lower piece on the seams.
    lower: Vec<u32>,
}

/// The fraction of the side's length at each of its vertices.
fn along(piece: &ClothPiece<'_>, side: &[u32]) -> Vec<f64> {
    let mut out = vec![0.0];
    for pair in side.windows(2) {
        let step = pattern(piece, pair[0]).distance(pattern(piece, pair[1]));
        out.push(out[out.len() - 1] + step);
    }
    let length = out[out.len() - 1].max(1.0e-9);
    out.iter_mut().for_each(|s| *s /= length);
    out
}

/// Each vertex of the upper side with its place on the lower side: the vertex beside it if both
/// sides have the same number, else at the same fraction of the length (a line that crosses the
/// seam's line, or ends near the outline, gives a side a point of its own).
pub(crate) fn pairs(
    pieces: &[ClothPiece<'_>],
    (upper, of_upper): (usize, &[u32]),
    (lower, of_lower): (usize, &[u32]),
) -> Vec<Sewn> {
    if of_upper.len() == of_lower.len() {
        return of_upper
            .iter()
            .zip(of_lower)
            .map(|(&upper, &l)| Sewn {
                upper,
                lower: [l, l],
                t: 0.0,
            })
            .collect();
    }
    if of_lower.len() < 2 {
        return Vec::new();
    }
    let (on_upper, on_lower) = (
        along(&pieces[upper], of_upper),
        along(&pieces[lower], of_lower),
    );
    of_upper
        .iter()
        .zip(on_upper)
        .map(|(&upper, s)| {
            let k = on_lower
                .partition_point(|&l| l <= s)
                .clamp(1, of_lower.len() - 1);
            let (from, to) = (on_lower[k - 1], on_lower[k]);
            Sewn {
                upper,
                lower: [of_lower[k - 1], of_lower[k]],
                t: ((s - from) / (to - from).max(1.0e-9)).clamp(0.0, 1.0),
            }
        })
        .collect()
}

/// Finds the pieces that lie on each other, puts the upper one on the lower one, and adds their
/// contacts to `folds`. A garment without such a piece is not changed.
pub fn lay(engine: &Engine, pieces: &mut [ClothPiece<'_>], seams: &[ClothSeam], folds: &mut Folds) {
    let sewn = engine.sewn_seams();
    turns(engine, &sewn, pieces, seams, folds);
    let mut lies: Vec<Lie> = Vec::new();
    for seam in seams {
        let Some((upper, lower, outside)) = laid(engine, &sewn, pieces, seam) else {
            continue;
        };
        let (of_upper, of_lower) = match seam.a.piece == upper {
            true => (&seam.a, &seam.b),
            false => (&seam.b, &seam.a),
        };
        let found = pairs(
            pieces,
            (upper, &of_upper.vertices),
            (lower, &of_lower.vertices),
        );
        if found.is_empty() {
            continue;
        }
        let on = of_lower.vertices.iter().copied();
        match lies.iter_mut().find(|l| l.pieces == (upper, lower)) {
            Some(lie) => {
                lie.pairs.extend(found);
                lie.lower.extend(on);
            }
            None => lies.push(Lie {
                pieces: (upper, lower),
                outside,
                lining: engine
                    .piece(pieces[upper].piece)
                    .is_some_and(|p| p.is_lining()),
                flipped: engine
                    .piece(pieces[lower].piece)
                    .and_then(|p| p.placement())
                    .is_some_and(|p| p.flip),
                pairs: found,
                lower: on.collect(),
            }),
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
    // A lining (v2 ticket 27) has its piece's darts and pleats at its piece's places, so the
    // pattern still says what lies where.
    lies.retain(|lie| lie.lining || !jumps(lie.pieces));
    for lie in lies {
        lay_on(pieces, seams, &lie, folds);
    }
}

/// Per vertex of the piece at `index`: whether it is on a free edge, on the outline and in no
/// seam, to this piece or to any other.
fn free_edge(mesh: &Mesh, index: usize, seams: &[ClothSeam]) -> Vec<bool> {
    let mut free: Vec<bool> = (0..mesh.vertex_count())
        .map(|v| v < mesh.boundary_len())
        .collect();
    for side in seams.iter().flat_map(|s| [&s.a, &s.b]) {
        if side.piece == index {
            for &v in &side.vertices {
                free[v as usize] = false;
            }
        }
    }
    free
}

fn lay_on(pieces: &mut [ClothPiece<'_>], seams: &[ClothSeam], lie: &Lie, folds: &mut Folds) {
    let ((upper, lower), outside, sewn) = (lie.pieces, lie.outside, &lie.pairs);
    let (above, below) = (&pieces[upper], &pieces[lower]);
    if above.positions.len() != above.mesh.vertex_count()
        || below.positions.len() != below.mesh.vertex_count()
    {
        return;
    }
    let pairs: Vec<(DVec2, DVec2)> = sewn
        .iter()
        .map(|s| {
            let [a, b] = s.lower.map(|v| pattern(below, v));
            (pattern(above, s.upper), a.lerp(b, s.t))
        })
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
    let side = if outside != lie.flipped { 1.0 } else { -1.0 };
    let (gap, stiffness) = match lie.lining {
        true => (LINING_GAP, LINING_STIFFNESS),
        false => (GAP, STIFFNESS),
    };
    let gap_at = |p: DVec2| {
        let near = pairs
            .iter()
            .map(|&(_, l)| l.distance(p))
            .fold(f64::MAX, f64::min);
        gap * (near / NEAR_SEAM).clamp(0.5, 1.0) as f32
    };
    let mut starts = above.positions.clone();
    let mut contacts = Vec::new();
    let free = free_edge(above.mesh, upper, seams);
    for (v, f) in found.iter().enumerate() {
        let Some((triangle, weights, inside)) = *f else {
            continue;
        };
        let v = v as u32;
        let (q, n) = point(below, triangle, weights);
        if sewn.iter().any(|s| s.upper == v) {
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
                free: free[v as usize],
                stiffness,
                vertex_piece: upper,
                triangle_piece: lower,
                contact: LayerContact {
                    vertex: v,
                    triangle,
                    weights: weights.map(|w| w as f32),
                    offset,
                    strength: 1.0,
                },
            });
        }
    }
    for v in 0..below.mesh.vertex_count() as u32 {
        if lie.lower.contains(&v) {
            continue;
        }
        let p = pattern(below, v);
        let Some((triangle, weights, true)) = under(above, turn.back(p)) else {
            continue;
        };
        contacts.push(Between {
            free: false,
            stiffness,
            vertex_piece: lower,
            triangle_piece: upper,
            contact: LayerContact {
                vertex: v,
                triangle,
                weights: weights.map(|w| w as f32),
                offset: -side * gap_at(p),
                strength: 1.0,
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
