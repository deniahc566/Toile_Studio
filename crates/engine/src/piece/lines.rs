//! Internal lines (ticket 08): open paths inside a piece, with straight and curved segments like
//! the outline. A dart leg, a pocket placement, a style line. The mesher (ticket 11) follows them.
//!
//! An internal line has its own points: points of the piece (one ID counter for all kinds, so a
//! `PointId` is unique in the project), not points of the outline or of another line. So the
//! point and curve edits of ticket 05 (`movePoints`, `convertSegment`, `moveHandle`,
//! `insertPoint`, `deletePoints`, `setSegmentLength`) work on them too: a segment is named by its
//! start point, and [`SegmentAt`] finds it on the outline or on an internal line.
//!
//! The rule that every edit keeps ([`Piece::check`] calls [`Piece::check_lines`]): each internal
//! line has 2 or more points, segments of [`MIN_SEGMENT_LENGTH`] or more, and it is inside the
//! outline or on it, curves included. So an outline edit that would leave an internal line outside
//! is refused too.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::edit::{curve_of, merged_curve};
use super::{Curve, MAX_COORDINATE, MIN_SEGMENT_LENGTH, Piece};
use crate::error::CommandError;
use crate::geometry::{Path, Point, Segment};
use crate::id::{InternalLineId, PointId};

/// A point is on the outline within this distance, in mm.
pub const ON_OUTLINE_TOLERANCE: f64 = 0.1;
/// The largest fold angle of a line, degrees: a flat fold (v2 ticket 23).
pub const MAX_FOLD_ANGLE: f64 = 180.0;
/// The flattening tolerance of the inside test, in mm.
const INSIDE_FLATTEN: f64 = 0.01;

/// One internal line: an open path through 2 or more points of its piece.
///
/// File format: `{ "id": 9, "points": [10, 11, 12], "curves": [{ "type": "line" }, { "type":
/// "cubic", "ctrl1": …, "ctrl2": … }], "foldAngle": -90 }`: `curves[i]` goes from `points[i]` to
/// `points[i + 1]`, with the handles as offsets from their points, as on the outline.
/// `foldAngle` (version 20) is written only when it is not 0.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InternalLine {
    id: InternalLineId,
    points: Vec<PointId>,
    curves: Vec<Curve>,
    /// Degrees, -180 to 180: the cloth folds at the line, toward its right side for a positive
    /// angle and toward its wrong side for a negative one; 0 is flat (v2 ticket 23).
    #[serde(default, skip_serializing_if = "is_flat")]
    fold_angle: f64,
    /// The line turns a part of the piece back onto it (v2 ticket 25, a turned hem): the drape
    /// holds those layers by soft contacts (version 29).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    turned: bool,
    /// An elastic along the line (v2 ticket 37, `elastic.rs`): its length as a share of the
    /// line's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    elastic: Option<f64>,
}

fn is_flat(angle: &f64) -> bool {
    *angle == 0.0
}

impl InternalLine {
    pub(super) fn set_path(&mut self, points: Vec<PointId>, curves: Vec<Curve>) {
        self.points = points;
        self.curves = curves;
    }

    pub(super) fn curves_mut(&mut self) -> impl Iterator<Item = &mut Curve> {
        self.curves.iter_mut()
    }

    /// A new ID for a copy of the piece (`copy.rs`), with its new points.
    pub(super) fn renumber(&mut self, id: InternalLineId, point: impl Fn(PointId) -> PointId) {
        self.id = id;
        self.points.iter_mut().for_each(|p| *p = point(*p));
    }

    /// An internal line (the fold's unfold makes the images of lines, `fold.rs`).
    pub(super) fn new(id: InternalLineId, points: Vec<PointId>, curves: Vec<Curve>) -> Self {
        Self {
            id,
            points,
            curves,
            fold_angle: 0.0,
            turned: false,
            elastic: None,
        }
    }

    /// The line with the fold angle of `other` (the images of an unfolded piece's lines).
    pub(super) fn folding_as(mut self, other: &InternalLine) -> Self {
        self.fold_angle = other.fold_angle;
        self.turned = other.turned;
        self.elastic = other.elastic;
        self
    }

    /// True if the line turns a part of its piece back ([`InternalLine`]).
    pub fn turned(&self) -> bool {
        self.turned
    }

    /// The fold angle, degrees ([`InternalLine`]).
    pub fn fold_angle(&self) -> f64 {
        self.fold_angle
    }

    pub fn elastic(&self) -> Option<f64> {
        self.elastic
    }

    pub fn id(&self) -> InternalLineId {
        self.id
    }

    /// The points in order, 2 or more.
    pub fn points(&self) -> &[PointId] {
        &self.points
    }

    /// The segments: one fewer than the points.
    pub fn curves(&self) -> &[Curve] {
        &self.curves
    }
}

/// Where a segment is in a piece: on the outline (its index), or on an internal line (the index
/// of the line and of the segment in it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SegmentAt {
    Outline(usize),
    Line(usize, usize),
}

impl Piece {
    /// Sets the fold angle of the lines `ids`; true if one changed.
    pub(crate) fn set_fold_angle(
        &mut self,
        ids: &BTreeSet<InternalLineId>,
        angle: f64,
    ) -> Result<bool, CommandError> {
        if !valid_fold_angle(angle) {
            return Err(CommandError::AngleNotValid);
        }
        let mut changed = false;
        for line in &mut self.internal_lines {
            if ids.contains(&line.id) && line.fold_angle != angle {
                line.fold_angle = angle;
                changed = true;
            }
        }
        Ok(changed)
    }

    /// Marks the line `id` as one that turns a part of the piece back.
    pub(crate) fn set_turned(&mut self, id: InternalLineId) {
        for line in self.internal_lines.iter_mut().filter(|l| l.id == id) {
            line.turned = true;
        }
    }

    /// A design's piece made again keeps the IDs of its internal lines, if it has as many as
    /// before: the cloth then knows its folds again and goes on from its state.
    pub(crate) fn keep_line_ids(&mut self, old: &Piece) {
        if self.internal_lines.len() == old.internal_lines.len() {
            for (line, was) in self.internal_lines.iter_mut().zip(&old.internal_lines) {
                line.id = was.id;
            }
        }
    }

    /// The internal lines, in the order they were added.
    pub fn internal_lines(&self) -> &[InternalLine] {
        &self.internal_lines
    }

    pub fn internal_line(&self, id: InternalLineId) -> Option<&InternalLine> {
        self.internal_lines.iter().find(|line| line.id == id)
    }

    /// Puts an elastic on the internal line `id`, or (`None`) takes it off. Returns true if
    /// something changed.
    pub(crate) fn set_line_elastic(&mut self, id: InternalLineId, ratio: Option<f64>) -> bool {
        let line = self.internal_lines.iter_mut().find(|l| l.id == id);
        line.is_some_and(|line| std::mem::replace(&mut line.elastic, ratio) != ratio)
    }

    /// The fold angle of the internal line `id` ([`InternalLine::fold_angle`]); 0 (no fold) for
    /// an unknown line.
    pub fn fold_angle(&self, id: InternalLineId) -> f64 {
        self.internal_line(id).map_or(0.0, InternalLine::fold_angle)
    }

    /// The internal line that has the point, if it is a point of an internal line.
    pub fn line_of_point(&self, point: PointId) -> Option<&InternalLine> {
        self.internal_lines
            .iter()
            .find(|line| line.points.contains(&point))
    }

    /// An internal line as an open path, in mm.
    pub fn line_path(&self, line: &InternalLine) -> Path {
        let position = |id: PointId| self.points[&id];
        let segments = line
            .curves
            .iter()
            .zip(line.points.windows(2))
            .map(|(&curve, ends)| make_segment(position(ends[0]), position(ends[1]), curve))
            .collect();
        Path {
            start: position(line.points[0]),
            segments,
            closed: false,
        }
    }

    /// The internal lines as polylines in mm, for consumers that need straight pieces (the mesher,
    /// ticket 11, samples [`Self::line_path`] itself): each curve flattened so that no point of
    /// the polyline is farther than `tolerance` mm from it. The first and the last
    /// point of a polyline are the end points of the line. In the order of [`Self::internal_lines`].
    pub fn internal_polylines(&self, tolerance: f64) -> Vec<Vec<Point>> {
        self.internal_lines
            .iter()
            .map(|line| {
                let mut points = Vec::new();
                self.line_path(line)
                    .flatten(tolerance, |point| points.push(point));
                points
            })
            .collect()
    }

    /// The IDs of the outline points, then of the points of each internal line: the points that
    /// the Select tool shows and edits.
    pub fn path_points(&self) -> impl Iterator<Item = PointId> + '_ {
        self.outline.iter().map(|s| s.start).chain(
            self.internal_lines
                .iter()
                .flat_map(|line| line.points.iter().copied()),
        )
    }

    /// Each segment of the outline, then of each internal line: its ID (the start point), its
    /// start position and the segment in mm.
    pub fn all_segments(&self) -> impl Iterator<Item = (PointId, Point, Segment)> + '_ {
        let lines = self
            .internal_lines
            .iter()
            .enumerate()
            .flat_map(move |(l, line)| {
                (0..line.curves.len()).map(move |i| {
                    let (from, segment) = self.segment_geometry(SegmentAt::Line(l, i));
                    (line.points[i], from, segment)
                })
            });
        self.segments().chain(lines)
    }

    /// True if `point` is inside the outline (even-odd rule) or within
    /// [`ON_OUTLINE_TOLERANCE`] of it.
    pub fn contains_or_on(&self, point: Point) -> bool {
        point.is_finite() && inside_or_on(&self.outline_polygon(), point)
    }

    /// True if the straight line from `a` to `b` is inside the outline or on it (its two ends too).
    pub fn chord_inside(&self, a: Point, b: Point) -> bool {
        chord_in_polygon(&self.outline_polygon(), a, b)
    }

    /// [`Piece::contains_or_on`] for the whole outline of a piece on the fold.
    pub(crate) fn full_contains_or_on(&self, point: Point) -> bool {
        point.is_finite() && inside_or_on(&self.full_polygon(), point)
    }

    /// [`Piece::chord_inside`] for the whole outline of a piece on the fold.
    pub(crate) fn full_chord_inside(&self, a: Point, b: Point) -> bool {
        chord_in_polygon(&self.full_polygon(), a, b)
    }

    fn full_polygon(&self) -> Vec<Point> {
        let mut polygon = Vec::new();
        self.full_path()
            .flatten(INSIDE_FLATTEN, |point| polygon.push(point));
        polygon
    }

    pub(crate) fn locate_segment(&self, start: PointId) -> Option<SegmentAt> {
        if let Some(index) = self.segment_index(start) {
            return Some(SegmentAt::Outline(index));
        }
        self.internal_lines
            .iter()
            .enumerate()
            .find_map(|(l, line)| {
                let index = line.points.iter().position(|&p| p == start)?;
                (index < line.curves.len()).then_some(SegmentAt::Line(l, index))
            })
    }

    /// A segment in mm: its start position and its geometry.
    pub(crate) fn segment_geometry(&self, at: SegmentAt) -> (Point, Segment) {
        let (start, end) = (self.start_point(at), self.end_point(at));
        let (from, to) = (self.points[&start], self.points[&end]);
        (from, make_segment(from, to, *self.curve(at)))
    }

    pub(crate) fn start_point(&self, at: SegmentAt) -> PointId {
        match at {
            SegmentAt::Outline(i) => self.outline[i].start,
            SegmentAt::Line(l, i) => self.internal_lines[l].points[i],
        }
    }

    pub(crate) fn end_point(&self, at: SegmentAt) -> PointId {
        match at {
            SegmentAt::Outline(i) => self.outline[(i + 1) % self.outline.len()].start,
            SegmentAt::Line(l, i) => self.internal_lines[l].points[i + 1],
        }
    }

    pub(crate) fn curve(&self, at: SegmentAt) -> &Curve {
        match at {
            SegmentAt::Outline(i) => &self.outline[i].curve,
            SegmentAt::Line(l, i) => &self.internal_lines[l].curves[i],
        }
    }

    pub(crate) fn curve_mut(&mut self, at: SegmentAt) -> &mut Curve {
        match at {
            SegmentAt::Outline(i) => &mut self.outline[i].curve,
            SegmentAt::Line(l, i) => &mut self.internal_lines[l].curves[i],
        }
    }

    /// Adds the internal line `id` through `positions` with the point IDs `ids` (as many), all
    /// segments straight. The caller checks the piece after it (inside the outline).
    pub(crate) fn add_internal_line(
        &mut self,
        id: InternalLineId,
        positions: &[Point],
        ids: &[PointId],
    ) -> Result<(), CommandError> {
        if positions.len() < 2 {
            return Err(CommandError::TooFewLinePoints);
        }
        if !positions.iter().all(|&p| valid(p)) {
            return Err(CommandError::PointNotValid);
        }
        if positions
            .windows(2)
            .any(|pair| pair[0].distance(pair[1]) < MIN_SEGMENT_LENGTH)
        {
            return Err(CommandError::ZeroLengthSegment);
        }
        for (&point, &position) in ids.iter().zip(positions) {
            self.points.insert(point, position);
        }
        self.internal_lines.push(InternalLine {
            id,
            points: ids.to_vec(),
            curves: vec![Curve::Line; ids.len() - 1],
            fold_angle: 0.0,
            turned: false,
            elastic: None,
        });
        Ok(())
    }

    /// Deletes the internal lines in `ids` and their points. True if one was in this piece.
    pub(crate) fn delete_internal_lines(&mut self, ids: &BTreeSet<InternalLineId>) -> bool {
        let before = self.internal_lines.len();
        let mut gone = Vec::new();
        self.internal_lines.retain(|line| {
            let keep = !ids.contains(&line.id);
            if !keep {
                gone.extend_from_slice(&line.points);
            }
            keep
        });
        for point in gone {
            self.points.remove(&point);
        }
        self.internal_lines.len() != before
    }

    /// Deletes the points in `ids` from the internal lines. As on the outline, the two segments
    /// at a deleted point become one (a line if both were lines, else a curve with the outer
    /// handles); a deleted end point takes its segment with it. A line with fewer than 2 points
    /// left is deleted with its last point. True if a line changed.
    pub(crate) fn delete_line_points(&mut self, ids: &BTreeSet<PointId>) -> bool {
        let mut changed = false;
        let mut gone = Vec::new();
        for line in &mut self.internal_lines {
            if !line.points.iter().any(|p| ids.contains(p)) {
                continue;
            }
            changed = true;
            let kept: Vec<usize> = (0..line.points.len())
                .filter(|&i| !ids.contains(&line.points[i]))
                .collect();
            let mut curves = Vec::with_capacity(kept.len().saturating_sub(1));
            for pair in kept.windows(2) {
                let (i, next) = (pair[0], pair[1]);
                curves.push(if next == i + 1 {
                    line.curves[i]
                } else {
                    let from = self.points[&line.points[i]];
                    let to = self.points[&line.points[next]];
                    merged_curve(
                        line.curves[i],
                        line.curves[next - 1],
                        Point::new(to.x - from.x, to.y - from.y),
                    )
                });
            }
            gone.extend(line.points.iter().filter(|p| ids.contains(p)));
            line.points = kept.iter().map(|&i| line.points[i]).collect();
            line.curves = curves;
            if line.points.len() < 2 {
                gone.append(&mut line.points);
                line.curves.clear();
            }
        }
        self.internal_lines.retain(|line| !line.points.is_empty());
        for point in gone {
            self.points.remove(&point);
        }
        changed
    }

    /// Adds the point `id` on the segment `index` of the internal line `line`, at the parameter
    /// `t` (0 < t < 1). The two new segments follow the old one exactly.
    pub(crate) fn insert_line_point(&mut self, line: usize, index: usize, t: f64, id: PointId) {
        let (from, segment) = self.segment_geometry(SegmentAt::Line(line, index));
        let (first, second) = segment.split(from, t);
        let middle = first.end();
        self.points.insert(id, middle);
        let line = &mut self.internal_lines[line];
        line.curves[index] = curve_of(from, first);
        line.points.insert(index + 1, id);
        line.curves.insert(index + 1, curve_of(middle, second));
    }

    /// The rules of internal lines after an edit: 2 or more points, valid positions and handles,
    /// segments of [`MIN_SEGMENT_LENGTH`] or more, and inside the outline or on it.
    pub(crate) fn check_lines(&self) -> Result<(), CommandError> {
        if self.internal_lines.is_empty() {
            return Ok(());
        }
        let polygon = self.outline_polygon();
        for line in &self.internal_lines {
            if line
                .elastic
                .is_some_and(|r| !crate::elastic::is_valid_ratio(r))
            {
                return Err(CommandError::ElasticNotValid);
            }
            if !valid_fold_angle(line.fold_angle) {
                return Err(CommandError::AngleNotValid);
            }
            if line.points.len() < 2 {
                return Err(CommandError::TooFewLinePoints);
            }
            let path = self.line_path(line);
            for (from, segment) in path.segments_from() {
                if !valid(from) {
                    return Err(CommandError::PointNotValid);
                }
                if let Segment::Cubic { ctrl1, ctrl2, .. } = segment
                    && !(valid(ctrl1) && valid(ctrl2))
                {
                    return Err(CommandError::PointNotValid);
                }
                if from.distance(segment.end()) < MIN_SEGMENT_LENGTH {
                    return Err(CommandError::ZeroLengthSegment);
                }
            }
            if !valid(path.segments.last().map_or(path.start, Segment::end)) {
                return Err(CommandError::PointNotValid);
            }
            let mut polyline = Vec::new();
            path.flatten(INSIDE_FLATTEN, |p| polyline.push(p));
            let inside = polyline.iter().all(|&p| inside_or_on(&polygon, p))
                && polyline
                    .windows(2)
                    .all(|pair| chord_inside(&polygon, pair[0], pair[1]));
            if !inside {
                return Err(CommandError::OutsidePiece);
            }
        }
        Ok(())
    }

    /// Checks the internal lines of a piece read from a file: their points are points of the
    /// piece, not of the outline, each in one line only; then the rules of [`Self::check_lines`].
    pub(crate) fn check_loaded_lines(&self) -> Result<(), String> {
        let mut seen: BTreeSet<PointId> = self.outline.iter().map(|s| s.start).collect();
        for line in &self.internal_lines {
            let id = line.id.0;
            if line.points.len() < 2 || line.curves.len() + 1 != line.points.len() {
                return Err(format!(
                    "internal line {id} needs 2 or more points and one curve fewer"
                ));
            }
            for point in &line.points {
                if !self.points.contains_key(point) {
                    return Err(format!(
                        "internal line {id} uses point {}, which is not in the piece",
                        point.0
                    ));
                }
                if !seen.insert(*point) {
                    return Err(format!(
                        "internal line {id} uses point {}, which another path uses",
                        point.0
                    ));
                }
            }
        }
        self.check_lines()
            .map_err(|error| format!("internal lines: {error}"))
    }

    /// The outline as a polygon for the inside test (and a pleat's fold lines).
    pub(super) fn outline_polygon(&self) -> Vec<Point> {
        let mut polygon = Vec::new();
        self.path()
            .flatten(INSIDE_FLATTEN, |point| polygon.push(point));
        polygon
    }
}

fn valid_fold_angle(angle: f64) -> bool {
    angle.abs() <= MAX_FOLD_ANGLE
}

/// A segment from `from` to `to` with the shape of `curve` (handles as offsets from their points).
pub(super) fn make_segment(from: Point, to: Point, curve: Curve) -> Segment {
    match curve {
        Curve::Line => Segment::Line { to },
        Curve::Cubic { ctrl1, ctrl2 } => Segment::Cubic {
            ctrl1: Point::new(from.x + ctrl1.x, from.y + ctrl1.y),
            ctrl2: Point::new(to.x + ctrl2.x, to.y + ctrl2.y),
            to,
        },
    }
}

fn valid(p: Point) -> bool {
    p.is_finite() && p.x.abs() <= MAX_COORDINATE && p.y.abs() <= MAX_COORDINATE
}

/// True if the straight line from `a` to `b` is inside the closed `polygon` or on it, its two ends
/// too ([`Piece::chord_inside`] on a polygon of its own).
pub(super) fn chord_in_polygon(polygon: &[Point], a: Point, b: Point) -> bool {
    [a, b]
        .iter()
        .all(|&p| p.is_finite() && inside_or_on(polygon, p))
        && chord_inside(polygon, a, b)
}

/// The distance from `p` to the edges of the closed `polygon`, mm.
pub(super) fn distance_to_polygon(polygon: &[Point], p: Point) -> f64 {
    let n = polygon.len();
    (0..n)
        .map(|i| crate::geometry::distance_to_segment(p, polygon[i], polygon[(i + 1) % n]))
        .fold(f64::INFINITY, f64::min)
}

/// The flattening tolerance of the polygons that the inside tests use, mm.
pub(super) const POLYGON_FLATTEN: f64 = INSIDE_FLATTEN;

/// Inside the closed polygon (even-odd) or within [`ON_OUTLINE_TOLERANCE`] of its edges.
pub(super) fn inside_or_on(polygon: &[Point], p: Point) -> bool {
    let n = polygon.len();
    let mut inside = false;
    let mut nearest = f64::INFINITY;
    for i in 0..n {
        let (a, b) = (polygon[i], polygon[(i + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) {
            let x = a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x);
            if p.x < x {
                inside = !inside;
            }
        }
        nearest = nearest.min(crate::geometry::distance_to_segment(p, a, b));
    }
    inside || nearest <= ON_OUTLINE_TOLERANCE
}

/// True if the straight line from `a` to `b` stays inside the polygon or on it: its middle is
/// inside or on, and it crosses no edge (a crossing within [`ON_OUTLINE_TOLERANCE`] of `a` or `b`
/// is an end on the outline, not a crossing).
fn chord_inside(polygon: &[Point], a: Point, b: Point) -> bool {
    if !inside_or_on(polygon, a.lerp(b, 0.5)) {
        return false;
    }
    let cross =
        |o: Point, p: Point, q: Point| (p.x - o.x) * (q.y - o.y) - (p.y - o.y) * (q.x - o.x);
    let n = polygon.len();
    for i in 0..n {
        let (c, d) = (polygon[i], polygon[(i + 1) % n]);
        let (d1, d2) = (cross(a, b, c), cross(a, b, d));
        let (d3, d4) = (cross(c, d, a), cross(c, d, b));
        let strict = |u: f64, v: f64| (u > 0.0 && v < 0.0) || (u < 0.0 && v > 0.0);
        if strict(d1, d2) && strict(d3, d4) {
            let x = a.lerp(b, d3 / (d3 - d4));
            if x.distance(a) > ON_OUTLINE_TOLERANCE && x.distance(b) > ON_OUTLINE_TOLERANCE {
                return false;
            }
        }
    }
    true
}

/// The marks of a piece together (`check` and `check_loaded` call these).
impl Piece {
    /// The rules of the internal lines and the notches after an edit.
    pub(crate) fn check_marks(&self) -> Result<(), CommandError> {
        self.check_lines()?;
        self.check_notches()
    }

    /// Checks the internal lines, notches and grainline of a piece read from a file.
    pub(crate) fn check_loaded_marks(&mut self) -> Result<(), String> {
        self.check_loaded_lines()?;
        self.check_loaded_notches()?;
        self.check_loaded_grain()
    }
}
