//! A piece made from a template (v2 ticket 01, `design.rs`), and the test that tells whether an
//! edit changed what the template makes.

use super::darts::Dart;
use super::pleats::Pleat;
use super::{
    Allowance, Curve, Grainline, Notch, OutlineSegment, Piece, check_polygon, polygon_area,
};
use crate::error::CommandError;
use crate::geometry::Point;
use crate::id::{IdSource, PieceId, PointId};
use crate::template::DraftedPiece;

/// Two positions are the same after a move if they differ by the move within this, mm.
const MOVE_TOLERANCE: f64 = 1e-6;

impl Piece {
    /// The piece of a drafted template piece (mm, clockwise on the screen): its outline points
    /// with new IDs, its curves, fold, darts (v2 ticket 06), seam allowances, notches, grain and
    /// placement. Returns the
    /// piece and the IDs of its outline points, in the order of the drafted points. The design
    /// gives the fabric.
    pub(crate) fn drafted(
        id: PieceId,
        name: String,
        drafted: &DraftedPiece,
        ids: &mut IdSource,
    ) -> Result<(Piece, Vec<PointId>), CommandError> {
        let positions: Vec<Point> = drafted.points.iter().map(|(_, p)| *p).collect();
        check_polygon(&positions)?;
        if polygon_area(&positions) <= 0.0 {
            // The evaluator gives clockwise outlines; a piece keeps its points' order.
            return Err(CommandError::NoArea);
        }
        let n = positions.len();
        let point_ids: Vec<PointId> = (0..n).map(|_| ids.point()).collect();
        let outline = (0..n)
            .map(|i| OutlineSegment {
                start: point_ids[i],
                curve: match drafted.curves[i] {
                    None => Curve::Line,
                    Some((c1, c2)) => {
                        let (a, b) = (positions[i], positions[(i + 1) % n]);
                        Curve::Cubic {
                            ctrl1: Point::new(c1.x - a.x, c1.y - a.y),
                            ctrl2: Point::new(c2.x - b.x, c2.y - b.y),
                        }
                    }
                },
            })
            .collect();
        let notches = drafted
            .notches
            .iter()
            .map(|&(segment, fraction)| Notch::new(ids.notch(), point_ids[segment], fraction))
            .collect();
        let mut piece = Piece {
            id,
            name,
            points: point_ids.iter().copied().zip(positions).collect(),
            outline,
            internal_lines: Vec::new(),
            notches,
            grainline: Grainline::default(),
            mesh_edge_length: drafted
                .mesh_edge
                .unwrap_or(crate::mesh_edge::DEFAULT_MESH_EDGE_LENGTH),
            placement: drafted.placement.clone(),
            fold: drafted.fold.map(|i| point_ids[i]),
            allowance: Allowance::default(),
            fabric: None,
            darts: Vec::new(),
            pleats: Vec::new(),
            layer: drafted.layer,
            print: None,
            traced_from: Vec::new(),
            interfacing_not_draped: drafted.interfacing_not_draped,
            lining: false,
            interfacing: drafted.interfacing,
            interfaced_edges: Vec::new(),
            steps: Default::default(),
            bends: Default::default(),
        };
        piece.darts = drafted
            .darts
            .iter()
            .map(|dart| Dart::new(ids.dart(), dart.map(|i| point_ids[i])))
            .collect();
        let lines = drafted.lines.iter().zip(&drafted.line_folds);
        for ((line, &fold), &turned) in lines.zip(&drafted.line_turned) {
            let points: Vec<PointId> = line.iter().map(|_| ids.point()).collect();
            let id = ids.line();
            piece.add_internal_line(id, line, &points)?;
            if fold != 0.0 {
                piece.set_fold_angle(&[id].into(), fold)?;
            }
            if turned {
                piece.set_turned(id);
            }
        }
        piece.pleats = drafted
            .pleats
            .iter()
            .map(|pleat| {
                let points = pleat.points.iter().map(|&i| point_ids[i]).collect();
                Pleat::new(
                    ids.pleat(),
                    pleat.kind,
                    points,
                    pleat.length,
                    pleat.reverse,
                    pleat.pressed,
                )
            })
            .collect();
        for &(segment, width, weight) in &drafted.strips {
            let n = point_ids.len();
            piece.set_strip(
                point_ids[segment],
                point_ids[(segment + 1) % n],
                Some((width, weight)),
            );
        }
        for strip in &mut piece.interfaced_edges {
            strip.not_draped = drafted.interfacing_not_draped;
        }
        piece.set_allowance_width(drafted.allowance);
        for &(segment, width) in &drafted.segment_allowances {
            piece.set_segment_allowance(point_ids[segment], Some(width));
        }
        for &(segment, ratio) in &drafted.segment_elastics {
            piece.set_segment_elastic(point_ids[segment], Some(ratio));
        }
        piece.set_grain_angle(drafted.grain)?;
        // The same checks as a piece of a file: a template with a wrong fold or allowance is an
        // error, not a panic later.
        piece
            .check_loaded()
            .map_err(|_| CommandError::PointNotValid)?;
        Ok((piece, point_ids))
    }

    /// Moves the whole piece by `delta` (mm): its points and a drawn grainline.
    pub(crate) fn translate(&mut self, delta: Point) {
        for p in self.points.values_mut() {
            *p = Point::new(p.x + delta.x, p.y + delta.y);
        }
        let all = self.outline.iter().map(|s| s.start).collect();
        self.move_grainline_with(&all, delta);
    }

    /// True if `other` is this piece, moved maybe, with other values only where a design keeps
    /// them when it makes its pieces again (`design.rs`): the name, the placement, the fabric, the
    /// mesh edge length and the layer. Any other edit (a point, a curve, a line, a notch, the
    /// grain, the fold, the seam allowance, a dart or a pleat) detaches the design.
    pub(crate) fn same_drafted_part(&self, other: &Piece) -> bool {
        let Some(delta) = self
            .points
            .iter()
            .next()
            .zip(other.points.iter().next())
            .map(|((_, a), (_, b))| Point::new(b.x - a.x, b.y - a.y))
        else {
            return self.points.is_empty() && other.points.is_empty();
        };
        let moved = |a: Point, b: Point| {
            (b.x - a.x - delta.x).abs() <= MOVE_TOLERANCE
                && (b.y - a.y - delta.y).abs() <= MOVE_TOLERANCE
        };
        let same_grain_placement = match (self.grainline.placement(), other.grainline.placement()) {
            (None, None) => true,
            (Some(a), Some(b)) => a.length == b.length && moved(a.center, b.center),
            _ => false,
        };
        self.points.len() == other.points.len()
            && self
                .points
                .iter()
                .zip(&other.points)
                .all(|((ia, a), (ib, b))| ia == ib && moved(*a, *b))
            && self.outline == other.outline
            && self.internal_lines == other.internal_lines
            && self.notches == other.notches
            && self.grainline.angle() == other.grainline.angle()
            && same_grain_placement
            && self.fold == other.fold
            && self.allowance == other.allowance
            && self.darts == other.darts
            && self.pleats == other.pleats
            && self.steps == other.steps
            && self.bends == other.bends
    }
}
