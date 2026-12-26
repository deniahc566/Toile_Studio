//! The seam allowance of a piece (ticket 07): one width for the piece, and a width of its own for
//! some outline segments (an override), in mm. 0 is no allowance. The cutting line is the
//! geometry of `offset.rs`; the commands are in `allowance.rs`.
//!
//! An override belongs to the segment by its start point (as a notch or a seam does): when a
//! point is added on the segment, the two new segments keep the override; when points are
//! deleted, the joined segment keeps the override of its first segment (the one whose start point
//! stays), and the overrides of the segments that go are removed.
//!
//! A folded piece (ticket 09): the cutting line goes around the full piece
//! ([`Piece::geometry`]), and a mirrored segment has the width of its real segment. The fold
//! segment is not an edge (it is inside the full piece), so it has no allowance. Unfold gives the
//! new mirrored segments the overrides of their real segments.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::Piece;
use crate::allowance::{DEFAULT_ALLOWANCE, is_valid_allowance};
use crate::geometry::Point;
use crate::id::PointId;
use crate::offset::{AllowanceError, OffsetSegment, cutting_line};

/// The seam allowance of a piece. File format: `{ "width": 10.0, "segments": { "7": 15.0 } }`
/// (the keys are the start points of outline segments). Files of versions 1 to 6 do not have it:
/// the piece gets [`DEFAULT_ALLOWANCE`] and no overrides.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Allowance {
    /// The width of every outline segment without a width of its own, mm.
    width: f64,
    /// The widths of single outline segments, by their start point, mm.
    segments: BTreeMap<PointId, f64>,
    /// The elastics of outline segments (v2 ticket 37, `elastic.rs`), by their start point: the
    /// elastic's length as a share of the edge's. Kept here to follow each segment through the
    /// same edits as its width.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    elastic: BTreeMap<PointId, f64>,
}

impl Default for Allowance {
    fn default() -> Self {
        Self {
            width: DEFAULT_ALLOWANCE,
            segments: BTreeMap::new(),
            elastic: BTreeMap::new(),
        }
    }
}

impl Allowance {
    /// Only the overrides of the segments that `keep` takes.
    pub(super) fn retain(&mut self, keep: impl Fn(PointId) -> bool) {
        self.segments.retain(|&start, _| keep(start));
        self.elastic.retain(|&start, _| keep(start));
    }

    /// The overrides under new segment keys.
    pub(super) fn rekey(&mut self, point: impl Fn(PointId) -> PointId) {
        let moved = |map: &mut BTreeMap<PointId, f64>| {
            *map = std::mem::take(map)
                .into_iter()
                .map(|(id, value)| (point(id), value))
                .collect();
        };
        moved(&mut self.segments);
        moved(&mut self.elastic);
    }

    /// The elastic of the outline segment that starts at `start`, if it has one.
    pub fn elastic(&self, start: PointId) -> Option<f64> {
        self.elastic.get(&start).copied()
    }

    /// The elastics: (start point of the segment, ratio), in the order of the IDs.
    pub fn elastics(&self) -> impl Iterator<Item = (PointId, f64)> + '_ {
        self.elastic.iter().map(|(&id, &ratio)| (id, ratio))
    }

    /// The width of the piece, mm.
    pub fn width(&self) -> f64 {
        self.width
    }

    /// The overrides: (start point of the segment, width in mm), in the order of the IDs.
    pub fn segments(&self) -> impl Iterator<Item = (PointId, f64)> + '_ {
        self.segments.iter().map(|(&id, &width)| (id, width))
    }
}

impl Piece {
    pub fn allowance(&self) -> &Allowance {
        &self.allowance
    }

    /// The seam allowance of the outline segment that starts at `start`: its own width, or the
    /// width of the piece.
    pub fn segment_allowance(&self, start: PointId) -> f64 {
        self.allowance
            .segments
            .get(&start)
            .copied()
            .unwrap_or(self.allowance.width)
    }

    /// True if some edge has a seam allowance wider than 0 (the fold segment is not an edge).
    pub fn has_allowance(&self) -> bool {
        self.outline
            .iter()
            .any(|s| Some(s.start) != self.fold && self.segment_allowance(s.start) > 0.0)
    }

    /// The cutting line: the outline offset by the seam allowance, as a closed polyline in mm
    /// (the last point is not the first again), in the direction of the outline. `tolerance` is
    /// the largest distance between the polyline and the true offset of a curve, mm. With no
    /// allowance, the flattened outline.
    pub fn cutting_line(&self, tolerance: f64) -> Result<Vec<Point>, AllowanceError> {
        let geometry = self.geometry();
        let segments: Vec<OffsetSegment> = geometry
            .outline
            .segments_from()
            .zip(&geometry.segments)
            .map(|((from, segment), full)| OffsetSegment {
                from,
                segment,
                width: self.segment_allowance(full.segment),
            })
            .collect();
        cutting_line(&segments, tolerance)
    }

    /// Returns true if the width changed.
    pub(crate) fn set_allowance_width(&mut self, width: f64) -> bool {
        let changed = self.allowance.width != width;
        self.allowance.width = width;
        changed
    }

    /// Gives the outline segment that starts at `start` its own width, or (`None`) the width of
    /// the piece again. Returns true if something changed.
    pub(crate) fn set_segment_allowance(&mut self, start: PointId, width: Option<f64>) -> bool {
        match width {
            Some(width) => self.allowance.segments.insert(start, width) != Some(width),
            None => self.allowance.segments.remove(&start).is_some(),
        }
    }

    /// Puts an elastic of `ratio` on the outline segment that starts at `start`, or (`None`)
    /// takes it off. Returns true if something changed.
    pub(crate) fn set_segment_elastic(&mut self, start: PointId, ratio: Option<f64>) -> bool {
        match ratio {
            Some(ratio) => self.allowance.elastic.insert(start, ratio) != Some(ratio),
            None => self.allowance.elastic.remove(&start).is_some(),
        }
    }

    /// The new outline segment that starts at `new` gets the override of `segment`, if it has
    /// one: the second part of a segment cut at the new point, or the image of a segment when a
    /// piece is unfolded.
    pub(crate) fn copy_allowance(&mut self, segment: PointId, new: PointId) {
        if let Some(&width) = self.allowance.segments.get(&segment) {
            self.allowance.segments.insert(new, width);
        }
        if let Some(&ratio) = self.allowance.elastic.get(&segment) {
            self.allowance.elastic.insert(new, ratio);
        }
    }

    /// The new outline segment that starts at `new` gets the elastic of `segment`.
    pub(crate) fn copy_elastic(&mut self, segment: PointId, new: PointId) {
        let ratio = self.allowance.elastic(segment);
        self.set_segment_elastic(new, ratio);
    }

    /// After a delete: removes the overrides of segments that are no longer on the outline.
    pub(crate) fn prune_allowance(&mut self) {
        let outline = &self.outline;
        let on_outline = |start: &PointId| outline.iter().any(|s| s.start == *start);
        self.allowance.segments.retain(|start, _| on_outline(start));
        self.allowance.elastic.retain(|start, _| on_outline(start));
    }

    /// The checks of a piece from a file (`document.rs`): widths that are valid, and overrides
    /// for outline segments only.
    pub(crate) fn check_loaded_allowance(&self) -> Result<(), String> {
        if !is_valid_allowance(self.allowance.width) {
            return Err("the seam allowance is not valid".to_owned());
        }
        for (&start, &width) in &self.allowance.segments {
            if !is_valid_allowance(width) {
                return Err(format!(
                    "the seam allowance of the segment at point {} is not valid",
                    start.0
                ));
            }
            if self.segment_index(start).is_none() {
                return Err(format!(
                    "a seam allowance is for point {}, which does not start an outline segment",
                    start.0
                ));
            }
        }
        for (&start, &ratio) in &self.allowance.elastic {
            if !crate::elastic::is_valid_ratio(ratio) || self.segment_index(start).is_none() {
                return Err(format!("the elastic at point {} is not valid", start.0));
            }
        }
        Ok(())
    }
}
