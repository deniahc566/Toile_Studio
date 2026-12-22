//! Notches (ticket 08): marks on the outline where two pieces must match when they are sewn.
//!
//! A notch is on an outline segment, named by its start point, at a fraction of the segment's arc
//! length. So it keeps its relative place when the segment changes: a moved end point, a moved
//! handle, a line made a curve, a typed length. When the outline gets a point on the notch's
//! segment (`insertPoint`), the notch stays at the same place on the curve (the arc length is
//! split exactly). When a point of the notch's segment is deleted (`deletePoints`), the notch goes
//! to the nearest position on the new, joined segment. A notch is never removed by an edit of the
//! outline; only `deleteNotches` or the deletion of its piece removes it.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::Piece;
use crate::error::CommandError;
use crate::geometry::{Point, Segment};
use crate::id::{NotchId, PointId};

/// How deep the canvas draws a notch into the piece, in mm (a slit of 6 mm, as on a paper
/// pattern). The Select tool's hit test uses the same slit.
pub const NOTCH_DEPTH: f64 = 6.0;
/// The flattening tolerance of the nearest position on a curve, in mm.
const NEAREST_FLATTEN: f64 = 1e-3;

/// One notch. File format: `{ "id": 14, "segment": 3, "fraction": 0.25 }`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Notch {
    id: NotchId,
    /// The outline segment, named by its start point.
    segment: PointId,
    /// Where on the segment: the fraction of its arc length from the start point, 0 to 1.
    fraction: f64,
}

impl Notch {
    /// A new ID for a copy of the piece (`copy.rs`), on its new segment.
    pub(super) fn renumber(&mut self, id: NotchId, point: impl Fn(PointId) -> PointId) {
        self.id = id;
        self.segment = point(self.segment);
    }

    /// A notch (the fold's unfold makes the images of notches, `fold.rs`).
    pub(super) fn new(id: NotchId, segment: PointId, fraction: f64) -> Self {
        Self {
            id,
            segment,
            fraction,
        }
    }

    pub fn id(&self) -> NotchId {
        self.id
    }

    /// Puts the notch on another segment (a dart's opening goes, ticket 47).
    pub(super) fn put(&mut self, segment: PointId, fraction: f64) {
        self.segment = segment;
        self.fraction = fraction;
    }

    pub fn segment(&self) -> PointId {
        self.segment
    }

    pub fn fraction(&self) -> f64 {
        self.fraction
    }
}

impl Piece {
    /// The notches, in the order they were added.
    pub fn notches(&self) -> &[Notch] {
        &self.notches
    }

    pub fn notch(&self, id: NotchId) -> Option<&Notch> {
        self.notches.iter().find(|notch| notch.id == id)
    }

    /// The position on the outline at `fraction` of the arc length of the segment that starts at
    /// `segment`, and the unit normal there that points into the piece (from the sign of the
    /// area, so also for a counterclockwise outline). `None` if no outline segment starts there.
    pub fn outline_position(&self, segment: PointId, fraction: f64) -> Option<(Point, Point)> {
        let (from, curve) =
            self.segment_geometry(super::SegmentAt::Outline(self.segment_index(segment)?));
        let t = t_at_fraction(&curve, from, fraction);
        let at = curve.point_at(from, t);
        let side = if self.path().signed_area() >= 0.0 {
            1.0
        } else {
            -1.0
        };
        let inward = curve
            .direction_at(from, t)
            .map_or(Point::default(), |d| Point::new(-d.y * side, d.x * side));
        Some((at, inward))
    }

    /// The position of a notch on the outline and the unit normal into the piece.
    pub fn notch_frame(&self, notch: &Notch) -> Option<(Point, Point)> {
        self.outline_position(notch.segment, notch.fraction)
    }

    /// The outline position nearest to `at`: the segment (its start point), the fraction of its
    /// arc length and the distance in mm. Curves are flattened to `tolerance` mm. On a folded
    /// piece: the full outline (a position on the mirrored half gives its real segment and
    /// fraction; the fold segment is inside the piece).
    pub fn nearest_outline_position(
        &self,
        at: Point,
        tolerance: f64,
    ) -> Option<(PointId, f64, f64)> {
        self.nearest_outline_image(at, tolerance)
            .map(|(segment, fraction, distance, _)| (segment, fraction, distance))
    }

    /// [`Piece::nearest_outline_position`], and true if the position is on the mirrored half of a
    /// folded piece (ticket 36: the Sew tool sews the mirrored half too).
    pub fn nearest_outline_image(
        &self,
        at: Point,
        tolerance: f64,
    ) -> Option<(PointId, f64, f64, bool)> {
        if !at.is_finite() {
            return None;
        }
        let mut best: Option<(PointId, f64, f64, bool)> = None;
        // A folded piece: also its mirrored half, not the fold segment (ticket 09).
        for (start, from, segment, mirrored) in self.outline_segment_images() {
            let (t, distance) = segment.nearest(from, at, tolerance);
            if best.is_none_or(|b| distance < b.2) {
                best = Some((start, fraction_at(&segment, from, t), distance, mirrored));
            }
        }
        best
    }

    pub(crate) fn add_notch(
        &mut self,
        id: NotchId,
        segment: PointId,
        fraction: f64,
    ) -> Result<(), CommandError> {
        check_place(self, segment, fraction)?;
        self.notches.push(Notch {
            id,
            segment,
            fraction,
        });
        Ok(())
    }

    /// Puts the notch `id` at `fraction` of the outline segment `segment`. True if it moved.
    pub(crate) fn move_notch(
        &mut self,
        id: NotchId,
        segment: PointId,
        fraction: f64,
    ) -> Result<bool, CommandError> {
        check_place(self, segment, fraction)?;
        let notch = self
            .notches
            .iter_mut()
            .find(|notch| notch.id == id)
            .ok_or(CommandError::NotchNotFound(id))?;
        let moved = (notch.segment, notch.fraction) != (segment, fraction);
        notch.segment = segment;
        notch.fraction = fraction;
        Ok(moved)
    }

    /// Deletes the notches in `ids`. True if one was in this piece.
    pub(crate) fn delete_notches(&mut self, ids: &BTreeSet<NotchId>) -> bool {
        let before = self.notches.len();
        self.notches.retain(|notch| !ids.contains(&notch.id));
        self.notches.len() != before
    }

    /// The outline segment `segment` is cut at a point: its first part (from its start point)
    /// has the arc length `first` of `total`, the second part starts at `new`. The notches on it
    /// keep their place on the curve.
    pub(crate) fn split_notches(&mut self, segment: PointId, new: PointId, first: f64, total: f64) {
        for notch in self.notches.iter_mut().filter(|n| n.segment == segment) {
            let length = notch.fraction * total;
            if length <= first {
                notch.fraction = if first > 0.0 { length / first } else { 0.0 };
            } else {
                let second = total - first;
                notch.segment = new;
                notch.fraction = if second > 0.0 {
                    ((length - first) / second).min(1.0)
                } else {
                    0.0
                };
            }
        }
    }

    /// Before the outline points in `deleted` are deleted: the notches whose segment changes
    /// (its start or end point goes), with the start point of the joined segment that they go to
    /// and their position now. Call [`Self::rehome_notches`] with it after the delete. The outline
    /// keeps 3 or more points (the caller checked).
    pub(crate) fn notches_to_rehome(
        &self,
        deleted: &BTreeSet<PointId>,
    ) -> Vec<(usize, PointId, Point)> {
        let n = self.outline.len();
        let mut moved = Vec::new();
        for (i, notch) in self.notches.iter().enumerate() {
            let Some(index) = self.segment_index(notch.segment) else {
                continue;
            };
            let end = self.outline[(index + 1) % n].start;
            if !deleted.contains(&notch.segment) && !deleted.contains(&end) {
                continue;
            }
            let mut kept = index;
            for _ in 0..n {
                if !deleted.contains(&self.outline[kept].start) {
                    break;
                }
                kept = (kept + n - 1) % n;
            }
            if let Some((at, _)) = self.notch_frame(notch) {
                moved.push((i, self.outline[kept].start, at));
            }
        }
        moved
    }

    /// After a delete: each notch goes to the nearest position on its new segment.
    pub(crate) fn rehome_notches(&mut self, moved: Vec<(usize, PointId, Point)>) {
        for (i, segment, at) in moved {
            let Some((from, curve)) = self.segment(segment) else {
                continue;
            };
            let (t, _) = curve.nearest(from, at, NEAREST_FLATTEN);
            let notch = &mut self.notches[i];
            notch.segment = segment;
            notch.fraction = fraction_at(&curve, from, t);
        }
    }

    /// The rules of notches after an edit: on an outline segment, at a fraction from 0 to 1.
    pub(crate) fn check_notches(&self) -> Result<(), CommandError> {
        for notch in &self.notches {
            check_place(self, notch.segment, notch.fraction)?;
        }
        Ok(())
    }

    /// Checks the notches of a piece read from a file.
    pub(crate) fn check_loaded_notches(&self) -> Result<(), String> {
        for notch in &self.notches {
            if self.segment_index(notch.segment).is_none() {
                return Err(format!(
                    "notch {} is on segment {}, which is not on the outline",
                    notch.id.0, notch.segment.0
                ));
            }
            if !(0.0..=1.0).contains(&notch.fraction) {
                return Err(format!(
                    "notch {} is at {}, not from 0 to 1",
                    notch.id.0, notch.fraction
                ));
            }
        }
        Ok(())
    }
}

fn check_place(piece: &Piece, segment: PointId, fraction: f64) -> Result<(), CommandError> {
    if piece.segment_index(segment).is_none() {
        return Err(CommandError::SegmentNotFound(segment));
    }
    if piece.fold() == Some(segment) {
        return Err(CommandError::NotchOnFold);
    }
    if !(0.0..=1.0).contains(&fraction) {
        return Err(CommandError::PositionNotValid);
    }
    Ok(())
}

/// The fraction of the arc length of `segment` from its start to the parameter `t`.
pub(crate) fn fraction_at(segment: &Segment, from: Point, t: f64) -> f64 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let total = segment.length(from);
    if total.is_nan() || total <= 0.0 {
        return 0.0;
    }
    match segment {
        Segment::Line { .. } => t,
        Segment::Cubic { .. } => (segment.split(from, t).0.length(from) / total).clamp(0.0, 1.0),
    }
}

/// The parameter at `fraction` of the arc length of `segment`.
pub(crate) fn t_at_fraction(segment: &Segment, from: Point, fraction: f64) -> f64 {
    match segment {
        Segment::Line { .. } => fraction.clamp(0.0, 1.0),
        Segment::Cubic { .. } => segment.t_at_length(from, fraction * segment.length(from)),
    }
}
