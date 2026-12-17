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
//! project along the edge (a waistband) skips the two layers (`F → M → P`,
//! [`Piece::intake_segments`]).
//!
//! The rules are the dart's (`piece/darts.rs`): added on a straight segment that is not the fold
//! segment, fitting on it; an edit that takes its points out of order removes it; `deletePleats`
//! joins the edge again.
//!
//! File format (version 12): `"pleats": [{ "id": 30, "kind": "knife", "points": [25, 26, 27,
//! 28], "length": 120.0 }]` on a piece, and `"reverse": true` only for a reversed pleat; written
//! only for a piece with pleats.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::darts::{EDGE_MARGIN, EdgeLine};
use super::{Piece, SegmentAt};
use crate::error::CommandError;
use crate::geometry::{Path, Point, Segment};
use crate::id::{IdSource, PleatId, PointId};
use crate::seam::EdgeSpan;

/// The range of a pleat's depth, mm.
pub const PLEAT_DEPTH: [f64; 2] = [2.0, 200.0];
/// The range of the length of a pleat's fold lines, mm.
pub const PLEAT_LENGTH: [f64; 2] = [5.0, 2000.0];
/// A pleat's fold line stops this far from an outline that it would reach, mm.
const LINE_MARGIN: f64 = 2.0;
/// The flattening tolerance of the outline for the fold lines, mm.
const LINE_FLATTEN: f64 = 0.01;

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
    /// A knife pleat: the fold faces the start of the edge (`P M F Q`). A box pleat: the inverted
    /// box pleat (its folds meet in front).
    #[serde(default, skip_serializing_if = "is_false")]
    reverse: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

impl Pleat {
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

    /// The knife pleats of the pleat: each as four of its outline points in outline order and
    /// true if it folds toward the edge's end (`Q F M P`), false if toward its start (`P M F Q`).
    /// A box pleat is two, the second from the middle point.
    pub fn knives(&self) -> Vec<([PointId; 4], bool)> {
        let p = &self.points;
        let four = |k: usize| [p[k], p[k + 1], p[k + 2], p[k + 3]];
        match (self.kind, p.len()) {
            (PleatKind::Knife, 4) => vec![(four(0), !self.reverse)],
            (PleatKind::Box, 7) => vec![(four(0), self.reverse), (four(3), !self.reverse)],
            _ => Vec::new(),
        }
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
        use crate::darts::DartValue;
        let within =
            |value: f64, [min, max]: [f64; 2]| value.is_finite() && (min..=max).contains(&value);
        if !self.position.is_finite() {
            return Err(CommandError::NotOnSegment);
        }
        if !within(self.depth, PLEAT_DEPTH) {
            return Err(CommandError::DartValueNotValid(DartValue::Depth));
        }
        if !within(self.length, PLEAT_LENGTH) {
            return Err(CommandError::DartValueNotValid(DartValue::FoldLength));
        }
        Ok(())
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

    /// The pleat that has this outline point, if any.
    pub fn pleat_of_point(&self, point: PointId) -> Option<&Pleat> {
        self.pleats
            .iter()
            .find(|pleat| pleat.points.contains(&point))
    }

    /// The edge, numbers, fold lines and direction marks of a pleat, or `None` if its points are
    /// not in order on the outline or its edge has no length.
    pub fn pleat_shape(&self, pleat: &Pleat) -> Option<PleatShape> {
        if pleat.points.len() != pleat.kind.point_count() {
            return None;
        }
        let (from, to) = self.run_ends(&pleat.points)?;
        let edge = self.edge_line(from, to)?;
        let along: Vec<f64> = pleat
            .points
            .iter()
            .map(|id| edge.along_of(self.points[id]))
            .collect();
        let count = along.len();
        let size = PleatSize {
            kind: pleat.kind,
            position: 0.5 * (along[0] + along[count - 1]),
            depth: (along[count - 1] - along[0]) / (count - 1) as f64,
            length: pleat.length,
            reverse: pleat.reverse,
        };
        let polygon = self.outline_points();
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
                if let Some(to) = clip_into(&polygon, start, edge.inward, pleat.length) {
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
        self.pleats
            .iter()
            .filter_map(|pleat| Some((pleat, self.pleat_shape(pleat)?)))
    }

    /// The fold lines of the pleats as open paths, mm, then for a folded piece their mirror
    /// images: what the mesher follows (ticket 11's internal lines). The flag is true for an image.
    pub fn pleat_line_images(&self) -> Vec<(Path, bool)> {
        let mut out: Vec<(Path, bool)> = self
            .pleat_shapes()
            .flat_map(|(_, shape)| shape.lines)
            .map(|line| (open_line(line.from, line.to), false))
            .collect();
        if let Some(mirror) = self.mirror() {
            let images: Vec<_> = out
                .iter()
                .map(|(path, _)| (mirror.path(path), true))
                .collect();
            out.extend(images);
        }
        out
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
            points.push(point);
            done = s;
        }
        self.pleats.push(Pleat {
            id,
            kind: size.kind,
            points,
            length: size.length,
            reverse: size.reverse,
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
        let shape = self
            .pleat_shape(&pleat)
            .ok_or(CommandError::PleatNotFound(id))?;
        if size.kind != pleat.kind {
            // The edge joined again, then the pleat of the other kind on it, with the same ID.
            let index = self
                .pleats
                .iter()
                .position(|p| p.id == id)
                .expect("the pleat is in the piece");
            self.close_runs(std::slice::from_ref(&pleat.points))?;
            let at = shape.edge.from;
            self.add_pleat(id, at, size, ids)?;
            // Back in its place in the list.
            let added = self.pleats.pop().expect("the pleat was added");
            self.pleats.insert(index.min(self.pleats.len()), added);
            return Ok(true);
        }
        let offsets = size.offsets(shape.edge.length)?;
        let positions: Vec<Point> = offsets.iter().map(|&s| shape.edge.at(s, 0.0)).collect();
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

    /// Deletes the pleats in `ids`: their points go, and each edge is one segment again. True if
    /// one was in this piece.
    pub(crate) fn delete_pleats(&mut self, ids: &BTreeSet<PleatId>) -> Result<bool, CommandError> {
        let runs: Vec<Vec<PointId>> = self
            .pleats
            .iter()
            .filter(|pleat| ids.contains(&pleat.id))
            .map(|pleat| pleat.points.clone())
            .collect();
        if runs.is_empty() {
            return Ok(false);
        }
        self.close_runs(&runs)?;
        Ok(true)
    }

    /// After an edit: removes the pleats whose points are no longer in order on the outline.
    /// Returns how many.
    pub(crate) fn settle_pleats(&mut self) -> usize {
        let before = self.pleats.len();
        let valid: Vec<bool> = self
            .pleats
            .iter()
            .map(|pleat| {
                pleat.points.len() == pleat.kind.point_count()
                    && self.run_ends(&pleat.points).is_some()
            })
            .collect();
        let mut index = 0;
        self.pleats.retain(|_| {
            index += 1;
            valid[index - 1]
        });
        before - self.pleats.len()
    }

    /// Checks the pleats of a piece read from a file: as many points as the kind needs, in order
    /// on the outline, and a fold line length in its range.
    pub(crate) fn check_loaded_pleats(&self) -> Result<(), String> {
        for pleat in &self.pleats {
            let id = pleat.id.0;
            if pleat.points.len() != pleat.kind.point_count() {
                return Err(format!("pleat {id}: the number of points is not valid"));
            }
            if self.run_ends(&pleat.points).is_none() {
                return Err(format!(
                    "pleat {id}: its points are not in order on the outline"
                ));
            }
            if !(pleat.length.is_finite()
                && (PLEAT_LENGTH[0]..=PLEAT_LENGTH[1]).contains(&pleat.length))
            {
                return Err(format!("pleat {id}: the fold line length is not valid"));
            }
        }
        Ok(())
    }

    /// The outline as a closed polygon, mm (curves flattened).
    fn outline_points(&self) -> Vec<Point> {
        let mut polygon = Vec::new();
        self.path().flatten(LINE_FLATTEN, |p| polygon.push(p));
        polygon
    }
}

/// Darts and pleats together.
impl Piece {
    /// The outline segments (by their start points) between two points of a dart or a pleat:
    /// its legs, its folds. No other dart or pleat goes on them.
    pub fn run_segments(&self) -> BTreeSet<PointId> {
        let mut out = BTreeSet::new();
        for dart in &self.darts {
            out.extend([dart.start(), dart.apex()]);
        }
        for pleat in &self.pleats {
            out.extend(&pleat.points[..pleat.points.len().saturating_sub(1)]);
        }
        out
    }

    /// The outline segments (by their start points) that a dart or a pleat takes in: the legs of
    /// each dart and the two layers of each knife pleat (`F → M → P`). A seam of the project over
    /// them does not sew them (they are sewn by their dart or pleat, [`Piece::dart_seams`]).
    pub fn intake_segments(&self) -> BTreeSet<PointId> {
        let mut out = BTreeSet::new();
        for dart in &self.darts {
            out.extend([dart.start(), dart.apex()]);
        }
        for pleat in &self.pleats {
            for ([a, b, c, _], forward) in pleat.knives() {
                out.extend(if forward { [b, c] } else { [a, b] });
            }
        }
        out
    }

    /// The seams that close the darts and fold the pleats of this piece: pairs of sides on the
    /// piece itself, as a seam's (side B runs against its outline order, `Seam::reversed`
    /// false). Each dart: `start → apex` with `end → apex`. Each knife pleat (`Q F M P`):
    /// `F → M` with `P → M`, and `Q → F` with `M → F`. Only darts and pleats whose points are in
    /// order. With the dart's or the pleat's ID.
    pub fn dart_seams(&self) -> Vec<(u64, EdgeSpan, EdgeSpan)> {
        let id = self.id();
        let span = |from: PointId, to: PointId| EdgeSpan::new(id, from, to);
        let mut out = Vec::new();
        for dart in &self.darts {
            if self.run_ends(&dart.points()).is_some() {
                out.push((
                    dart.id().0,
                    span(dart.start(), dart.apex()),
                    span(dart.apex(), dart.end()),
                ));
            }
        }
        for pleat in &self.pleats {
            if pleat.points.len() != pleat.kind.point_count()
                || self.run_ends(&pleat.points).is_none()
            {
                continue;
            }
            for ([a, b, c, d], forward) in pleat.knives() {
                if forward {
                    // Q F M P: F → M with P → M, Q → F with M → F.
                    out.push((pleat.id.0, span(b, c), span(c, d)));
                    out.push((pleat.id.0, span(a, b), span(b, c)));
                } else {
                    // P M F Q: F → M is c → b against the outline: the sides run from F and Q.
                    out.push((pleat.id.0, span(a, b), span(b, c)));
                    out.push((pleat.id.0, span(c, d), span(b, c)));
                }
            }
        }
        out
    }

    /// The IDs of the darts and pleats (for the unique ID check of a file).
    pub(crate) fn dart_ids(&self) -> impl Iterator<Item = u64> + '_ {
        self.darts
            .iter()
            .map(|d| d.id().0)
            .chain(self.pleats.iter().map(|p| p.id.0))
    }

    /// The piece's darts and pleats on the mirrored half too, after `unfolded`: `images` maps each
    /// outline point of the half to its image (the fold ends to themselves). The images run the
    /// other way round the outline, so a knife pleat's image folds the other way.
    pub(crate) fn mirror_darts(
        &mut self,
        images: &std::collections::BTreeMap<PointId, PointId>,
        ids: &mut IdSource,
    ) {
        let darts: Vec<_> = self.darts.clone();
        for dart in darts {
            // In outline order the images are the image of `end`, of the apex, of `start`.
            let images: Option<Vec<PointId>> = dart
                .points()
                .iter()
                .rev()
                .map(|p| images.get(p).copied())
                .collect();
            if let Some(images) = images
                && images.iter().all(|p| !dart.points().contains(p))
            {
                self.darts.push(super::darts::Dart::new(
                    ids.dart(),
                    [images[0], images[1], images[2]],
                ));
            }
        }
        let pleats: Vec<_> = self.pleats.clone();
        for pleat in pleats {
            let points: Option<Vec<PointId>> = pleat
                .points
                .iter()
                .rev()
                .map(|p| images.get(p).copied())
                .collect();
            if let Some(points) = points
                && points.iter().all(|p| !pleat.points.contains(p))
            {
                self.pleats.push(Pleat {
                    id: ids.pleat(),
                    points,
                    reverse: match pleat.kind {
                        PleatKind::Knife => !pleat.reverse,
                        PleatKind::Box => pleat.reverse,
                    },
                    ..pleat
                });
            }
        }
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
/// or [`LINE_MARGIN`] before the first edge of `polygon` that it reaches; `None` if that leaves
/// less than [`LINE_MARGIN`].
fn clip_into(polygon: &[Point], start: Point, direction: Point, length: f64) -> Option<Point> {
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
            reach = reach.min(s - LINE_MARGIN);
        }
    }
    (reach >= LINE_MARGIN)
        .then(|| Point::new(start.x + direction.x * reach, start.y + direction.y * reach))
}
