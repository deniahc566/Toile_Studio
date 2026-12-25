//! Lining (v2 ticket 27): pieces made from the garment's own, in a light fabric of their own,
//! hanging inside it.
//!
//! A template says which of its pieces have a lining (`"lining": {"sewn": ["waist"], "hem":
//! "hem"}`): the edges where the lining is sewn to its piece, and the hem. A design that asks
//! for one ([`Lining`] in its recipe) gets, for each such piece, the same drafted piece again
//! with the same darts and pleats: its hem `shorter` above the garment's and narrower at the
//! sides, placed
//! [`BEHIND`] nearer to the body, sewn to its piece on the named edges and to the other lining
//! pieces as the garment's pieces are sewn to each other. The lining is drafted with the
//! garment, so it follows every change of the design and every size.

use serde::{Deserialize, Serialize};

use crate::geometry::Point;
use crate::template::{Drafted, DraftedPiece, DraftedSeam, DraftedSide};

/// The library fabric of a new lining.
pub const LINING_FABRIC: &str = "polyester-taffeta";
/// What a lining's key has after its piece's.
pub const LINING_SUFFIX: &str = "Lining";
/// The hem of a new lining is this much above the garment's, mm.
pub const DEFAULT_SHORTER: f64 = 30.0;
/// The range of [`Lining::shorter`], mm.
pub const MIN_SHORTER: f64 = 0.0;
pub const MAX_SHORTER: f64 = 200.0;
/// How far inside its piece a lining is placed on the body, mm.
const BEHIND: f64 = 4.0;
/// A lining's hem is this much narrower at each flared side, mm: cut with less flare than its
/// piece, so that it does not reach past it at the side.
const TAPER: f64 = 10.0;
/// The hem does not take more than this share of the edge beside it.
const MOST_OF_SIDE: f64 = 0.8;

/// The lining of a design (file version 24, in the recipe).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lining {
    /// How much shorter than the garment at the hem, mm.
    pub shorter: f64,
    /// Its fabric.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fabric: Option<crate::id::FabricId>,
}

/// What a drafted piece says about its lining.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DraftedLining {
    /// The edges where the lining is sewn to the piece: outline indices, from and to.
    pub sewn: Vec<(usize, usize)>,
    /// The points of the hem edge, in order, and the point of the outline past each end.
    pub hem: Vec<usize>,
}

/// Moves the hem of a drafted piece up by `by` mm, its ends staying on the edges beside it.
fn shorten(piece: &mut DraftedPiece, hem: &[usize], by: f64) {
    let n = piece.points.len();
    let (Some(&first), Some(&last)) = (hem.first(), hem.last()) else {
        return;
    };
    let at = |i: usize| piece.points[i].1;
    // The edges beside the hem: from each end to the outline point past it.
    let beside = [(first, (first + n - 1) % n), (last, (last + 1) % n)];
    let by = beside.iter().fold(by, |by, &(end, past)| {
        let room = at(end).y - at(past).y;
        if room > 0.0 {
            by.min(room * MOST_OF_SIDE)
        } else {
            by
        }
    });
    let ends = [(beside[0], last), (beside[1], first)].map(|((end, past), other)| {
        let (e, p) = (at(end), at(past));
        let room = e.y - p.y;
        let mut x = if room > 0.0 {
            e.x + (p.x - e.x) * by / room
        } else {
            e.x
        };
        // A flared side: in, toward the other end of the hem.
        if (e.x - p.x).abs() > 1.0 {
            x += TAPER.copysign(at(other).x - e.x);
        }
        (end, Point::new(x - e.x, -by))
    });
    let moved: Vec<(usize, Point)> = hem
        .iter()
        .map(|&i| {
            let delta = ends
                .iter()
                .find(|(end, _)| *end == i)
                .map_or(Point::new(0.0, -by), |&(_, d)| d);
            (i, delta)
        })
        .collect();
    let delta_of = |i: usize| moved.iter().find(|m| m.0 == i).map(|m| m.1);
    let add = |p: Point, d: Point| Point::new(p.x + d.x, p.y + d.y);
    for segment in 0..n {
        let (from, to) = (delta_of(segment), delta_of((segment + 1) % n));
        if let Some((c1, c2)) = &mut piece.curves[segment] {
            if let Some(d) = from {
                *c1 = add(*c1, d);
            }
            if let Some(d) = to {
                *c2 = add(*c2, d);
            }
        }
    }
    for (i, d) in moved {
        piece.points[i].1 = add(piece.points[i].1, d);
    }
}

/// The lining of one drafted piece.
fn lining_of(piece: &DraftedPiece, shorter: f64) -> DraftedPiece {
    let mut lining = piece.clone();
    lining.key = format!("{}{LINING_SUFFIX}", piece.key);
    lining.piece = format!("{}{LINING_SUFFIX}", piece.piece);
    lining.fabric = Some(LINING_FABRIC.to_owned());
    lining.interfacing = None;
    lining.strips.clear();
    lining.lines.clear();
    lining.lining = None;
    lining.lines_piece = Some(piece.key.clone());
    if let Some(placement) = &mut lining.placement {
        placement.offset = (placement.offset - BEHIND).max(0.0);
    }
    if let Some(of) = &piece.lining {
        shorten(&mut lining, &of.hem, shorter);
    }
    lining
}

/// Adds the lining of a garment to its draft. A garment without a piece that takes one is not
/// changed.
pub(crate) fn add(drafted: &mut Drafted, shorter: f64) {
    let own = drafted.pieces.len();
    // The index of each lined piece's lining.
    let mut of: Vec<Option<usize>> = vec![None; own];
    for (i, at) in of.iter_mut().enumerate() {
        if drafted.pieces[i].lining.is_none() {
            continue;
        }
        let lining = lining_of(&drafted.pieces[i], shorter);
        *at = Some(drafted.pieces.len());
        drafted.pieces.push(lining);
    }
    let lined = |side: &DraftedSide| {
        let piece = of[side.piece]?;
        side.line
            .is_none()
            .then_some(DraftedSide { piece, ..*side })
    };
    // The lining's own seams, as the garment's.
    let mut seams: Vec<DraftedSeam> = drafted
        .seams
        .iter()
        .filter_map(|seam| {
            Some(DraftedSeam {
                a: lined(&seam.a)?,
                b: lined(&seam.b)?,
                ..*seam
            })
        })
        .collect();
    // And each lining to its piece.
    for (i, lining) in of.iter().enumerate() {
        let (Some(lining), Some(spec)) = (*lining, &drafted.pieces[i].lining) else {
            continue;
        };
        for &(from, to) in &spec.sewn {
            let side = |piece| DraftedSide {
                piece,
                from,
                to,
                mirrored: false,
                forward: true,
                line: None,
            };
            seams.push(DraftedSeam {
                a: side(lining),
                b: side(i),
                ease: None,
                closure: false,
            });
        }
    }
    drafted.seams.extend(seams);
}

#[cfg(test)]
mod tests;
