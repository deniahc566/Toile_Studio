//! Pleats (ticket 47): a fold of the fabric at an edge, sewn closed along the edge (the top of a
//! skirt panel, under a waistband). The piece is drawn with the pleat's fabric in it (as the
//! pattern maker cuts it), and the pleat's fold lines and direction mark are on the piece.
//!
//! A knife pleat of depth `d` takes `2 d` of the edge: its fold line `F`, its inner fold `M` at
//! `d` and its placement line `P` at `2 d`; folded, `F` lies on `P` (the visible fold, the
//! direction mark points from `F` to `P`) and the fabric between them is two layers under the
//! piece next to `F`, back to the point `Q` at `d` on the other side of `F`. A box pleat is two
//! knife pleats that turn away from each other: its two folds meet at the middle behind the
//! piece (the inverted box pleat, [`Pleat::reverse`], turns them toward each other: they meet at
//! the middle in front).
//!
//! The pleat is outline points on the edge, `depth` apart: `Q F M P` for a knife pleat (in outline
//! order, or `P M F Q` with `reverse`), seven for a box pleat (`P M F Q F M P` around the middle
//! point; reverse: `Q F M P M F Q`). Like a dart, its numbers come from its points: the edge is
//! the line from the outline point before the first point to the point after the last; the
//! position is the distance along it to the pleat's middle, the depth the distance between two
//! points. Its fold lines go square into the piece from `F`, `M` and `P` for `length` mm (shorter
//! where the outline is nearer: they stay inside the piece).
//!
//! In 3D the edge is sewn folded, as the pattern maker sews it (ticket 47 sews the folded edge;
//! a fold angle on the fold lines is ticket 52): for each knife pleat, `F → M` to `P → M` (`F` on
//! `P`, the inner fold at `M`) and `Q → F` to `M → F` (the two layers under the piece next to
//! `F`). Below the edge the fold lines are edges of the mesh, so the cloth folds there, but
//! nothing holds the folds closed: the pleat falls open as an unpressed pleat does. A seam of the
//! project along the edge (a waistband) skips the two layers (`F → M → P`).
//!
//! The rules are the dart's (`piece/darts.rs`; what they share is in `piece/runs.rs`): added on a
//! straight segment that is not the fold segment, fitting on it; an edit that takes its points out
//! of order removes it; a delete joins the edge again.
//!
//! File format (version 12): `"pleats": [{ "id": 30, "kind": "knife", "points": [25, 26, 27,
//! 28], "length": 120.0 }]` on a piece, and `"reverse": true` only for a reversed pleat; written
//! only for a piece with pleats.

use serde::{Deserialize, Serialize};

use super::runs::{EDGE_MARGIN, EdgeLine};
use super::{Piece, SegmentAt};
use crate::darts::DartValue;
use crate::error::CommandError;
use crate::geometry::{Path, Point, Segment};
use crate::id::{IdSource, PleatId, PointId};
use crate::seam::is_false;

/// The range of a pleat's depth, mm.
pub const PLEAT_DEPTH: [f64; 2] = [2.0, 200.0];
/// The range of the length of a pleat's fold lines, mm.
pub const PLEAT_LENGTH: [f64; 2] = [5.0, 2000.0];
/// A pleat's fold line stops this far from an outline that it would reach, mm.
const LINE_MARGIN: f64 = 2.0;

/// The kind of a pleat. Wire and file format: `"knife"` or `"box"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PleatKind {
    Knife,
    Box,
}

impl PleatKind {
    /// The number of outline points of a pleat of this kind.
    pub fn point_count(self) -> usize {
        match self {
            Self::Knife => 4,
            Self::Box => 7,
        }
    }
}

/// One pleat. File format: `{ "id": 30, "kind": "knife", "points": [25, 26, 27, 28], "length":
/// 120.0 }`, and `"reverse": true` for a reversed one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pleat {
    id: PleatId,
    kind: PleatKind,
    /// Its outline points on the edge, in outline order ([`PleatKind::point_count`]).
    points: Vec<PointId>,
    /// How far the fold lines go into the piece, mm.
    length: f64,
    /// Pressed from the edge to the far side of the piece, a skirt's hem (v2 ticket 24): the
    /// fold and inner fold lines go across the piece, so that the cloth starts folded along them.
    #[serde(default, skip_serializing_if = "is_false")]
    pressed: bool,
    /// A knife pleat: the fold faces the start of the edge (`P M F Q`). A box pleat: the inverted
    /// box pleat (its folds meet in front).
    #[serde(default, skip_serializing_if = "is_false")]
    reverse: bool,
}

impl Pleat {
    /// A pleat of a drafted template piece (v2 ticket 18).
    pub(super) fn new(
        id: PleatId,
        kind: PleatKind,
        points: Vec<PointId>,
        length: f64,
        reverse: bool,
        pressed: bool,
    ) -> Self {
        Self {
            id,
            kind,
            points,
            length,
            reverse,
            pressed,
        }
    }

    /// A new ID for a copy of the piece (`copy.rs`), with its new points.
    pub(super) fn renumber(&mut self, id: PleatId, point: impl Fn(PointId) -> PointId) {
        self.id = id;
        self.points.iter_mut().for_each(|p| *p = point(*p));
    }

    /// The image of a pleat on the mirrored half of an unfolded piece (`Piece::mirror_runs`).
    pub(super) fn image(&self, id: PleatId, points: Vec<PointId>, reverse: bool) -> Pleat {
        Pleat {
            id,
            points,
            reverse,
            ..self.clone()
        }
    }

    /// The points in the other outline order (the piece is turned over). A knife pleat folds
    /// the other way then.
    pub(super) fn turn_over(&mut self, knife: bool) {
        self.points.reverse();
        self.reverse ^= knife;
    }

    pub fn id(&self) -> PleatId {
        self.id
    }

    pub fn kind(&self) -> PleatKind {
        self.kind
    }

    pub fn points(&self) -> &[PointId] {
        &self.points
    }

    pub fn length(&self) -> f64 {
        self.length
    }

    pub fn reverse(&self) -> bool {
        self.reverse
    }

    /// True if the pleat is pressed to the far side of the piece.
    pub fn pressed(&self) -> bool {
        self.pressed
    }

    /// The knife pleats of the pleat: each as four of its outline points in outline order and
    /// true if it folds toward the edge's end (`Q F M P`), false if toward its start (`P M F Q`).
    /// A box pleat is two, the second from the middle point. (A pleat has the points of its kind:
    /// the commands make them, a file is checked.)
    pub fn knives(&self) -> Vec<([PointId; 4], bool)> {
        let p = &self.points;
        let four = |k: usize| [p[k], p[k + 1], p[k + 2], p[k + 3]];
        knife_starts(self.kind, self.reverse)
            .into_iter()
            .map(|(k, forward)| (four(k), forward))
            .collect()
    }
}

/// Each knife of a pleat: the place of its first of four points among the pleat's points, and
/// the way it folds ([`Pleat::knives`]).
pub(crate) fn knife_starts(kind: PleatKind, reverse: bool) -> Vec<(usize, bool)> {
    match kind {
        PleatKind::Knife => vec![(0, !reverse)],
        PleatKind::Box => vec![(0, reverse), (3, !reverse)],
    }
}

/// The numbers of a pleat, as `addPleat` and `setPleat` take them (mm).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PleatSize {
    pub kind: PleatKind,
    /// From the edge's start along the edge to the middle of the pleat.
    pub position: f64,
    /// The distance between its fold lines.
    pub depth: f64,
    /// How far its fold lines go into the piece.
    pub length: f64,
    pub reverse: bool,
}

impl PleatSize {
    pub(crate) fn check(&self) -> Result<(), CommandError> {
        if !self.position.is_finite() {
            return Err(CommandError::NotOnSegment);
        }
        DartValue::Depth.check(self.depth)?;
        DartValue::FoldLength.check(self.length)
    }

    /// The distances along the edge of the pleat's points, if they fit on an edge of this length.
    fn offsets(&self, edge_length: f64) -> Result<Vec<f64>, CommandError> {
        let count = self.kind.point_count();
        let first = self.position - 0.5 * (count - 1) as f64 * self.depth;
        let offsets: Vec<f64> = (0..count).map(|k| first + k as f64 * self.depth).collect();
        if first < EDGE_MARGIN || offsets[count - 1] > edge_length - EDGE_MARGIN {
            return Err(CommandError::NotOnSegment);
        }
        Ok(offsets)
    }
}

/// The role of a fold line of a pleat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PleatLineKind {
    /// The visible fold, `F`.
    Fold,
    /// The inner fold, `M`.
    Inner,
    /// Where the fold goes, `P`.
    Placement,
}

/// One fold line of a pleat, mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PleatLine {
    pub kind: PleatLineKind,
    /// The outline point where it starts.
    pub point: PointId,
    pub from: Point,
    pub to: Point,
}

impl PleatLine {
    /// The line as an open path, mm (the mesher follows it, as an internal line).
    pub fn path(&self) -> Path {
        open_line(self.from, self.to)
    }
}

/// What a pleat is now: its edge and numbers, from its points.
#[derive(Debug, Clone, PartialEq)]
pub struct PleatShape {
    pub edge: EdgeLine,
    pub size: PleatSize,
    /// Its fold lines, inside the piece.
    pub lines: Vec<PleatLine>,
    /// The direction marks: from each fold line toward its placement line, on the edge line, mm.
    pub arrows: Vec<(Point, Point)>,
}

impl Piece {
    /// The pleats, in the order they were added.
    pub fn pleats(&self) -> &[Pleat] {
        &self.pleats
    }

    pub fn pleat(&self, id: PleatId) -> Option<&Pleat> {
        self.pleats.iter().find(|pleat| pleat.id == id)
    }

    /// The edge, numbers, fold lines and direction marks of a pleat, or `None` if its points are
    /// not in order on the outline or its edge has no length.
    pub fn pleat_shape(&self, pleat: &Pleat) -> Option<PleatShape> {
        self.pleat_shape_with(pleat, self.clockwise())
    }

    /// The edge and the numbers of a pleat, without its lines (lighter than
    /// [`Piece::pleat_shape`]), or `None` if its points are not in order on the outline or its edge
    /// has no length.
    pub fn pleat_size(&self, pleat: &Pleat) -> Option<(EdgeLine, PleatSize)> {
        self.pleat_size_with(pleat, self.clockwise())
    }

    /// The pleats with their edges and numbers (those whose points are in order).
    pub fn pleat_sizes(&self) -> impl Iterator<Item = (&Pleat, EdgeLine, PleatSize)> + '_ {
        let clockwise = self.clockwise();
        self.pleats.iter().filter_map(move |pleat| {
            let (edge, size) = self.pleat_size_with(pleat, clockwise)?;
            Some((pleat, edge, size))
        })
    }

    /// [`Piece::pleat_size`] with the outline's winding ([`Piece::clockwise`]): the distances of
    /// the run's ends along its edge line.
    fn pleat_size_with(&self, pleat: &Pleat, clockwise: bool) -> Option<(EdgeLine, PleatSize)> {
        let edge = self.run_edge(&pleat.points, clockwise)?;
        let first = edge.along_of(self.points[pleat.points.first()?]);
        let last = edge.along_of(self.points[pleat.points.last()?]);
        let size = PleatSize {
            kind: pleat.kind,
            position: 0.5 * (first + last),
            depth: (last - first) / (pleat.points.len() - 1) as f64,
            length: pleat.length,
            reverse: pleat.reverse,
        };
        Some((edge, size))
    }

    /// [`Piece::pleat_shape`] with the outline's winding ([`Piece::clockwise`]).
    fn pleat_shape_with(&self, pleat: &Pleat, clockwise: bool) -> Option<PleatShape> {
        let (edge, size) = self.pleat_size_with(pleat, clockwise)?;
        let polygon = self.outline_polygon();
        let mut lines: Vec<PleatLine> = Vec::new();
        let mut arrows = Vec::new();
        for (four, forward) in pleat.knives() {
            // Q F M P, or P M F Q.
            let [_, f, m, p] = if forward {
                four
            } else {
                [four[3], four[2], four[1], four[0]]
            };
            for (kind, point) in [
                (PleatLineKind::Fold, f),
                (PleatLineKind::Inner, m),
                (PleatLineKind::Placement, p),
            ] {
                if lines.iter().any(|line| line.point == point) {
                    continue;
                }
                let start = self.points[&point];
                // A pressed fold goes across the piece, to the outline.
                let (length, margin) = if pleat.pressed && kind != PleatLineKind::Placement {
                    (f64::MAX, 0.0)
                } else {
                    (pleat.length, LINE_MARGIN)
                };
                if let Some(to) = clip_into(&polygon, start, edge.inward, length, margin) {
                    lines.push(PleatLine {
                        kind,
                        point,
                        from: start,
                        to,
                    });
                }
            }
            let (a, b) = (self.points[&f], self.points[&p]);
            let depth = (0.5 * size.depth).min(0.25 * pleat.length);
            let shift =
                |at: Point| Point::new(at.x + edge.inward.x * depth, at.y + edge.inward.y * depth);
            arrows.push((shift(a), shift(b)));
        }
        Some(PleatShape {
            edge,
            size,
            lines,
            arrows,
        })
    }

    /// The pleats with their shapes (those whose points are in order).
    pub fn pleat_shapes(&self) -> impl Iterator<Item = (&Pleat, PleatShape)> + '_ {
        let clockwise = self.clockwise();
        self.pleats
            .iter()
            .filter_map(move |pleat| Some((pleat, self.pleat_shape_with(pleat, clockwise)?)))
    }

    /// Adds the pleat `id` on the straight outline segment that starts at `segment`, with the
    /// numbers of `size`: its points from `ids`, in outline order. The caller checks the piece
    /// after it.
    pub(crate) fn add_pleat(
        &mut self,
        id: PleatId,
        segment: PointId,
        size: PleatSize,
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
        let offsets = size.offsets(edge.length)?;
        let mut points = Vec::with_capacity(offsets.len());
        let mut done = 0.0;
        for (k, &s) in offsets.iter().enumerate() {
            let point = ids.point();
            // The rest of the edge is the segment after the last new point.
            self.insert_point(
                SegmentAt::Outline(index + k),
                (s - done) / (edge.length - done),
                point,
            )?;
            self.points.insert(point, edge.at(s, 0.0));
            self.clear_step(point);
            points.push(point);
            done = s;
        }
        self.pleats.push(Pleat {
            id,
            kind: size.kind,
            points,
            length: size.length,
            reverse: size.reverse,
            pressed: false,
        });
        Ok(())
    }

    /// Puts the pleat `id` where `size` says, on its edge line. Another kind gets new points
    /// (from `ids`). True if something changed.
    pub(crate) fn set_pleat(
        &mut self,
        id: PleatId,
        size: PleatSize,
        ids: &mut IdSource,
    ) -> Result<bool, CommandError> {
        size.check()?;
        let pleat = self
            .pleat(id)
            .ok_or(CommandError::PleatNotFound(id))?
            .clone();
        let (edge, _) = self
            .pleat_size(&pleat)
            .ok_or(CommandError::PleatNotFound(id))?;
        if size.kind != pleat.kind {
            // The edge joined again, then the pleat of the other kind on it, with the same ID.
            let index = self
                .pleats
                .iter()
                .position(|p| p.id == id)
                .expect("the pleat is in the piece");
            self.close_runs(std::slice::from_ref(&pleat.points))?;
            let at = edge.from;
            self.add_pleat(id, at, size, ids)?;
            // Back in its place in the list.
            let mut added = self.pleats.pop().expect("the pleat was added");
            added.pressed = pleat.pressed;
            self.pleats.insert(index.min(self.pleats.len()), added);
            return Ok(true);
        }
        let offsets = size.offsets(edge.length)?;
        let positions: Vec<Point> = offsets.iter().map(|&s| edge.at(s, 0.0)).collect();
        let mut changed = self.move_close(&pleat.points, &positions);
        let pleat = self
            .pleats
            .iter_mut()
            .find(|p| p.id == id)
            .expect("the pleat is in the piece");
        changed |= pleat.length != size.length || pleat.reverse != size.reverse;
        pleat.length = size.length;
        pleat.reverse = size.reverse;
        Ok(changed)
    }
}

/// An open path of one line.
fn open_line(from: Point, to: Point) -> Path {
    Path {
        start: from,
        segments: vec![Segment::Line { to }],
        closed: false,
    }
}

/// The end of the line from `start` (on the outline) along the unit `direction` for `length` mm,
/// or `margin` before the first edge of `polygon` that it reaches; `None` if that leaves less
/// than [`LINE_MARGIN`]. With `length` [`f64::MAX`] the line goes to an edge: `None` if it
/// reaches none.
fn clip_into(
    polygon: &[Point],
    start: Point,
    direction: Point,
    length: f64,
    margin: f64,
) -> Option<Point> {
    let mut reach = length;
    let n = polygon.len();
    for i in 0..n {
        let (c, d) = (polygon[i], polygon[(i + 1) % n]);
        // start + s · direction = c + u · (d − c), 0 ≤ u ≤ 1.
        let e = Point::new(d.x - c.x, d.y - c.y);
        let denominator = direction.x * e.y - direction.y * e.x;
        if denominator.abs() < 1e-12 {
            continue;
        }
        let w = Point::new(c.x - start.x, c.y - start.y);
        let s = (w.x * e.y - w.y * e.x) / denominator;
        let u = (w.x * direction.y - w.y * direction.x) / denominator;
        if (0.0..=1.0).contains(&u) && s > 1e-6 {
            reach = reach.min(s - margin);
        }
    }
    (LINE_MARGIN..f64::MAX)
        .contains(&reach)
        .then(|| Point::new(start.x + direction.x * reach, start.y + direction.y * reach))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// v2 ticket 24: a pressed fold goes to the outline; a ray that meets none of its edges has
    /// no end, not one near 1e308 mm.
    #[test]
    fn a_line_without_a_length_ends_on_the_outline_or_not_at_all() {
        let square =
            [(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)].map(|(x, y)| Point::new(x, y));
        let down = Point::new(0.0, 1.0);
        let end = clip_into(&square, Point::new(50.0, 0.0), down, f64::MAX, 0.0);
        assert_eq!(end, Some(Point::new(50.0, 100.0)));
        let away = clip_into(&square, Point::new(50.0, 100.0), down, f64::MAX, 0.0);
        assert_eq!(away, None);
    }
}
