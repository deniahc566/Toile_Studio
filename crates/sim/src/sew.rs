//! Seams in the simulation (ticket 16): the seams of the pattern pull the pieces together and
//! hold them sewn.
//!
//! - **Which seams.** [`cloth_seams`] reads the project's seams (`Engine::seams`) and keeps those
//!   whose two sides are on pieces of the cloth (pieces placed on the avatar that have a current
//!   mesh). A seam whose span no longer resolves is left out (the engine removes it after the next
//!   command). Nothing derived from seams is saved.
//! - **Which vertices.** The meshes of the two sides have the same number of vertices along the
//!   seam (`toile_mesher::mesh_inputs`). Each side is the list of its mesh vertices in its sewing
//!   direction (side A from `a.from` to `a.to`, side B from `b.to` to `b.from`, or `b.from` to
//!   `b.to` if `reversed`), so the starts are sewn together, and the ends.
//! - **Pairs.** [`pair_sides`]: with as many vertices on each side, the k-th vertex of A is sewn to
//!   the k-th vertex of B (they are at about the same fraction of their sides' lengths, so a length
//!   difference is spread along the seam); otherwise (a segment in two seams that cannot both
//!   match) each vertex is sewn to the place at the same fraction of the other side's length.
//! - **Springs.** One [`crate::Spring`] per pair, with a zero rest length: its stiffness starts
//!   far too soft to move the cloth ([`SEAM_START`] × the full stiffness) and, after each step,
//!   rises (doubling every [`SEAM_DOUBLING`] s, [`seam_ramp`]) while its gap is more than
//!   [`SEAM_CLOSED`] and closes slower than [`SEAM_SPEED`], up to the full stiffness
//!   ([`SEAM_STIFFNESS`] per metre of seam). So the seams pull the pieces together at about that
//!   speed, and each part of a seam becomes as stiff as it must be to stay closed. A ramp on time
//!   alone (doubling while open) pulled the sample bodice's seams shut in 11 frames with vertices
//!   at 7 m/s, which crumpled the cloth near the hem for good (6 times the elastic energy at
//!   rest). The colouring of [`crate::ClothSetup::sewn`] keeps the two ends of a spring in
//!   different colours.
//! - **Pins** ([`unpin_sewn`]): a piece sewn to another piece of the cloth loses its pins. The
//!   seams hold the garment together and the body holds it up (a bodice rests on the shoulders).
//!   Its vertices start each step without gravity (`gravity_start` 0), as a pinned piece's do: the
//!   garment is supported, and supported cloth that starts with gravity jitters (`cpu.rs`); with
//!   1, the sample bodice kept moving at about 0.1 m/s rms and never came to rest. A piece with
//!   no seam to another piece keeps its pins: alone it would slide off the body (ticket 15). A
//!   seam between two edges of one piece (a dart) does not take the pins off.

use glam::Vec3;
use toile_engine::{EdgeSpan, Engine, SeamId};
use toile_mesher::{span_segments, span_vertices};

use crate::energy::spring_gap;
use crate::params::SimParams;
use crate::setup::{ClothPiece, ClothSetup};

/// The full stiffness of the seam springs per metre of seam, N/m²: a seam that carries a line
/// load of 10 N/m (cloth pulled tight round the body) opens 0.1 mm at most.
pub const SEAM_STIFFNESS: f32 = 1.0e5;
/// The stiffness a seam spring starts with, as a share of its full stiffness: far too soft to
/// move the cloth (a cloth vertex's inertia in one step, `m / h²`, is a few N/m).
pub const SEAM_START: f32 = 1.0e-5;
/// How fast the stiffness of an open seam rises: it doubles in this many seconds.
pub const SEAM_DOUBLING: f32 = 0.02;
/// An open seam's stiffness rises only while its gap closes slower than this, m/s: the seams pull
/// the pieces together at about this speed, not with a jerk.
pub const SEAM_SPEED: f32 = 0.5;
/// A seam is closed (its edges have met) where its gap is at most this, metres.
pub const SEAM_CLOSED: f32 = 5.0e-4;

/// The numbers of the seams' stiffness ramp for one step of `params`
/// ([`crate::energy::sew_stiffness`]): the growth factor of one step, the closed gap (m), the
/// closing speed in one step (m) and 0. Computed once on the CPU and given to the GPU (in the
/// params uniform), so the two solvers use the same numbers.
pub fn seam_ramp(params: &SimParams) -> [f32; 4] {
    let h = params.step();
    [
        2.0f32.powf(h / SEAM_DOUBLING),
        SEAM_CLOSED,
        SEAM_SPEED * h,
        0.0,
    ]
}

/// One side of a seam in the cloth.
#[derive(Debug, Clone, PartialEq)]
pub struct SewnSide {
    /// The piece: an index into the pieces of the cloth.
    pub piece: usize,
    /// Its mesh vertices along the seam, in the side's sewing direction.
    pub vertices: Vec<u32>,
}

/// One seam between pieces of the cloth.
#[derive(Debug, Clone, PartialEq)]
pub struct ClothSeam {
    pub seam: SeamId,
    pub a: SewnSide,
    pub b: SewnSide,
}

/// The seams of the open project whose two sides are on `pieces` (the pieces of the cloth, with
/// the meshes that `toile_mesher::mesh_inputs` made: matching vertices). A seam whose span does
/// not resolve, or whose vertices are not on the mesh, is left out.
pub fn cloth_seams(engine: &Engine, pieces: &[ClothPiece<'_>]) -> Vec<ClothSeam> {
    let side = |span: &EdgeSpan, against: bool| -> Option<SewnSide> {
        let index = pieces.iter().position(|p| p.piece == span.piece)?;
        let piece = engine.piece(span.piece)?;
        let segments = span_segments(piece, &piece.geometry(), span)?;
        let mut vertices = span_vertices(pieces[index].mesh, &segments)?;
        if against {
            vertices.reverse();
        }
        Some(SewnSide {
            piece: index,
            vertices,
        })
    };
    engine
        .seams()
        .iter()
        .filter_map(|seam| {
            Some(ClothSeam {
                seam: seam.id,
                a: side(&seam.a, false)?,
                // Side B runs against its outline order unless the seam is reversed.
                b: side(&seam.b, !seam.reversed)?,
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
fn measure(side: &[(u32, [f64; 2])]) -> (Vec<f64>, Vec<f64>) {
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
