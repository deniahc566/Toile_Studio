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

use super::lines::{POLYGON_FLATTEN, chord_in_polygon, distance_to_polygon};
use super::runs::{EDGE_MARGIN, EdgeLine};
use super::{ON_OUTLINE_TOLERANCE, Piece, SegmentAt};
use crate::darts::DartValue;
use crate::error::CommandError;
use crate::geometry::{Path, Point, Segment};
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
    /// A new ID for a copy of the piece (`copy.rs`), with its new points.
    pub(super) fn renumber(&mut self, id: DartId, point: impl Fn(PointId) -> PointId) {
        self.id = id;
        self.start = point(self.start);
        self.apex = point(self.apex);
        self.end = point(self.end);
    }

    /// A dart of three outline points in outline order: start, apex, end.
    pub(super) fn new(id: DartId, [start, apex, end]: [PointId; 3]) -> Self {
        Self {
            id,
            start,
            apex,
            end,
        }
    }

    /// The points in the other outline order (the piece is turned over).
    pub(super) fn reverse_points(&mut self) {
        std::mem::swap(&mut self.start, &mut self.end);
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
    /// A design's piece made again keeps the IDs of its darts, in order (as its seams keep
    /// theirs): the cloth then sees the same seams and goes on from its drape (v2 ticket 06).
    pub(crate) fn keep_dart_ids(&mut self, old: &Piece) {
        if self.darts.len() == old.darts.len() {
            for (dart, was) in self.darts.iter_mut().zip(&old.darts) {
                dart.id = was.id;
            }
        }
    }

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
        let positions = self.fit_dart(&[], &edge, &size)?;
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
        // The dart follows the outline in the other sizes (v2 ticket 33).
        for point in [start, apex, end] {
            self.clear_step(point);
        }
        // A notch in the opening of the dart goes to the nearer end of the opening on the edge.
        for notch in &mut self.notches {
            if notch.segment() == start {
                notch.put(segment, 1.0);
            } else if notch.segment() == apex {
                notch.put(end, 0.0);
            }
        }
        // The legs are sewn shut: no elastic holds them (v2 ticket 37).
        for leg in [start, apex] {
            self.set_segment_elastic(leg, None);
        }
        self.darts.push(Dart::new(id, [start, apex, end]));
        Ok(())
    }

    /// Puts the points of the dart `id` where `size` says, on its edge line `edge` (from its
    /// [`DartShape`]). True if a point moved.
    pub(crate) fn set_dart(
        &mut self,
        id: DartId,
        edge: &EdgeLine,
        size: DartSize,
    ) -> Result<bool, CommandError> {
        size.check()?;
        let dart = *self.dart(id).ok_or(CommandError::DartNotFound(id))?;
        // Checked against the piece without this dart (its edge one straight line).
        let positions = self.fit_dart(&dart.points(), edge, &size)?;
        let moved = self.move_close(&dart.points(), &positions);
        // Its sizes follow the edge again, as those of a new dart (v2 ticket 33).
        for point in dart.points().into_iter().filter(|_| moved) {
            self.clear_step(point);
        }
        Ok(moved)
    }

    /// The positions of a dart's three points on `edge` (start, apex, end) if it fits on the edge
    /// and inside the piece without the points `skip` (the dart's own, to move it): its legs and
    /// apex inside the full piece, the apex [`EDGE_MARGIN`] from the edges and, on a folded piece,
    /// on the drawn half.
    fn fit_dart(
        &self,
        skip: &[PointId],
        edge: &EdgeLine,
        size: &DartSize,
    ) -> Result<[Point; 3], CommandError> {
        let half = 0.5 * size.width;
        if size.position - half < EDGE_MARGIN || size.position + half > edge.length - EDGE_MARGIN {
            return Err(CommandError::NotOnSegment);
        }
        let [start, apex, end] = size.points_on(edge);
        let polygon = self.probe_polygon(skip);
        let drawn = self
            .image_mirror()
            .is_none_or(|m| m.side(apex) <= ON_OUTLINE_TOLERANCE);
        let inside = drawn
            && distance_to_polygon(&polygon, apex) >= EDGE_MARGIN
            && chord_in_polygon(&polygon, start, apex)
            && chord_in_polygon(&polygon, apex, end);
        if !inside {
            return Err(CommandError::DartOutside);
        }
        Ok([start, apex, end])
    }

    /// The flattened full outline (with the mirrored half of a folded piece) without the outline
    /// points `skip`: the segment before a skipped run goes straight to the point after it (a
    /// dart's points are on a straight edge, so the edge is one line again).
    fn probe_polygon(&self, skip: &[PointId]) -> Vec<Point> {
        let (path, sources) = self.full_outline_segments();
        let segments: Vec<(Point, Segment, PointId)> = path
            .segments_from()
            .zip(&sources)
            .map(|((from, segment), source)| (from, segment, source.point))
            .collect();
        let kept: Vec<usize> = (0..segments.len())
            .filter(|&k| !skip.contains(&segments[k].2))
            .collect();
        let mut probe = Path {
            start: kept.first().map_or(path.start, |&k| segments[k].0),
            segments: Vec::with_capacity(kept.len()),
            closed: true,
        };
        for (i, &k) in kept.iter().enumerate() {
            let next = kept[(i + 1) % kept.len()];
            probe.segments.push(if next == (k + 1) % segments.len() {
                segments[k].1
            } else {
                Segment::Line {
                    to: segments[next].0,
                }
            });
        }
        let mut polygon = Vec::new();
        probe.flatten(POLYGON_FLATTEN, |point| polygon.push(point));
        polygon
    }
}
