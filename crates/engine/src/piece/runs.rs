//! What darts and pleats share (ticket 47): each is a run of outline points in a row, on a
//! straight edge from the outline point before the run to the point after it ([`EdgeLine`]). The
//! models are in `piece/darts.rs` and `piece/pleats.rs`.
//!
//! - A run is valid while its points are in order on the outline and its edge has a length
//!   ([`Piece::run_edge`]). An edit that breaks it removes its dart or pleat in the same command
//!   ([`Piece::settle_runs`]); a file with one is damaged ([`Piece::check_loaded_runs`]).
//! - A point is in one dart or pleat only, and no other one goes between the points of a run
//!   ([`Piece::run_segments`]).
//! - Deleting a dart or a pleat deletes its points: the edge is one segment again
//!   ([`Piece::close_runs`]).

use std::collections::{BTreeMap, BTreeSet};

use super::darts::Dart;
use super::pleats::{Pleat, PleatKind};
use super::{Curve, Piece};
use crate::error::CommandError;
use crate::geometry::Point;
use crate::id::{DartId, IdSource, PleatId, PointId};
use crate::seam::EdgeSpan;

/// A dart or a pleat ends at least this far from the ends of its edge, mm; a dart's apex is at
/// least this far from the other edges.
pub const EDGE_MARGIN: f64 = 1.0;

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
    /// The line from `a` (the point `from`) to `b`, with the inside on the right of the direction
    /// of travel when `clockwise` (y down). `None` if they are at the same place.
    fn new(from: PointId, to: PointId, a: Point, b: Point, clockwise: bool) -> Option<EdgeLine> {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let length = dx.hypot(dy);
        if !(length > 0.0 && length.is_finite()) {
            return None;
        }
        let along = Point::new(dx / length, dy / length);
        let side = if clockwise { 1.0 } else { -1.0 };
        Some(EdgeLine {
            from,
            to,
            origin: a,
            along,
            inward: Point::new(-along.y * side, along.x * side),
            length,
        })
    }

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

/// A dart or a pleat. Wire format: `{ "type": "dart", "id": 20 }` or `{ "type": "pleat", "id": 30 }`.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(tag = "type", content = "id", rename_all = "camelCase")]
pub enum Run {
    Dart(DartId),
    Pleat(PleatId),
}

impl Piece {
    /// True if the outline goes clockwise on the screen: the inside is on the right.
    pub(crate) fn clockwise(&self) -> bool {
        self.path().signed_area() >= 0.0
    }

    /// The straight line of the edge from the outline point `from` to `to` and its frame, or
    /// `None` if they are not outline points or are at the same place.
    pub fn edge_line(&self, from: PointId, to: PointId) -> Option<EdgeLine> {
        self.segment_index(from)?;
        self.segment_index(to)?;
        EdgeLine::new(
            from,
            to,
            self.point(from)?,
            self.point(to)?,
            self.clockwise(),
        )
    }

    /// The edge of a run of outline points: the line from the outline point just before it to the
    /// point just after it, or `None` if the points are not in order on the outline, the run leaves
    /// no other point, or the edge has no length. `clockwise`: [`Piece::clockwise`].
    pub(crate) fn run_edge(&self, run: &[PointId], clockwise: bool) -> Option<EdgeLine> {
        let n = self.outline.len();
        let first = self.segment_index(*run.first()?)?;
        if run.len() + 1 > n {
            return None;
        }
        let in_order = run
            .iter()
            .enumerate()
            .all(|(k, &point)| self.outline[(first + k) % n].start == point);
        if !in_order {
            return None;
        }
        let from = self.outline[(first + n - 1) % n].start;
        let to = self.outline[(first + run.len()) % n].start;
        EdgeLine::new(from, to, self.points[&from], self.points[&to], clockwise)
    }

    /// After an edit: removes the darts and pleats whose runs are no longer valid (see the module
    /// docs). Returns how many.
    pub(crate) fn settle_runs(&mut self) -> usize {
        let clockwise = self.clockwise();
        let (darts, pleats) = (
            std::mem::take(&mut self.darts),
            std::mem::take(&mut self.pleats),
        );
        let before = darts.len() + pleats.len();
        let darts: Vec<Dart> = darts
            .into_iter()
            .filter(|d| self.run_edge(&d.points(), clockwise).is_some())
            .collect();
        let pleats: Vec<Pleat> = pleats
            .into_iter()
            .filter(|p| self.run_edge(p.points(), clockwise).is_some())
            .collect();
        self.darts = darts;
        self.pleats = pleats;
        before - self.darts.len() - self.pleats.len()
    }

    /// Checks the darts and pleats of a piece read from a file: valid runs, as many points as a
    /// pleat's kind needs, its fold line length in range, each point in one run only.
    pub(crate) fn check_loaded_runs(&self) -> Result<(), String> {
        let clockwise = self.clockwise();
        let mut seen = BTreeSet::new();
        let runs = self
            .darts
            .iter()
            .map(|d| (format!("dart {}", d.id().0), d.points().to_vec()))
            .chain(
                self.pleats
                    .iter()
                    .map(|p| (format!("pleat {}", p.id().0), p.points().to_vec())),
            );
        for (name, run) in runs {
            if self.run_edge(&run, clockwise).is_none() {
                return Err(format!(
                    "{name}: its points are not in order on the outline"
                ));
            }
            if let Some(point) = run.iter().find(|p| !seen.insert(**p)) {
                return Err(format!(
                    "{name}: point {} is in another dart or pleat",
                    point.0
                ));
            }
        }
        for pleat in &self.pleats {
            if pleat.points().len() != pleat.kind().point_count() {
                return Err(format!(
                    "pleat {}: the number of points is not valid",
                    pleat.id().0
                ));
            }
            if crate::darts::DartValue::FoldLength
                .check(pleat.length())
                .is_err()
            {
                return Err(format!(
                    "pleat {}: the fold line length is not valid",
                    pleat.id().0
                ));
            }
        }
        Ok(())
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

    /// Deletes runs of outline points (of darts and pleats) and the darts and pleats on them, and
    /// joins each edge again: one line from the point before the run to the point after it (a
    /// curve if a segment of the run was one). The outline keeps 3 or more points.
    pub(crate) fn close_runs(&mut self, runs: &[Vec<PointId>]) -> Result<(), CommandError> {
        let points: BTreeSet<PointId> = runs.iter().flatten().copied().collect();
        self.darts
            .retain(|dart| !dart.points().iter().any(|p| points.contains(p)));
        self.pleats
            .retain(|pleat| !pleat.points().iter().any(|p| points.contains(p)));
        self.delete_points(&points).map(|_| ())
    }

    /// Deletes the darts and pleats in `darts` and `pleats`: their points go, and each edge is one
    /// segment again. True if one was in this piece.
    pub(crate) fn delete_runs(
        &mut self,
        darts: &BTreeSet<DartId>,
        pleats: &BTreeSet<PleatId>,
    ) -> Result<bool, CommandError> {
        let runs: Vec<Vec<PointId>> = self
            .darts
            .iter()
            .filter(|d| darts.contains(&d.id()))
            .map(|d| d.points().to_vec())
            .chain(
                self.pleats
                    .iter()
                    .filter(|p| pleats.contains(&p.id()))
                    .map(|p| p.points().to_vec()),
            )
            .collect();
        if runs.is_empty() {
            return Ok(false);
        }
        self.close_runs(&runs)?;
        Ok(true)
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

    /// The outline segments (by their start points) between two points of a dart or a pleat:
    /// its legs, its folds. No other dart or pleat goes on them, nor the fold line.
    pub fn run_segments(&self) -> BTreeSet<PointId> {
        let mut out = BTreeSet::new();
        for dart in &self.darts {
            out.extend([dart.start(), dart.apex()]);
        }
        for pleat in &self.pleats {
            out.extend(&pleat.points()[..pleat.points().len() - 1]);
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
    /// `F → M` with `P → M`, and `Q → F` with `M → F`. Only valid runs.
    pub fn dart_seams(&self) -> Vec<(Run, EdgeSpan, EdgeSpan)> {
        let id = self.id();
        let clockwise = self.clockwise();
        let span = |from: PointId, to: PointId| EdgeSpan::new(id, from, to);
        let mut out = Vec::new();
        for dart in &self.darts {
            if self.run_edge(&dart.points(), clockwise).is_some() {
                let run = Run::Dart(dart.id());
                out.push((
                    run,
                    span(dart.start(), dart.apex()),
                    span(dart.apex(), dart.end()),
                ));
            }
        }
        for pleat in &self.pleats {
            if self.run_edge(pleat.points(), clockwise).is_none() {
                continue;
            }
            let run = Run::Pleat(pleat.id());
            for ([a, b, c, d], forward) in pleat.knives() {
                if forward {
                    // Q F M P: F → M with P → M, Q → F with M → F.
                    out.push((run, span(b, c), span(c, d)));
                    out.push((run, span(a, b), span(b, c)));
                } else {
                    // P M F Q: F → M is c → b against the outline: the sides run from F and Q.
                    out.push((run, span(a, b), span(b, c)));
                    out.push((run, span(c, d), span(b, c)));
                }
            }
        }
        out
    }

    /// The IDs of the darts and pleats (for the unique ID check of a file).
    pub(crate) fn run_ids(&self) -> impl Iterator<Item = u64> + '_ {
        self.darts
            .iter()
            .map(|d| d.id().0)
            .chain(self.pleats.iter().map(|p| p.id().0))
    }

    /// The piece's darts and pleats on the mirrored half too, after `unfolded`: `images` maps each
    /// outline point of the half to its image (the fold ends to themselves). The images run the
    /// other way round the outline, so a knife pleat's image folds the other way. A run that
    /// touches the fold line (an end its own image) gets no image.
    pub(crate) fn mirror_runs(&mut self, images: &BTreeMap<PointId, PointId>, ids: &mut IdSource) {
        let image_run = |run: &[PointId]| -> Option<Vec<PointId>> {
            let image: Vec<PointId> = run
                .iter()
                .rev()
                .map(|p| images.get(p).copied())
                .collect::<Option<_>>()?;
            image.iter().all(|p| !run.contains(p)).then_some(image)
        };
        let darts: Vec<Dart> = self
            .darts
            .iter()
            .filter_map(|dart| {
                let image = image_run(&dart.points())?;
                Some(Dart::new(ids.dart(), [image[0], image[1], image[2]]))
            })
            .collect();
        let pleats: Vec<Pleat> = self
            .pleats
            .iter()
            .filter_map(|pleat| {
                let image = image_run(pleat.points())?;
                let reverse = match pleat.kind() {
                    PleatKind::Knife => !pleat.reverse(),
                    PleatKind::Box => pleat.reverse(),
                };
                Some(pleat.image(ids.pleat(), image, reverse))
            })
            .collect();
        self.darts.extend(darts);
        self.pleats.extend(pleats);
    }
}
