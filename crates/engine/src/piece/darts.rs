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
//! - `deleteDarts` closes the dart: its three points go and the edge is one segment again.
//! - In 3D (`crate::darts`, [`Piece::dart_seams`]): the leg `start → apex` is sewn to the leg
//!   `end → apex`, `start` to `end` and the apex to itself, as a seam of the piece with itself. A
//!   seam of the project over the dart's edge skips the legs ([`Piece::intake_segments`]).
//!
//! File format (version 12): `"darts": [{ "id": 20, "start": 17, "apex": 18, "end": 19 }]` on a
//! piece, written only for a piece with darts.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::{Curve, Piece, SegmentAt};
use crate::error::CommandError;
use crate::geometry::Point;
use crate::id::{DartId, IdSource, PointId};

/// A dart or a pleat ends at least this far from the ends of its edge, mm; a dart's apex is at
/// least this far from the other edges.
pub const EDGE_MARGIN: f64 = 1.0;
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

/// The straight line of an edge between two outline points, and its frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EdgeLine {
    /// The outline points at its two ends: the start of the edge and its end.
    pub from: PointId,
    pub to: PointId,
    /// The position of `from`, mm.
    pub origin: Point,
    /// The unit direction from `from` to `to`.
    pub along: Point,
    /// The unit normal into the piece.
    pub inward: Point,
    /// The distance from `from` to `to`, mm.
    pub length: f64,
}

impl EdgeLine {
    /// The point at `s` mm along the line and `depth` mm into the piece.
    pub fn at(&self, s: f64, depth: f64) -> Point {
        Point::new(
            self.origin.x + self.along.x * s + self.inward.x * depth,
            self.origin.y + self.along.y * s + self.inward.y * depth,
        )
    }

    /// The distance of `p` along the line from `from`, mm.
    pub fn along_of(&self, p: Point) -> f64 {
        (p.x - self.origin.x) * self.along.x + (p.y - self.origin.y) * self.along.y
    }

    /// The distance of `p` into the piece from the line, mm.
    pub fn depth_of(&self, p: Point) -> f64 {
        (p.x - self.origin.x) * self.inward.x + (p.y - self.origin.y) * self.inward.y
    }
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
        use crate::darts::DartValue;
        let within =
            |value: f64, [min, max]: [f64; 2]| value.is_finite() && (min..=max).contains(&value);
        if !self.position.is_finite() {
            return Err(CommandError::NotOnSegment);
        }
        if !within(self.width, DART_WIDTH) {
            return Err(CommandError::DartValueNotValid(DartValue::Width));
        }
        if !within(self.length, DART_LENGTH) {
            return Err(CommandError::DartValueNotValid(DartValue::Length));
        }
        if !within(self.angle, DART_ANGLE) {
            return Err(CommandError::DartValueNotValid(DartValue::Angle));
        }
        Ok(())
    }

    /// Where the three points go on `edge`: start, apex, end.
    fn points_on(&self, edge: &EdgeLine) -> [Point; 3] {
        let half = 0.5 * self.width;
        let (sin, cos) = self.angle.to_radians().sin_cos();
        let start = edge.at(self.position - half, 0.0);
        let end = edge.at(self.position + half, 0.0);
        let apex = edge.at(self.position + self.length * sin, self.length * cos);
        [start, apex, end]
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

    /// The dart that has this outline point, if any.
    pub fn dart_of_point(&self, point: PointId) -> Option<&Dart> {
        self.darts
            .iter()
            .find(|dart| dart.points().contains(&point))
    }

    /// The straight line of the edge from the outline point `from` to `to` and its frame, or
    /// `None` if they are not outline points or are at the same place.
    pub fn edge_line(&self, from: PointId, to: PointId) -> Option<EdgeLine> {
        self.segment_index(from)?;
        self.segment_index(to)?;
        let (a, b) = (self.point(from)?, self.point(to)?);
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let length = dx.hypot(dy);
        if !(length > 0.0 && length.is_finite()) {
            return None;
        }
        let along = Point::new(dx / length, dy / length);
        // The inside is on the right of the direction of travel of a clockwise outline (y down).
        let side = if self.path().signed_area() >= 0.0 {
            1.0
        } else {
            -1.0
        };
        Some(EdgeLine {
            from,
            to,
            origin: a,
            along,
            inward: Point::new(-along.y * side, along.x * side),
            length,
        })
    }

    /// The outline points just before and just after a run of outline points that follow each
    /// other in outline order, or `None` if they do not (or the run leaves no other point).
    pub(crate) fn run_ends(&self, run: &[PointId]) -> Option<(PointId, PointId)> {
        let n = self.outline.len();
        let first = self.segment_index(*run.first()?)?;
        if run.len() + 1 > n {
            return None;
        }
        let follows = run
            .iter()
            .enumerate()
            .all(|(k, &point)| self.outline[(first + k) % n].start == point);
        follows.then(|| {
            (
                self.outline[(first + n - 1) % n].start,
                self.outline[(first + run.len()) % n].start,
            )
        })
    }

    /// The edge and the numbers of a dart, or `None` if its points are not in order on the
    /// outline or its edge has no length.
    pub fn dart_shape(&self, dart: &Dart) -> Option<DartShape> {
        let (from, to) = self.run_ends(&dart.points())?;
        let edge = self.edge_line(from, to)?;
        let [start, apex, end] = dart.points().map(|id| self.points[&id]);
        let (s1, s2) = (edge.along_of(start), edge.along_of(end));
        let position = 0.5 * (s1 + s2);
        let middle = edge.at(position, 0.0);
        let (across, into) = (edge.along_of(apex) - position, edge.depth_of(apex));
        Some(DartShape {
            edge,
            size: DartSize {
                position,
                width: s2 - s1,
                length: across.hypot(into),
                angle: across.atan2(into).to_degrees(),
            },
            middle,
            start,
            apex,
            end,
        })
    }

    /// The darts with their shapes (those whose points are in order).
    pub fn dart_shapes(&self) -> impl Iterator<Item = (&Dart, DartShape)> + '_ {
        self.darts
            .iter()
            .filter_map(|dart| Some((dart, self.dart_shape(dart)?)))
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
        self.darts.push(Dart {
            id,
            start,
            apex,
            end,
        });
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

    /// Puts the points at these positions, but not a point that is there to rounding (numbers
    /// read back from a snapshot give the same points). True if one moved.
    pub(crate) fn move_close(&mut self, points: &[PointId], positions: &[Point]) -> bool {
        let mut changed = false;
        for (point, &position) in points.iter().zip(positions) {
            if self.points[point].distance(position) > 1e-9 {
                changed |= self.set_point(*point, position);
            }
        }
        changed
    }

    /// Deletes the darts in `ids`: their points go, and each edge is one segment again. True if
    /// one was in this piece.
    pub(crate) fn delete_darts(&mut self, ids: &BTreeSet<DartId>) -> Result<bool, CommandError> {
        let runs: Vec<Vec<PointId>> = self
            .darts
            .iter()
            .filter(|dart| ids.contains(&dart.id))
            .map(|dart| dart.points().to_vec())
            .collect();
        if runs.is_empty() {
            return Ok(false);
        }
        self.darts.retain(|dart| !ids.contains(&dart.id));
        self.close_runs(&runs)?;
        Ok(true)
    }

    /// Deletes runs of outline points (of darts and pleats) and joins each edge again: one line
    /// from the point before the run to the point after it (a curve if a segment of the run was
    /// one). The darts and pleats on them are the caller's. The outline keeps 3 or more points.
    pub(crate) fn close_runs(&mut self, runs: &[Vec<PointId>]) -> Result<(), CommandError> {
        let points: BTreeSet<PointId> = runs.iter().flatten().copied().collect();
        self.darts
            .retain(|dart| !dart.points().iter().any(|p| points.contains(p)));
        self.pleats
            .retain(|pleat| !pleat.points().iter().any(|p| points.contains(p)));
        self.delete_points(&points).map(|_| ())
    }

    /// After an edit: removes the darts whose points are no longer in order on the outline.
    /// Returns how many.
    pub(crate) fn settle_darts(&mut self) -> usize {
        let before = self.darts.len();
        let valid: Vec<bool> = self
            .darts
            .iter()
            .map(|dart| self.dart_shape(dart).is_some())
            .collect();
        let mut index = 0;
        self.darts.retain(|_| {
            index += 1;
            valid[index - 1]
        });
        before - self.darts.len()
    }

    /// The outline segment at `index` can take a dart or a pleat: a straight line that is not the
    /// fold segment and not between two points of another dart or pleat.
    pub(crate) fn check_edge_segment(&self, index: usize) -> Result<(), CommandError> {
        let segment = self.outline[index];
        if self.fold == Some(segment.start) {
            return Err(CommandError::OnFoldSegment);
        }
        if self.run_segments().contains(&segment.start) {
            return Err(CommandError::OnDartOrPleat);
        }
        if segment.curve != Curve::Line {
            return Err(CommandError::NotStraight);
        }
        Ok(())
    }

    /// Checks the darts of a piece read from a file: their points in order on the outline, each
    /// point in one dart or pleat only.
    pub(crate) fn check_loaded_darts(&self) -> Result<(), String> {
        let mut seen = BTreeSet::new();
        for dart in &self.darts {
            let id = dart.id.0;
            if self.dart_shape(dart).is_none() {
                return Err(format!(
                    "dart {id}: its points are not in order on the outline"
                ));
            }
            for point in dart.points() {
                if !seen.insert(point) {
                    return Err(format!(
                        "dart {id}: point {} is in another dart or pleat",
                        point.0
                    ));
                }
            }
        }
        for pleat in &self.pleats {
            for &point in pleat.points() {
                if !seen.insert(point) {
                    return Err(format!(
                        "pleat {}: point {} is in another dart or pleat",
                        pleat.id().0,
                        point.0
                    ));
                }
            }
        }
        Ok(())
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
