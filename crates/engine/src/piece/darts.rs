//! Darts (ticket 47): a V cut into a piece from an edge. In 3D its two legs are sewn to each
//! other, so the flat piece takes a shape (a bust dart, a waist dart).
//!
//! A dart is three outline points that follow each other: `start` and `end` on the edge, and the
//! `apex` inside the piece; its two legs are the outline segments `start → apex` and
//! `apex → end`. They are real outline points and segments, so the mesh, the seam allowance, the
//! canvas, the hit tests and the export see the legs as any other edge, and the Select tool can
//! drag the apex. The dart's numbers come from its points ([`DartShape`]): its edge is the
//! straight line from the outline point before `start` to the point after `end`, its position is
//! the distance along that line from the edge's start to the middle of the dart, its width the
//! distance between the two legs on the edge, its length the distance from that middle to the
//! apex, and its angle the turn of the apex from the line square to the edge (positive toward the
//! edge's end). `setDart` puts the three points where the numbers say, on the edge line.
//!
//! Rules:
//! - A dart is added on a straight outline segment (not the fold segment), and it fits on it: its
//!   legs end at least [`EDGE_MARGIN`] from the ends of the segment, and the legs and the apex are
//!   inside the piece (they cross no edge).
//! - An edit that takes its three points out of order (a point added on a leg, a dart point
//!   deleted) removes the dart in the same command (the points stay: no longer sewn); the app says
//!   so. An edit that moves a dart point keeps the dart: its numbers follow.
//! - `deleteDartsAndPleats` closes the dart: its three points go and the edge is one segment again.
//! - In 3D (`crate::darts`, [`Piece::dart_seams`]): the leg `start → apex` is sewn to the leg
//!   `end → apex`, `start` to `end` and the apex to itself, as a seam of the piece with itself. A
//!   seam of the project over the dart's edge skips the legs.
//!
//! What darts share with pleats (the run of outline points, its edge, settle, load, delete) is in
//! `piece/runs.rs`.
//!
//! File format (version 12): `"darts": [{ "id": 20, "start": 17, "apex": 18, "end": 19 }]` on a
//! piece, written only for a piece with darts.

use serde::{Deserialize, Serialize};

use super::runs::{EDGE_MARGIN, EdgeLine};
use super::{Piece, SegmentAt};
use crate::darts::DartValue;
use crate::error::CommandError;
use crate::geometry::Point;
use crate::id::{DartId, IdSource, PointId};
/// The range of a dart's width, mm.
pub const DART_WIDTH: [f64; 2] = [1.0, 300.0];
/// The range of a dart's length, mm.
pub const DART_LENGTH: [f64; 2] = [5.0, 1000.0];
/// The range of a dart's angle, degrees.
pub const DART_ANGLE: [f64; 2] = [-75.0, 75.0];

/// One dart. File format: `{ "id": 20, "start": 17, "apex": 18, "end": 19 }`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Dart {
    id: DartId,
    /// The outline point where the first leg leaves the edge.
    start: PointId,
    /// The tip of the dart, inside the piece.
    apex: PointId,
    /// The outline point where the second leg comes back to the edge.
    end: PointId,
}

impl Dart {
    /// A dart of three outline points in outline order: start, apex, end.
    pub(super) fn new(id: DartId, [start, apex, end]: [PointId; 3]) -> Self {
        Self {
            id,
            start,
            apex,
            end,
        }
    }

    pub fn id(&self) -> DartId {
        self.id
    }

    pub fn start(&self) -> PointId {
        self.start
    }

    pub fn apex(&self) -> PointId {
        self.apex
    }

    pub fn end(&self) -> PointId {
        self.end
    }

    /// The three points in outline order.
    pub fn points(&self) -> [PointId; 3] {
        [self.start, self.apex, self.end]
    }
}

/// The numbers of a dart, as `addDart` and `setDart` take them (mm and degrees).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DartSize {
    /// From the edge's start along the edge to the middle of the dart.
    pub position: f64,
    /// Between the two legs on the edge.
    pub width: f64,
    /// From the middle of the dart on the edge to the apex.
    pub length: f64,
    /// The turn of the apex from the line square to the edge, positive toward the edge's end.
    pub angle: f64,
}

/// What a dart is now: its edge and numbers, from its points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DartShape {
    pub edge: EdgeLine,
    pub size: DartSize,
    /// The middle of the dart on the edge line, mm.
    pub middle: Point,
    /// The positions of the three points, mm.
    pub start: Point,
    pub apex: Point,
    pub end: Point,
}

impl DartSize {
    /// Checks the numbers that do not need the piece: a width, a length and an angle in their
    /// ranges.
    pub(crate) fn check(&self) -> Result<(), CommandError> {
        if !self.position.is_finite() {
            return Err(CommandError::NotOnSegment);
        }
        DartValue::Width.check(self.width)?;
        DartValue::Length.check(self.length)?;
        DartValue::Angle.check(self.angle)
    }

    /// Where the three points go on `edge`: start, apex, end.
    pub fn points_on(&self, edge: &EdgeLine) -> [Point; 3] {
        let half = 0.5 * self.width;
        let (sin, cos) = self.angle.to_radians().sin_cos();
        let start = edge.at(self.position - half, 0.0);
        let end = edge.at(self.position + half, 0.0);
        let apex = edge.at(self.position + self.length * sin, self.length * cos);
        [start, apex, end]
    }
}

impl EdgeLine {
    /// The length (mm) and the angle (degrees) of a dart whose middle is `position` on this edge
    /// and whose apex is at `apex`, as [`DartSize`] has them (not within their ranges).
    pub fn dart_size(&self, position: f64, apex: Point) -> (f64, f64) {
        let (across, into) = (self.along_of(apex) - position, self.depth_of(apex));
        (across.hypot(into), across.atan2(into).to_degrees())
    }
}

impl Piece {
    /// The darts, in the order they were added.
    pub fn darts(&self) -> &[Dart] {
        &self.darts
    }

    pub fn dart(&self, id: DartId) -> Option<&Dart> {
        self.darts.iter().find(|dart| dart.id == id)
    }

    /// The edge and the numbers of a dart, or `None` if its points are not in order on the
    /// outline or its edge has no length.
    pub fn dart_shape(&self, dart: &Dart) -> Option<DartShape> {
        self.dart_shape_with(dart, self.clockwise())
    }

    /// [`Piece::dart_shape`] with the outline's winding ([`Piece::clockwise`]).
    fn dart_shape_with(&self, dart: &Dart, clockwise: bool) -> Option<DartShape> {
        let edge = self.run_edge(&dart.points(), clockwise)?;
        let [start, apex, end] = dart.points().map(|id| self.points[&id]);
        let (s1, s2) = (edge.along_of(start), edge.along_of(end));
        let position = 0.5 * (s1 + s2);
        let middle = edge.at(position, 0.0);
        let (length, angle) = edge.dart_size(position, apex);
        Some(DartShape {
            edge,
            size: DartSize {
                position,
                width: s2 - s1,
                length,
                angle,
            },
            middle,
            start,
            apex,
            end,
        })
    }

    /// The darts with their shapes (those whose points are in order).
    pub fn dart_shapes(&self) -> impl Iterator<Item = (&Dart, DartShape)> + '_ {
        let clockwise = self.clockwise();
        self.darts
            .iter()
            .filter_map(move |dart| Some((dart, self.dart_shape_with(dart, clockwise)?)))
    }

    /// Adds the dart `id` on the straight outline segment that starts at `segment`, with the
    /// numbers of `size`: three new points (from `ids`: start, end, apex). The caller checks the
    /// piece after it.
    pub(crate) fn add_dart(
        &mut self,
        id: DartId,
        segment: PointId,
        size: DartSize,
        ids: &mut IdSource,
    ) -> Result<(), CommandError> {
        size.check()?;
        let index = self
            .segment_index(segment)
            .ok_or(CommandError::SegmentNotFound(segment))?;
        self.check_edge_segment(index)?;
        let n = self.outline.len();
        let edge = self
            .edge_line(segment, self.outline[(index + 1) % n].start)
            .ok_or(CommandError::NotOnSegment)?;
        let positions = fit_dart(self, &edge, &size)?;
        let (start, end, apex) = (ids.point(), ids.point(), ids.point());
        let first = size.position - 0.5 * size.width;
        // The edge cut at the two legs (the notches keep their places), then the apex between.
        self.insert_point(SegmentAt::Outline(index), first / edge.length, start)?;
        self.insert_point(
            SegmentAt::Outline(index + 1),
            size.width / (edge.length - first),
            end,
        )?;
        self.insert_point(SegmentAt::Outline(index + 1), 0.5, apex)?;
        self.points.insert(apex, positions[1]);
        self.points.insert(start, positions[0]);
        self.points.insert(end, positions[2]);
        // A notch in the opening of the dart goes to the nearer end of the opening on the edge.
        for notch in &mut self.notches {
            if notch.segment() == start {
                notch.put(segment, 1.0);
            } else if notch.segment() == apex {
                notch.put(end, 0.0);
            }
        }
        self.darts.push(Dart::new(id, [start, apex, end]));
        Ok(())
    }

    /// Puts the points of the dart `id` where `size` says, on its edge line. True if a point
    /// moved.
    pub(crate) fn set_dart(&mut self, id: DartId, size: DartSize) -> Result<bool, CommandError> {
        size.check()?;
        let dart = *self.dart(id).ok_or(CommandError::DartNotFound(id))?;
        let shape = self
            .dart_shape(&dart)
            .ok_or(CommandError::DartNotFound(id))?;
        // Checked against the piece without this dart (its edge one straight line).
        let mut probe = self.clone();
        probe.close_runs(&[dart.points().to_vec()])?;
        let positions = fit_dart(&probe, &shape.edge, &size)?;
        Ok(self.move_close(&dart.points(), &positions))
    }
}

/// The positions of a dart's three points on `edge` (start, apex, end) if it fits on the edge
/// and inside `piece` (a piece without this dart).
fn fit_dart(piece: &Piece, edge: &EdgeLine, size: &DartSize) -> Result<[Point; 3], CommandError> {
    let half = 0.5 * size.width;
    if size.position - half < EDGE_MARGIN || size.position + half > edge.length - EDGE_MARGIN {
        return Err(CommandError::NotOnSegment);
    }
    let [start, apex, end] = size.points_on(edge);
    let clear = piece.full_path().distance_to(apex, 0.01) >= EDGE_MARGIN;
    if !(clear && piece.chord_inside(start, apex) && piece.chord_inside(apex, end)) {
        return Err(CommandError::DartOutside);
    }
    Ok([start, apex, end])
}
