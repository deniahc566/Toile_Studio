//! Seams in the simulation (ticket 16): the seams of the pattern pull the pieces together and
//! hold them sewn.
//!
//! - **Which seams.** [`cloth_seams`] reads `Engine::sewn_seams`: the project's seams, then the
//!   mirrors that are sewn too (ticket 36: a seam between two folded pieces also sews its mirror
//!   image), then the seams of the darts and pleats (ticket 47: a dart's legs sewn to each other,
//!   a pleat's top edge sewn folded), and keeps those whose two sides are on pieces of the cloth
//!   (pieces placed on the avatar that have a current mesh). A seam whose span no longer resolves
//!   is left out (the engine removes it after the next command). Nothing derived from seams is
//!   saved.
//! - **Over a dart.** A side of a seam of the project over a dart or a pleat skips the segments
//!   that they take in (`SewnSeam::edge`, in runs; `toile_mesher::side_runs` gives the vertices
//!   of each run): where the dart is closed, the edge goes on at
//!   the other leg. The side's vertices jump there ([`SewnSide::jumps`]), and the pairs measure the
//!   side's length without the jump, so the dart's width does not shift them along the seam.
//! - **Which vertices.** The meshes of the two sides have the same number of vertices along the
//!   seam (`toile_mesher::mesh_inputs`). Each side is the list of its mesh vertices in its sewing
//!   direction (side A from `a.from` to `a.to`, side B from `b.to` to `b.from`, or `b.from` to
//!   `b.to` if `reversed`; a side on the mirrored half of a folded piece runs between the images
//!   of its points, `toile_mesher::side_vertices`), so the starts are sewn together, and the ends.
//! - **Pairs.** [`pair_sides`]: with as many vertices on each side, the k-th vertex of A is sewn to
//!   the k-th vertex of B (they are at about the same fraction of their sides' lengths, so a length
//!   difference is spread along the seam); otherwise (a segment in two seams that cannot both
//!   match) each vertex is sewn to the place at the same fraction of the other side's length.
//! - **Springs.** One [`crate::Spring`] per pair, with a zero rest length: its stiffness starts
//!   soft ([`SEAM_START`] × the full stiffness) and, after each step, rises (doubling every
//!   [`SEAM_DOUBLING`] s, [`seam_ramp`]) while its gap is more than [`SEAM_CLOSED`] and closes
//!   slower than [`SEAM_SPEED`], up to the full stiffness ([`seam_stiffness`] per metre of seam:
//!   the fabric's stretch stiffness over 10 mm). So each part of a seam becomes as stiff as it
//!   must be to close and to stay closed. A ramp on time alone (doubling while open) pulled the
//!   sample bodice's seams shut in 11 frames with vertices at 7 m/s, which crumpled the cloth near
//!   the hem for good (6 times the elastic energy at rest). The colouring of
//!   [`crate::ClothSetup::sewn`] keeps the two ends of a spring in different colours.
//! - **Closing speed** (ticket 31): each spring has a damper on its gap, `c = k |g| /`
//!   [`SEAM_TOP_SPEED`] (`g` the gap at the start of the step; [`crate::energy::spring_force`]),
//!   so a pair closes no faster than that speed whatever its stiffness, and the damper fades as
//!   the gap closes (it does nothing to a closed seam). Without it, nothing stopped a pair once
//!   its spring pulled: the ramp only stops the stiffness from rising, and the spring kept
//!   accelerating the pair. In the default fabric (cotton poplin) the front's neck corner, the
//!   lightest seam vertex (9.8 mg), was pulled at 28 times its weight by the start stiffness
//!   alone (0.01 N/m over 27 cm) and reached 2.3 m/s in the first frame, and 8.3 m/s at frame 5
//!   while the stiffness rose as the corner swung out (the gap opened from 165 to 213 mm); pairs
//!   closed at up to 6.3 m/s in one step. See the README (Seams) for the numbers of every fabric.
//! - **Pins** ([`unpin_sewn`]): a piece sewn to another piece of the cloth loses its pins. The
//!   seams hold the garment together and the body holds it up (a bodice rests on the shoulders).
//!   Its vertices start each step without gravity (`gravity_start` 0), as a pinned piece's do: the
//!   garment is supported, and supported cloth that starts with gravity jitters (`cpu.rs`); with
//!   1, the sample bodice kept moving at about 0.1 m/s rms and never came to rest. A piece with
//!   no seam to another piece keeps its pins: alone it would slide off the body (ticket 15). A
//!   seam between two edges of one piece (a dart) does not take the pins off.

use glam::Vec3;
use toile_engine::{
    CollarKind, EdgeSpan, Engine, Piece, PieceGeometry, SeamOrigin, SewnSeam, TakenIn,
};
use toile_mesher::{Mesh, side_runs};

use crate::energy::spring_gap;
use crate::fabric::Fabric;
use crate::params::SimParams;
use crate::setup::{ClothPiece, ClothSetup};

/// The full stiffness of the seam springs per metre of seam and per N/m of the fabric's stretch
/// stiffness, 1/m ([`seam_stiffness`]): the stretch stiffness over 10 mm. A line load that
/// stretches the fabric by 1 % opens the seam by 0.1 mm, so a side eased by 5 % onto a shorter
/// one stays closed (within [`SEAM_CLOSED`]) in any fabric. Ticket 16's fixed 10⁵ N/m² is the
/// test fabric's warp (1500 N/m) over 15 mm: the eased seam opened 0.67 mm in it, and 1.07 to
/// 1.69 mm in the library's fabrics that are stiffer in stretch (cotton poplin to denim).
pub const SEAM_STIFFNESS: f32 = 100.0;
/// The stiffness a seam spring starts with, as a share of its full stiffness. Soft, but not too
/// soft to move the cloth: on a 27 cm gap it pulls a light seam vertex at many times its weight;
/// the damper ([`SEAM_TOP_SPEED`]) keeps that from becoming a jerk.
pub const SEAM_START: f32 = 1.0e-5;
/// How fast the stiffness of an open seam rises: it doubles in this many seconds.
pub const SEAM_DOUBLING: f32 = 0.02;
/// An open seam's stiffness rises only while its gap closes slower than this, m/s: the seams pull
/// the pieces together at about this speed, not with a jerk. Ticket 16 had 0.5; with the damper
/// at twice that (1 m/s) the seams drew the cotton jersey's front over the bust at up to 0.9 m/s
/// and a vertex there buckled off the body at 3.2 m/s. At 0.375 the fastest vertex of the sample
/// bodice was 1.4 to 1.8 m/s in every fabric of the library (1.3 to 1.6 m/s with the bending of
/// ticket 32), and its seams close 6 frames later.
pub const SEAM_SPEED: f32 = 0.375;
/// An open seam closes no faster than this, m/s: the terminal speed of the damper on each seam
/// spring's gap ([`crate::energy::spring_force`]). Twice [`SEAM_SPEED`]: a pair that closes at
/// `SEAM_SPEED` loses half its spring's pull to the damper, keeps the other half to move the
/// cloth, and its stiffness stops rising. (With the damper's speed at `SEAM_SPEED` itself, the
/// stiffness never stopped rising: on the sample bodice it reached the full stiffness on 27 cm
/// gaps, 65 J in the springs.)
pub const SEAM_TOP_SPEED: f32 = 0.75;
/// A seam is closed (its edges have met) where its gap is at most this, metres.
pub const SEAM_CLOSED: f32 = 5.0e-4;

/// The full stiffness of a seam per metre of seam between pieces of fabrics `a` and `b`, N/m²:
/// [`SEAM_STIFFNESS`] times the larger stretch stiffness (warp or weft) of the two.
pub fn seam_stiffness(a: &Fabric, b: &Fabric) -> f32 {
    let stretch = a
        .stretch_warp
        .max(a.stretch_weft)
        .max(b.stretch_warp.max(b.stretch_weft));
    SEAM_STIFFNESS * stretch
}

/// The numbers of the seams for one step of `params` ([`crate::energy::sew_stiffness`],
/// [`crate::energy::spring_force`]): the growth factor of one step, the closed gap (m), the
/// closing speed in one step (m) and the damping per metre of gap, `1 / (`[`SEAM_TOP_SPEED`]` h)`
/// (1/m). Computed once on the CPU and given to the GPU (in the params uniform), so the two
/// solvers use the same numbers.
pub fn seam_ramp(params: &SimParams) -> [f32; 4] {
    let h = params.step();
    [
        2.0f32.powf(h / SEAM_DOUBLING),
        SEAM_CLOSED,
        SEAM_SPEED * h,
        1.0 / (SEAM_TOP_SPEED * h),
    ]
}

/// One side of a seam in the cloth.
#[derive(Debug, Clone, PartialEq)]
pub struct SewnSide {
    /// The piece: an index into the pieces of the cloth.
    pub piece: usize,
    /// Its mesh vertices along the seam, in the side's sewing direction.
    pub vertices: Vec<u32>,
    /// The indices `i` of `vertices` after which the side jumps over a dart or a pleat (ticket
    /// 47): `vertices[i]` and `vertices[i + 1]` are not an edge; where the dart is closed, they
    /// meet.
    pub jumps: Vec<usize>,
}

/// One seam between pieces of the cloth.
#[derive(Debug, Clone, PartialEq)]
pub struct ClothSeam {
    /// A seam of the project, its mirror (ticket 36), a dart or a pleat (ticket 47).
    pub origin: SeamOrigin,
    pub a: SewnSide,
    pub b: SewnSide,
}

/// The seams of `Engine::sewn_seams` whose two sides are on `pieces` (the pieces of the cloth,
/// with the meshes that `toile_mesher::mesh_inputs` made: matching vertices): the project's, the
/// mirrors, the darts and pleats. A seam whose span does not resolve, or whose vertices are not
/// on the mesh, is left out.
pub fn cloth_seams(engine: &Engine, pieces: &[ClothPiece<'_>]) -> Vec<ClothSeam> {
    // The piece, its geometry and its taken-in segments for each piece of the cloth, once.
    let resolved: Vec<Option<(&Piece, PieceGeometry, TakenIn)>> = pieces
        .iter()
        .map(|p| {
            let piece = engine.piece(p.piece)?;
            Some((piece, piece.geometry(), piece.taken_in()))
        })
        .collect();
    let side = |seam: &SewnSeam, span: &EdgeSpan, against: bool| -> Option<SewnSide> {
        let index = pieces.iter().position(|p| p.piece == span.piece)?;
        let (piece, geometry, taken) = resolved[index].as_ref()?;
        let edge = seam.edge(piece, span, taken)?;
        let mut runs = side_runs(geometry, pieces[index].mesh, span, &edge)?;
        if against {
            runs.reverse();
            for run in &mut runs {
                run.reverse();
            }
        }
        let mut vertices: Vec<u32> = Vec::new();
        let mut jumps = Vec::new();
        for run in runs {
            if !vertices.is_empty() {
                jumps.push(vertices.len() - 1);
            }
            vertices.extend(run);
        }
        Some(SewnSide {
            piece: index,
            vertices,
            jumps,
        })
    };
    engine
        .sewn_seams()
        .iter()
        .filter_map(|seam| {
            Some(ClothSeam {
                origin: seam.origin,
                a: side(seam, &seam.a, false)?,
                // Side B runs against its direction unless the seam is reversed.
                b: side(seam, &seam.b, !seam.reversed)?,
            })
        })
        .collect()
}

/// Takes the pins off the pieces that a seam joins to another piece of the cloth, and starts their
/// vertices without gravity, as supported cloth (`gravity_start` 0; see the module docs).
pub fn unpin_sewn(pieces: &mut [ClothPiece<'_>], seams: &[ClothSeam]) {
    for seam in seams {
        if seam.a.piece != seam.b.piece {
            for index in [seam.a.piece, seam.b.piece] {
                if let Some(piece) = pieces.get_mut(index) {
                    piece.pins.clear();
                    piece.gravity_start = Some(0.0);
                }
            }
        }
    }
}

/// One pair of sewn points: a vertex (`vertices[0]`) and its place on the other side, at `t`
/// between `vertices[1]` and `vertices[2]` (`t` 0: the vertex `vertices[1]`, and `vertices[2]` is
/// the same). `length` is the length of seam it holds, metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeamPair {
    pub vertices: [u32; 3],
    pub t: f64,
    pub length: f64,
}

/// The pattern positions of a side's vertices (mm) as the pairs measure them: after each jump
/// ([`SewnSide::jumps`]), moved back by the jump, so the side has no length there.
pub fn closed_positions(mut side: Vec<(u32, [f64; 2])>, jumps: &[usize]) -> Vec<(u32, [f64; 2])> {
    for &i in jumps {
        if i + 1 >= side.len() {
            continue;
        }
        let (a, b) = (side[i].1, side[i + 1].1);
        let shift = [a[0] - b[0], a[1] - b[1]];
        for (_, at) in &mut side[i + 1..] {
            at[0] += shift[0];
            at[1] += shift[1];
        }
    }
    side
}

/// The sewn pairs of two sides: each a list of (vertex, pattern position in mm), in sewing
/// direction. The same number of vertices: the k-th with the k-th. Otherwise each vertex of A
/// with the place at the same fraction of B's length, and each inner vertex of B with its place
/// on A (each pair then holds half its length).
pub fn pair_sides(a: &[(u32, [f64; 2])], b: &[(u32, [f64; 2])]) -> Vec<SeamPair> {
    if a.len() < 2 || b.len() < 2 {
        return Vec::new();
    }
    let (along_a, held_a) = measure(a);
    let (along_b, held_b) = measure(b);
    if a.len() == b.len() {
        return a
            .iter()
            .zip(b)
            .enumerate()
            .map(|(i, (&(va, _), &(vb, _)))| SeamPair {
                vertices: [va, vb, vb],
                t: 0.0,
                length: 0.5 * (held_a[i] + held_b[i]),
            })
            .collect();
    }
    let mut pairs: Vec<SeamPair> = (0..a.len())
        .map(|i| place(a[i].0, along_a[i], b, &along_b, 0.5 * held_a[i]))
        .collect();
    pairs.extend((1..b.len() - 1).map(|i| place(b[i].0, along_b[i], a, &along_a, 0.5 * held_b[i])));
    pairs
}

/// The fraction of the side's length at each vertex, and the length of seam each vertex holds
/// (half of each edge next to it), metres.
pub(crate) fn measure(side: &[(u32, [f64; 2])]) -> (Vec<f64>, Vec<f64>) {
    let edges: Vec<f64> = side
        .windows(2)
        .map(|w| (w[1].1[0] - w[0].1[0]).hypot(w[1].1[1] - w[0].1[1]) * 1.0e-3)
        .collect();
    let total: f64 = edges.iter().sum();
    let mut along = Vec::with_capacity(side.len());
    let mut s = 0.0;
    along.push(0.0);
    for edge in &edges {
        s += edge;
        along.push(if total > 0.0 { s / total } else { 0.0 });
    }
    let held = (0..side.len())
        .map(|i| {
            let before = if i > 0 { edges[i - 1] } else { 0.0 };
            let after = edges.get(i).copied().unwrap_or(0.0);
            0.5 * (before + after)
        })
        .collect();
    (along, held)
}

/// The pair of `vertex` (at the fraction `f` of its side) and the place at `f` on `other`.
fn place(vertex: u32, f: f64, other: &[(u32, [f64; 2])], along: &[f64], length: f64) -> SeamPair {
    let j = along
        .windows(2)
        .position(|w| f <= w[1])
        .unwrap_or(along.len() - 2);
    let span = along[j + 1] - along[j];
    let t = if span > 0.0 {
        ((f - along[j]) / span).clamp(0.0, 1.0)
    } else {
        0.0
    };
    const SNAP: f64 = 1.0e-6;
    let (vertices, t) = if t <= SNAP {
        ([vertex, other[j].0, other[j].0], 0.0)
    } else if t >= 1.0 - SNAP {
        ([vertex, other[j + 1].0, other[j + 1].0], 0.0)
    } else {
        ([vertex, other[j].0, other[j + 1].0], t)
    };
    SeamPair {
        vertices,
        t,
        length,
    }
}

/// The gap of each spring of `setup` at the positions `x` (slot order), metres: the distance
/// between the two sewn points.
pub fn seam_gaps<'a>(setup: &'a ClothSetup, x: &'a [Vec3]) -> impl Iterator<Item = f32> + 'a {
    setup
        .springs
        .iter()
        .map(move |s| spring_gap(s, [0, 1, 2].map(|c| x[s.v[c] as usize])).length())
}

/// The finer mesh of a piece that is laid and not simulated, and its first positions.
#[derive(Debug)]
pub struct Refined {
    pub piece: usize,
    pub mesh: Mesh,
    pub positions: Vec<Vec3>,
}

/// The times a laid piece's mesh is cut finer: edges of 2 cm become 5 mm.
const REFINES: usize = 2;

/// Gives each tailored collar (v2 ticket 35) a mesh of its own, finer than the drape's: the
/// solvers hold it where it starts, so it costs them nothing, and it is drawn as it is laid. The
/// sides that are sewn keep their vertices, so the garment is sewn to it as to the coarse one;
/// `seams` are moved to the new numbers. Put each mesh and its positions into its piece.
pub fn refine_laid(
    engine: &Engine,
    pieces: &[ClothPiece<'_>],
    seams: &mut [ClothSeam],
) -> Vec<Refined> {
    let mut all = Vec::new();
    for (index, cloth) in pieces.iter().enumerate() {
        let worn = engine.worn(cloth.piece);
        if worn.is_none_or(|w| w.collar != CollarKind::Tailored) {
            continue;
        }
        let mut mesh = cloth.mesh.clone();
        for _ in 0..REFINES {
            let mut sewn = std::collections::HashSet::new();
            for seam in seams.iter() {
                for side in [&seam.a, &seam.b].into_iter().filter(|s| s.piece == index) {
                    for w in side.vertices.windows(2) {
                        sewn.insert((w[0].min(w[1]), w[0].max(w[1])));
                    }
                }
            }
            let (fine, map) = mesh.refined(|a, b| sewn.contains(&(a.min(b), a.max(b))));
            for seam in seams.iter_mut() {
                for side in [&mut seam.a, &mut seam.b] {
                    if side.piece == index {
                        side.vertices.iter_mut().for_each(|v| *v = map[*v as usize]);
                    }
                }
            }
            mesh = fine;
        }
        let at = |mesh: &Mesh, v: u32| {
            let p = mesh.positions[v as usize];
            glam::DVec2::new(p.x, p.y)
        };
        // Each new vertex where the coarse mesh has its place of the pattern.
        let positions = (0..mesh.vertex_count() as u32)
            .map(|v| {
                let p = at(&mesh, v);
                let mut best = (f64::MAX, Vec3::ZERO);
                for t in &cloth.mesh.triangles {
                    let [a, b, c] = t.map(|i| at(cloth.mesh, i));
                    let den = (b - a).perp_dot(c - a);
                    let wb = (p - a).perp_dot(c - a) / den;
                    let wc = (b - a).perp_dot(p - a) / den;
                    let outside = (-wb).max(-wc).max(wb + wc - 1.0);
                    if outside < best.0 {
                        let [a, b, c] = t.map(|i| cloth.positions[i as usize]);
                        best = (outside, a + (b - a) * wb as f32 + (c - a) * wc as f32);
                    }
                }
                best.1
            })
            .collect();
        all.push(Refined {
            piece: index,
            mesh,
            positions,
        });
    }
    all
}

/// Takes out of `seams` the gorge of a tailored collar (v2 ticket 35): where it is sewn to the
/// turned part of a piece with a roll line. The drape holds a collar round the neck, which is not
/// where a lapel's gorge lies; sewn there, it pulled the lapels up. The collar is laid along the
/// gorge of the draped lapels instead.
pub fn free_gorge(engine: &Engine, pieces: &[ClothPiece<'_>], seams: &mut Vec<ClothSeam>) {
    let tailored = |i: usize| {
        engine
            .worn(pieces[i].piece)
            .is_some_and(|w| w.collar == CollarKind::Tailored)
    };
    seams.retain(|seam| {
        let garment = match (tailored(seam.a.piece), tailored(seam.b.piece)) {
            (true, false) => &seam.b,
            (false, true) => &seam.a,
            _ => return true,
        };
        let cloth = &pieces[garment.piece];
        let Some(piece) = engine.piece(cloth.piece) else {
            return true;
        };
        let geometry = piece.geometry();
        let Some(roll) = geometry
            .internal_lines
            .iter()
            .find(|l| piece.fold_angle(l.line).abs() >= 180.0)
        else {
            return true;
        };
        let (a, b) = (roll.path.start, roll.path.segments.last().map(|s| s.end()));
        let Some(b) = b else {
            return true;
        };
        let side = |x: f64, y: f64| (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x);
        let points = &cloth.mesh.positions;
        let n = points.len() as f64;
        let middle = side(
            points.iter().map(|p| p.x).sum::<f64>() / n,
            points.iter().map(|p| p.y).sum::<f64>() / n,
        );
        let at = points[garment.vertices[garment.vertices.len() / 2] as usize];
        side(at.x, at.y) * middle > 0.0
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn side(points: &[(f64, f64)], first: u32) -> Vec<(u32, [f64; 2])> {
        points
            .iter()
            .enumerate()
            .map(|(i, &(x, y))| (first + i as u32, [x, y]))
            .collect()
    }

    #[test]
    fn matching_sides_are_sewn_vertex_to_vertex() {
        // 300 mm and 330 mm, 4 vertices each: the difference is spread (10 mm per edge).
        let a = side(&[(0.0, 0.0), (100.0, 0.0), (200.0, 0.0), (300.0, 0.0)], 0);
        let b = side(
            &[(0.0, 50.0), (110.0, 50.0), (220.0, 50.0), (330.0, 50.0)],
            10,
        );
        let pairs = pair_sides(&a, &b);
        assert_eq!(pairs.len(), 4);
        for (i, pair) in pairs.iter().enumerate() {
            assert_eq!(pair.vertices, [i as u32, 10 + i as u32, 10 + i as u32]);
            assert_eq!(pair.t, 0.0);
        }
        // Ends hold half an edge, the others a whole one (the mean of the two sides).
        assert!((pairs[0].length - 0.0525).abs() < 1e-12);
        assert!((pairs[1].length - 0.105).abs() < 1e-12);
    }

    #[test]
    fn a_side_over_a_dart_has_no_length_where_it_jumps() {
        // 0 to 100 mm, a 20 mm dart, then 120 to 220 mm: as long as a 200 mm side.
        let a = side(&[(0.0, 0.0), (100.0, 0.0), (120.0, 0.0), (220.0, 0.0)], 0);
        let closed = closed_positions(a, &[1]);
        assert_eq!(closed[2].1, [100.0, 0.0]);
        assert_eq!(closed[3].1, [200.0, 0.0]);
        let b = side(&[(0.0, 50.0), (100.0, 50.0), (200.0, 50.0)], 10);
        let pairs = pair_sides(&closed, &b);
        // The two legs' ends are sewn to the same place: the middle of B.
        assert_eq!(pairs[1].vertices, [1, 11, 11]);
        assert_eq!(pairs[2].vertices, [2, 11, 11]);
        assert_eq!(pairs[3].vertices, [3, 12, 12]);
    }

    #[test]
    fn other_sides_are_sewn_by_the_fraction_of_their_length() {
        let a = side(&[(0.0, 0.0), (150.0, 0.0), (300.0, 0.0)], 0);
        let b = side(&[(0.0, 0.0), (100.0, 0.0), (200.0, 0.0), (300.0, 0.0)], 10);
        let pairs = pair_sides(&a, &b);
        // A's three vertices on B (the middle one half way between B's 2nd and 3rd), then B's
        // two inner vertices on A.
        assert_eq!(pairs.len(), 5);
        assert_eq!(pairs[0].vertices, [0, 10, 10]);
        assert_eq!(pairs[1].vertices, [1, 11, 12]);
        assert!((pairs[1].t - 0.5).abs() < 1e-12);
        assert_eq!(pairs[2].vertices, [2, 13, 13]);
        assert_eq!(pairs[3].vertices, [11, 0, 1]);
        assert!((pairs[3].t - 2.0 / 3.0).abs() < 1e-12);
        assert_eq!(pairs[4].vertices, [12, 1, 2]);
        assert!((pairs[4].t - 1.0 / 3.0).abs() < 1e-12);
    }
}
