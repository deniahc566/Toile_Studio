//! The point and curve edits of one piece (ticket 05), and the segment geometry that they use.
//! A segment is on the outline or on an internal line (ticket 08, [`SegmentAt`]); the edits work
//! on both, and keep the notches in their places (`notches.rs`).
//!
//! The edit functions change the piece without checks and say if anything changed; the project
//! (`crate::edit`) calls [`Piece::check`] after a change, and the engine puts back its copy of the
//! project if the check fails. So an edit cannot leave a piece that is not valid.

use std::collections::BTreeSet;

use super::lines::make_segment;
use super::{
    Curve, MAX_COORDINATE, MIN_AREA, MIN_SEGMENT_LENGTH, OutlineSegment, Piece, SegmentAt,
};
use crate::edit::{HandleEnd, SegmentKind};
use crate::error::CommandError;
use crate::geometry::{Point, Segment};
use crate::id::PointId;

impl Piece {
    /// The segment that starts at the point `start` (on the outline or an internal line), as
    /// (start position, segment in mm).
    pub fn segment(&self, start: PointId) -> Option<(Point, Segment)> {
        self.locate_segment(start)
            .map(|at| self.segment_geometry(at))
    }

    /// Each outline segment in order: its ID (the start point), its start position and the
    /// segment in mm.
    pub fn segments(&self) -> impl Iterator<Item = (PointId, Point, Segment)> + '_ {
        (0..self.outline.len()).map(|i| {
            let (from, segment) = self.segment_at(i);
            (self.outline[i].start, from, segment)
        })
    }

    /// The point at the end of the segment that starts at `start` (on the outline or an internal
    /// line).
    pub fn segment_end(&self, start: PointId) -> Option<PointId> {
        Some(self.end_point(self.locate_segment(start)?))
    }

    /// The segment that ends at the point `end`: its start point.
    pub fn segment_before(&self, end: PointId) -> Option<PointId> {
        let index = self.segment_index(end)?;
        let n = self.outline.len();
        Some(self.outline[(index + n - 1) % n].start)
    }

    pub(crate) fn segment_index(&self, start: PointId) -> Option<usize> {
        self.outline.iter().position(|s| s.start == start)
    }

    /// The segment at an outline index, in mm.
    fn segment_at(&self, index: usize) -> (Point, Segment) {
        let from = self.points[&self.outline[index].start];
        let to = self.points[&self.outline[(index + 1) % self.outline.len()].start];
        (from, make_segment(from, to, self.outline[index].curve))
    }

    /// The rules that every piece keeps after an edit: 3 or more points; positions and handles
    /// that are numbers within [`MAX_COORDINATE`]; no segment between two points at the same
    /// position; an area of [`MIN_AREA`] or more. The outline can cross itself, and its direction
    /// can change (a point dragged across the piece): later tickets use the sign of the area.
    pub(crate) fn check(&self) -> Result<(), CommandError> {
        if self.outline.len() < 3 {
            return Err(CommandError::TooFewPoints);
        }
        let valid =
            |p: Point| p.is_finite() && p.x.abs() <= MAX_COORDINATE && p.y.abs() <= MAX_COORDINATE;
        for (_, from, segment) in self.segments() {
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
        let area = self.path().signed_area().abs();
        if area.is_nan() || area < MIN_AREA {
            return Err(CommandError::NoArea);
        }
        self.check_fold()?;
        self.check_marks()
    }

    /// Moves the points of this piece in `ids` by `delta`. Their handles move with them.
    pub(crate) fn translate_points(&mut self, ids: &BTreeSet<PointId>, delta: Point) -> bool {
        let mut changed = false;
        for id in ids {
            if let Some(point) = self.points.get_mut(id) {
                let moved = add(*point, delta);
                changed |= moved != *point;
                *point = moved;
            }
        }
        self.move_grainline_with(ids, delta);
        changed
    }

    /// Puts the point `id` at `position`. Its handles move with it.
    pub(crate) fn set_point(&mut self, id: PointId, position: Point) -> bool {
        match self.points.get_mut(&id) {
            Some(point) if *point != position => {
                *point = position;
                true
            }
            _ => false,
        }
    }

    /// Makes the segment at `at` a line, or a curve with its handles at 1/3 and 2/3 of the
    /// chord (so the curve looks the same as the line until a handle moves).
    pub(crate) fn convert(&mut self, at: SegmentAt, kind: SegmentKind) -> bool {
        let (from, segment) = self.segment_geometry(at);
        let chord = sub(segment.end(), from);
        let curve = self.curve_mut(at);
        match (kind, *curve) {
            (SegmentKind::Line, Curve::Line) | (SegmentKind::Cubic, Curve::Cubic { .. }) => false,
            (SegmentKind::Line, Curve::Cubic { .. }) => {
                *curve = Curve::Line;
                true
            }
            (SegmentKind::Cubic, Curve::Line) => {
                *curve = Curve::Cubic {
                    ctrl1: scale(chord, 1.0 / 3.0),
                    ctrl2: scale(chord, -1.0 / 3.0),
                };
                true
            }
        }
    }

    /// Puts one handle of the curve at `at` at `position` (mm).
    pub(crate) fn set_handle(
        &mut self,
        at: SegmentAt,
        handle: HandleEnd,
        position: Point,
    ) -> Result<bool, CommandError> {
        let (from, segment) = self.segment_geometry(at);
        let Curve::Cubic { ctrl1, ctrl2 } = self.curve_mut(at) else {
            return Err(CommandError::NotACurve);
        };
        let (offset, owner) = match handle {
            HandleEnd::Start => (ctrl1, from),
            HandleEnd::End => (ctrl2, segment.end()),
        };
        let next = sub(position, owner);
        let changed = *offset != next;
        *offset = next;
        Ok(changed)
    }

    /// Adds the point `id` on the segment at `at`, at the parameter `t`. The two new segments
    /// follow the old segment exactly. The new point is between the two points of the segment in
    /// the outline (or the internal line). The notches on the segment keep their places.
    pub(crate) fn insert_point(
        &mut self,
        at: SegmentAt,
        t: f64,
        id: PointId,
    ) -> Result<(), CommandError> {
        if !(t.is_finite() && t > 0.0 && t < 1.0) {
            return Err(CommandError::PositionNotValid);
        }
        let index = match at {
            SegmentAt::Outline(index) => index,
            SegmentAt::Line(line, index) => {
                self.insert_line_point(line, index, t, id);
                return Ok(());
            }
        };
        let (from, segment) = self.segment_at(index);
        let (first, second) = segment.split(from, t);
        let middle = first.end();
        let start = self.outline[index].start;
        self.split_notches(start, id, first.length(from), segment.length(from));
        self.copy_allowance(start, id);
        self.split_steps(start, id, t);
        self.outline[index].curve = curve_of(from, first);
        self.points.insert(id, middle);
        self.outline.insert(
            index + 1,
            OutlineSegment {
                start: id,
                curve: curve_of(middle, second),
            },
        );
        Ok(())
    }

    /// Deletes the points of this piece in `ids`. The segments from the point before a deleted
    /// point (or run of deleted points) to the next point that stays become one segment: a line
    /// if all of them were lines, else a curve that keeps the first handle and the last handle (a
    /// line side gets a handle at 1/3 of the new chord).
    pub(crate) fn delete_points(&mut self, ids: &BTreeSet<PointId>) -> Result<bool, CommandError> {
        let lines_changed = self.delete_line_points(ids);
        let n = self.outline.len();
        let kept = self
            .outline
            .iter()
            .filter(|s| !ids.contains(&s.start))
            .count();
        if kept == n {
            return Ok(lines_changed);
        }
        if kept < 3 {
            return Err(CommandError::TooFewPointsLeft);
        }
        let notches = self.notches_to_rehome(ids);
        let mut merged = Vec::new();
        let deleted = |i: usize| ids.contains(&self.outline[i % n].start);
        let mut outline = Vec::with_capacity(kept);
        for i in (0..n).filter(|&i| !deleted(i)) {
            let mut next = i + 1;
            while deleted(next) {
                next += 1;
            }
            let curve = if next == i + 1 {
                self.outline[i].curve
            } else {
                merged.push(self.outline[i].start);
                let from = self.points[&self.outline[i].start];
                let to = self.points[&self.outline[next % n].start];
                merged_curve(
                    self.outline[i].curve,
                    self.outline[(next - 1) % n].curve,
                    sub(to, from),
                )
            };
            outline.push(OutlineSegment {
                start: self.outline[i].start,
                curve,
            });
        }
        self.points.retain(|id, _| !ids.contains(id));
        self.outline = outline;
        for start in merged {
            self.clear_bend(start);
        }
        self.prune_steps();
        self.rehome_notches(notches);
        self.prune_allowance();
        Ok(true)
    }

    /// Scales the segment at `at` about its start point so that its length is `length`: the
    /// end point moves along the chord, and the handles of a curve scale with it, so the length
    /// is exact and the shape stays the same. The next segment follows the end point.
    pub(crate) fn set_segment_length(
        &mut self,
        at: SegmentAt,
        length: f64,
    ) -> Result<bool, CommandError> {
        if !(length.is_finite() && length >= MIN_SEGMENT_LENGTH) {
            return Err(CommandError::LengthNotValid);
        }
        let (from, segment) = self.segment_geometry(at);
        let current = segment.length(from);
        if (length - current).abs() <= 1e-9 * length.max(1.0) {
            return Ok(false);
        }
        if current.is_nan() || current <= 0.0 {
            return Err(CommandError::LengthNotValid);
        }
        let factor = length / current;
        let end = self.end_point(at);
        let to = add(from, scale(sub(segment.end(), from), factor));
        self.points.insert(end, to);
        if let Curve::Cubic { ctrl1, ctrl2 } = self.curve_mut(at) {
            *ctrl1 = scale(*ctrl1, factor);
            *ctrl2 = scale(*ctrl2, factor);
        }
        Ok(true)
    }
}

/// The curve of a segment that starts at `from`: the handles as offsets from their points.
pub(super) fn curve_of(from: Point, segment: Segment) -> Curve {
    match segment {
        Segment::Line { .. } => Curve::Line,
        Segment::Cubic { ctrl1, ctrl2, to } => Curve::Cubic {
            ctrl1: sub(ctrl1, from),
            ctrl2: sub(ctrl2, to),
        },
    }
}

/// The curve that replaces a run of segments when the points between them are deleted: the
/// handle of the first segment at the start, the handle of the last segment at the end.
pub(super) fn merged_curve(first: Curve, last: Curve, chord: Point) -> Curve {
    let ctrl1 = match first {
        Curve::Cubic { ctrl1, .. } => Some(ctrl1),
        Curve::Line => None,
    };
    let ctrl2 = match last {
        Curve::Cubic { ctrl2, .. } => Some(ctrl2),
        Curve::Line => None,
    };
    if ctrl1.is_none() && ctrl2.is_none() {
        return Curve::Line;
    }
    Curve::Cubic {
        ctrl1: ctrl1.unwrap_or(scale(chord, 1.0 / 3.0)),
        ctrl2: ctrl2.unwrap_or(scale(chord, -1.0 / 3.0)),
    }
}

fn add(a: Point, b: Point) -> Point {
    Point::new(a.x + b.x, a.y + b.y)
}

fn sub(a: Point, b: Point) -> Point {
    Point::new(a.x - b.x, a.y - b.y)
}

fn scale(v: Point, factor: f64) -> Point {
    Point::new(v.x * factor, v.y * factor)
}
