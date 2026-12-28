//! The staged drape (v2 ticket 47): a piece on a higher layer that lies over a piece it is sewn
//! to (a facing over a neckline) is laid on it only after that piece has its shape.
//!
//! Sewn and draped in one go, the two crumple together while the seams pull them round the body,
//! and the cloth's contacts with itself, which have no untangling, keep the crumple: a seam stays
//! open or the garment never rests. So for the first [`STAGE_FRAMES`] frames of a drape the two
//! pieces of such a pair do not collide with each other. Then each point of the upper piece is
//! put on the point of the lower piece that the pattern says is under it, [`LIFT`] times their
//! contact distance out from the body, the velocities are zeroed, and the pair collides again.
//! Between the two pieces of a pair, only a vertex over the face of a triangle takes the layers'
//! side; an edge or a corner keeps the side it is on (after the lay they are all on the right
//! side, and the layers' side on an edge contact pushed the two into each other again).
//!
//! The pairs and the points are made with the setup from the pattern ([`Stage::new`]); the
//! solvers run the stage ([`crate::CpuSolver`], `lay_stage` in `solver.wgsl`). A cloth without
//! such a pair runs as before, bit for bit.
//!
//! Which pieces: joined by a seam, the upper one on a higher layer, and the pattern says that it
//! lies over the lower one: a rotation or a mirror image (a facing turned over) and a shift take
//! its sewn points to the lower piece's within [`FIT`], and then [`LIES_OVER`] of its other
//! points fall inside the lower piece. A gathered ruffle does not fit, and a collar stand goes on
//! beyond the seam: neither has a stage. Both are placed on one arrangement point, and each point
//! of the upper one starts close to its place: a front and a back of one shape fit in the pattern
//! but lie on opposite sides of the body.

use bytemuck::{Pod, Zeroable};
use glam::{DVec2, Vec3};

use crate::fold::Folds;
use crate::lie::{Turn, pairs, pattern, under};
use crate::setup::{ClothPiece, PieceSlots};
use crate::sew::ClothSeam;

/// The frames before the upper pieces are laid: the lower ones have their shape by then.
pub const STAGE_FRAMES: u32 = 150;
/// A laid point is this many times the two pieces' contact distance out from the lower one.
pub const LIFT: f32 = 1.1;
/// The lift grows from 0 at the sewn edge to whole this far from it, mm in the pattern.
const NEAR_SEAM: f64 = 12.0;
/// The most the sewn points may miss by (root mean square, mm).
const FIT: f64 = 8.0;
/// The share of the upper piece's points (those not sewn) that must fall inside the lower one.
const LIES_OVER: f64 = 0.75;
/// A point beyond the lower piece's outline by no more than this, mm, is laid too.
const OVERHANG: f64 = 10.0;
/// The farthest any point of the upper piece may start from the place where it is laid, m: the
/// lay puts it there in one frame.
const START_NEAR: f32 = 0.1;

/// A point of an upper piece and the place of the lower piece under it.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct StagePoint {
    pub slot: u32,
    /// The slots of the lower piece's triangle under it, and the weights of the second and the
    /// third there.
    pub triangle: [u32; 3],
    pub weights: [f32; 2],
    /// The share of the lift: 0 at the sewn edge, 1 away from it.
    pub blend: f32,
}

/// What the staged drape lays; empty for a cloth without a piece laid over another one.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stage {
    /// The pairs that do not collide before the lay: indices into the setup's pieces, the upper
    /// one and the lower one.
    pub pairs: Vec<[u32; 2]>,
    pub points: Vec<StagePoint>,
}

/// The distance from `p` to the segment `a`–`b`.
fn from_segment(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1.0e-12)).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

/// The place of the lower piece under one vertex of the upper piece: the triangle, the weights
/// and whether it is inside (else within [`OVERHANG`] of the outline).
type Under = Option<([u32; 3], [f64; 2], bool)>;

/// The place of the lower piece under each vertex of the upper one, if the pattern says that the
/// upper one lies over it, from the sewn points `sewn` (upper, lower).
fn lies_over(
    above: &ClothPiece<'_>,
    below: &ClothPiece<'_>,
    sewn: &[(DVec2, DVec2)],
    on_seam: &[bool],
) -> Option<Vec<Under>> {
    let mirror = |p: DVec2, on: bool| if on { DVec2::new(-p.x, p.y) } else { p };
    let mut best: Option<(f64, Vec<Under>)> = None;
    for mirrored in [false, true] {
        let from: Vec<_> = sewn
            .iter()
            .map(|&(a, b)| (mirror(a, mirrored), b))
            .collect();
        let Some((turn, left)) = Turn::fit(&from) else {
            continue;
        };
        if left > FIT {
            continue;
        }
        let (mut inside, mut free) = (0, 0);
        let found: Vec<Under> = (0..above.mesh.vertex_count() as u32)
            .map(|v| {
                let p = turn.apply(mirror(pattern(above, v), mirrored));
                let found = under(below, p).filter(|&(t, _, inside)| {
                    let [a, b, c] = t.map(|i| pattern(below, i));
                    inside
                        || [[a, b], [b, c], [c, a]]
                            .iter()
                            .any(|&[a, b]| from_segment(p, a, b) <= OVERHANG)
                });
                if !on_seam[v as usize] {
                    free += 1;
                    inside += usize::from(found.is_some_and(|f| f.2));
                }
                found
            })
            .collect();
        let share = inside as f64 / f64::from(free.max(1));
        if share >= LIES_OVER && best.as_ref().is_none_or(|b| share > b.0) {
            best = Some((share, found));
        }
    }
    best.map(|(_, found)| found)
}

impl Stage {
    /// The stage of `pieces` (the pieces given to the setup, `built` those that are in it) and
    /// their seams. Pieces that lie on each other by the layer contacts of `folds` have their
    /// order already.
    pub(crate) fn new(
        pieces: &[ClothPiece<'_>],
        seams: &[ClothSeam],
        folds: &Folds,
        built: &[PieceSlots],
    ) -> Stage {
        let mut stage = Stage::default();
        let slots_of = |i: usize| built.iter().position(|b| b.piece == pieces[i].piece);
        let mut laid = vec![false; built.iter().map(|b| b.slots.len()).sum()];
        // The pieces under, the highest first: a point over two of them is laid on the nearer.
        let mut unders: Vec<usize> = (0..pieces.len()).collect();
        unders.sort_by_key(|&i| std::cmp::Reverse(pieces[i].layer));
        for (upper, above) in pieces.iter().enumerate() {
            for &lower in &unders {
                let below = &pieces[lower];
                if above.layer <= below.layer || above.placed_on != below.placed_on {
                    continue;
                }
                let (Some(u), Some(l)) = (slots_of(upper), slots_of(lower)) else {
                    continue;
                };
                let held = folds.between.iter().any(|c| {
                    let of = (c.vertex_piece, c.triangle_piece);
                    of == (upper, lower) || of == (lower, upper)
                });
                let mut sewn = Vec::new();
                let mut on_seam = vec![false; above.mesh.vertex_count()];
                let mut edges = Vec::new();
                let mut over_a_dart = false;
                for seam in seams {
                    let (of_upper, of_lower) = match (seam.a.piece, seam.b.piece) {
                        (a, b) if (a, b) == (upper, lower) => (&seam.a, &seam.b),
                        (a, b) if (b, a) == (upper, lower) => (&seam.b, &seam.a),
                        _ => continue,
                    };
                    over_a_dart |= !(of_upper.jumps.is_empty() && of_lower.jumps.is_empty());
                    for s in pairs(
                        pieces,
                        (upper, &of_upper.vertices),
                        (lower, &of_lower.vertices),
                    ) {
                        let [a, b] = s.lower.map(|v| pattern(below, v));
                        on_seam[s.upper as usize] = true;
                        sewn.push((pattern(above, s.upper), a.lerp(b, s.t)));
                    }
                    edges.extend(
                        (of_upper.vertices.windows(2))
                            .map(|w| [w[0], w[1]].map(|v| pattern(above, v))),
                    );
                }
                if sewn.is_empty() || held || over_a_dart {
                    continue;
                }
                let Some(found) = lies_over(above, below, &sewn, &on_seam) else {
                    continue;
                };
                // Where it lies on the body now, not only in the pattern.
                let far = found.iter().enumerate().any(|(v, found)| {
                    found.is_some_and(|(t, [wb, wc], _)| {
                        let [a, b, c] = t.map(|i| below.positions[i as usize]);
                        let q = a + (b - a) * wb as f32 + (c - a) * wc as f32;
                        above.positions[v].distance(q) > START_NEAR
                    })
                });
                if far {
                    continue;
                }
                stage.pairs.push([u as u32, l as u32]);
                for (v, found) in found.iter().enumerate() {
                    let Some((triangle, weights, _)) = *found else {
                        continue;
                    };
                    let slot = built[u].slots[v];
                    if std::mem::replace(&mut laid[slot as usize], true) {
                        continue;
                    }
                    let p = pattern(above, v as u32);
                    let near = edges
                        .iter()
                        .map(|&[a, b]| from_segment(p, a, b))
                        .fold(f64::MAX, f64::min);
                    stage.points.push(StagePoint {
                        slot,
                        triangle: triangle.map(|i| built[l].slots[i as usize]),
                        weights: weights.map(|w| w as f32),
                        blend: (near / NEAR_SEAM).clamp(0.0, 1.0) as f32,
                    });
                }
            }
        }
        stage
    }
}

/// Where a laid point goes: `q` of the lower piece's triangle `a`, `b`, `c` under it, `lift` out
/// along the triangle's normal, turned away from the body (`out`: the body's normal at `q`).
/// `lay_stage` in `solver.wgsl`.
pub(crate) fn lay_at(
    [a, b, c]: [Vec3; 3],
    [wb, wc]: [f32; 2],
    lift: f32,
    out: impl Fn(Vec3) -> Vec3,
) -> Vec3 {
    let q = a + (b - a) * wb + (c - a) * wc;
    let mut n = crate::collide::cross3(b - a, c - a);
    let nn = n.dot(n);
    if nn > 0.0 {
        n /= nn.sqrt();
    }
    if n.dot(out(q)) < 0.0 {
        n = -n;
    }
    q + n * lift
}
