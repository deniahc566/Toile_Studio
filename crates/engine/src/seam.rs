//! Seams (ticket 10): two edges of the pattern that are sewn together.
//!
//! A seam has two sides, A and B. Each side is an [`EdgeSpan`]: one or more outline segments of
//! one piece that follow each other, from the point `from` along the outline (in outline order)
//! to the point `to`. A span can go over the end of the outline list (it walks around the closed
//! outline); `from == to` is not a span. A span refers to points by ID, so it follows the edits:
//!
//! A side can also be a span of one inner line of a piece (v2 ticket 26): `from` and `to` are
//! then two points of that line, `from` before `to` in the line's order, and a segment is one of
//! the line's. So a pocket's edges are sewn onto a line of the front. A piece sewn so lies on the
//! other the same way up: `AddSeam` matches the ends that are alike.
//!
//! - Moving points and changing curves: the span follows; its length changes.
//! - A point added inside a span (`InsertPoint`): the span has one more segment.
//! - A point inside a span deleted: the span keeps its two ends.
//! - A point that a span uses as `from` or `to` deleted, or the piece deleted: the seam is
//!   removed in the same command (the same undo step). The app tells the user.
//!
//! Seams can be M:N: one edge can be in several seams, and the two sides can be on the same piece
//! (the underarm seam of a sleeve). The two sides of one seam have no segment in common.
//!
//! Direction: side A runs from `a.from` to `a.to`. Side B runs from `b.to` to `b.from` (against
//! its outline order), or from `b.from` to `b.to` if `reversed`. The start of A is sewn to the
//! start of B and the end to the end; between them, the point at a fraction of A's length goes
//! to the point at the same fraction of B's length, so a length difference is distributed along
//! the whole seam (ticket 16). `AddSeam` sets `reversed` from the two outlines: if they turn the
//! same way (pieces drawn as seen from the outside, the usual case), the two edges run in
//! opposite directions like a zip (`reversed` false); else in the same direction.
//!
//! The tag: "S" and a number, the smallest number that no other seam has (as piece names). The
//! number is saved, so a tag does not change when another seam is deleted. The color pair is
//! `seam-1` … `seam-8` from the number: ((number − 1) mod 8) + 1.
//!
//! Folded pieces (ticket 09, ticket 36). A side names the real points of the drawn half; with
//! `mirrored` it is the mirror image of those segments on the mirrored half (file version 10). A
//! mirrored side runs from the image of `from` to the image of `to` (the image of the drawn path,
//! in the same direction), and its outline turns the other way (a mirror turns a clockwise outline
//! counterclockwise), so `AddSeam` sets `reversed` from the way each side turns. A mirrored side
//! needs a folded piece: a seam with a mirrored side on a piece whose fold is cleared is removed in
//! the same command, as a seam that lost a point. A drawn side and a mirrored side on one piece do
//! not overlap, even on the same segments (they are different edges of the full piece).
//!
//! The mirror of a seam ([`Seam::mirror`]): the same two sides on the other halves. When the two
//! sides of a seam are on folded pieces, the garment is sewn on both sides: the mirror of the seam
//! is sewn too, with no second seam to draw ([`Engine::mirror_seams`]; the 3D view and the 2D
//! canvas use them). A seam whose mirror is itself (a drawn edge sewn to its own image) or is
//! another seam of the project has no second one. `AddSeam` refuses a seam that is the mirror of a
//! seam already there ([`CommandError::AlreadySewn`]).

use crate::id::DesignId;
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::command::Command;
use crate::error::CommandError;
use crate::geometry::{Path, Point, Segment, add, scale, sub};
use crate::id::TrimId;
use crate::id::{IdSource, PieceId, PointId, SeamId};
use crate::piece::InternalLine;
use crate::piece::Piece;
use crate::project::Project;

/// The largest length difference of the two sides of a seam that is not shown as a problem, mm.
/// Later a project setting.
pub const SEAM_TOLERANCE: f64 = 3.0;
/// The number of seam color pairs (`seam-1` … `seam-8`).
pub const SEAM_COLORS: u32 = 8;

/// One side of a seam: the outline of `piece` from the point `from` to the point `to`, in
/// outline order; with `mirrored`, the mirror image of that outline on the mirrored half of a
/// folded piece (ticket 36). Wire and file format: `{ "piece": 1, "from": 2, "to": 4 }`, and
/// `"mirrored": true` only for a mirrored side (file version 10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EdgeSpan {
    pub piece: PieceId,
    pub from: PointId,
    pub to: PointId,
    /// The side is on the mirrored half of a folded piece: the image of the drawn segments from
    /// `from` to `to`, running from the image of `from` to the image of `to`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub mirrored: bool,
}

pub(crate) fn is_false(value: &bool) -> bool {
    !*value
}

impl EdgeSpan {
    /// A side on the drawn half: the outline of `piece` from `from` to `to`.
    pub fn new(piece: PieceId, from: PointId, to: PointId) -> EdgeSpan {
        EdgeSpan {
            piece,
            from,
            to,
            mirrored: false,
        }
    }

    /// The same segments on the other half of the piece (drawn ↔ mirrored).
    pub fn mirror(&self) -> EdgeSpan {
        EdgeSpan {
            mirrored: !self.mirrored,
            ..*self
        }
    }
}

/// The ease that a seam plans (v2 ticket 05): side A is longer than side B by a length from `min`
/// to `max` mm (below 0: shorter, as a rib band that is stretched on). A cap of a sleeve is eased
/// into its armhole; a puff sleeve is gathered. The template says it (`ease` of a seam); the
/// seams list does not flag a difference in this range. File format: `{ "min": 0.0, "max": 7.5 }`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SeamEase {
    pub min: f64,
    pub max: f64,
}

impl SeamEase {
    /// True if `difference` (side A minus side B, mm) is in the range, a hair over its ends.
    pub fn contains(&self, difference: f64) -> bool {
        difference >= self.min - 1e-6 && difference <= self.max + 1e-6
    }
}

/// Two edges sewn together. File format: `{ "id", "number", "a", "b", "reversed" }`, and `"ease"`
/// for a seam with planned ease (file version 17).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Seam {
    pub id: SeamId,
    /// The tag is "S" and this number.
    pub number: u32,
    pub a: EdgeSpan,
    pub b: EdgeSpan,
    /// False: side B runs from `b.to` to `b.from`, against its outline order. True: from
    /// `b.from` to `b.to`.
    #[serde(default)]
    pub reversed: bool,
    /// The planned ease (v2 ticket 05), or `None`: the sides are planned equal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ease: Option<SeamEase>,
    /// The fold angle of the seam, degrees from -180 to 180 (v2 ticket 25), positive toward the
    /// right side as a fold line's: -180 turns one piece to the inside of the other (a facing),
    /// 180 to its outside; 0 joins them flat. A design keeps it when its pieces are made again.
    #[serde(default, skip_serializing_if = "is_flat")]
    pub fold: f64,
}

fn is_flat(angle: &f64) -> bool {
    *angle == 0.0
}

impl Seam {
    /// "S1".
    pub fn tag(&self) -> String {
        format!("S{}", self.number)
    }

    /// The color pair, 0 to 7: `seam-1` … `seam-8` is `color() + 1`.
    pub fn color(&self) -> u32 {
        self.number.saturating_sub(1) % SEAM_COLORS
    }

    /// The point where side B starts: the point that is sewn to `a.from` (on a mirrored side B,
    /// its image).
    pub fn b_start(&self) -> PointId {
        if self.reversed {
            self.b.from
        } else {
            self.b.to
        }
    }

    /// The mirror of the seam (ticket 36): the same seam on the other halves of its pieces (each
    /// side mirrored or back to the drawn half), the same tag and direction. It is sewn when the
    /// two sides are on folded pieces ([`crate::Engine::mirror_seams`]).
    pub fn mirror(&self) -> Seam {
        Seam {
            a: self.a.mirror(),
            b: self.b.mirror(),
            ..self.clone()
        }
    }

    /// True if the two seams sew the same two edges (in any order of the sides).
    pub fn same_sides(&self, other: &Seam) -> bool {
        (self.a == other.a && self.b == other.b) || (self.a == other.b && self.b == other.a)
    }
}

/// Where a sewn seam comes from ([`crate::Engine::sewn_seams`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeamOrigin {
    /// A seam of the project.
    Project(SeamId),
    /// The mirror of a seam of the project between folded pieces (ticket 36).
    Mirror(SeamId),
    /// The legs of a dart (ticket 47), or their image on the mirrored half of a folded piece.
    Dart(crate::id::DartId),
    /// The folded top of a pleat (ticket 47), or its image.
    Pleat(crate::id::PleatId),
}

/// One seam that the garment is sewn with: its two sides, the direction of side B (as
/// [`Seam::reversed`]) and where it comes from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SewnSeam {
    pub a: EdgeSpan,
    pub b: EdgeSpan,
    pub reversed: bool,
    pub origin: SeamOrigin,
    /// The fold angle of the seam, degrees (v2 ticket 25, [`Seam::fold`]).
    pub fold: f64,
}

impl SewnSeam {
    fn of(seam: &Seam, origin: SeamOrigin) -> SewnSeam {
        SewnSeam {
            a: seam.a,
            b: seam.b,
            reversed: seam.reversed,
            origin,
            fold: seam.fold,
        }
    }

    /// True for the seam of a dart or a pleat: its sides are the run's own segments, which a seam
    /// of the project does not sew.
    pub fn is_run(&self) -> bool {
        matches!(self.origin, SeamOrigin::Dart(_) | SeamOrigin::Pleat(_))
    }

    /// The point where side B starts (see [`Seam::b_start`]).
    pub fn b_start(&self) -> PointId {
        if self.reversed {
            self.b.from
        } else {
            self.b.to
        }
    }

    /// What this seam sews on its side `span` on `piece` (`taken` is the piece's
    /// [`Piece::taken_in`]): the side's own segments in one run for a dart or a pleat, else
    /// [`Piece::sewn_edge_in`]. `None` if it is not a span of the piece.
    pub fn edge(&self, piece: &Piece, span: &EdgeSpan, taken: &TakenIn) -> Option<SewnEdge> {
        if self.is_run() {
            piece.edge(span).map(|run| SewnEdge::new(vec![run]))
        } else {
            piece.sewn_edge_in(span, taken)
        }
    }
}

/// The geometry of one side of a seam: its segments in outline order, in mm.
#[derive(Debug, Clone, PartialEq)]
pub struct SpanGeometry {
    /// Each segment: its ID (its start point), its start position and the segment.
    pub segments: Vec<(PointId, Point, Segment)>,
    /// The arc length of each segment, mm.
    pub lengths: Vec<f64>,
    /// The arc length of the span, mm.
    pub length: f64,
}

impl SpanGeometry {
    /// The span as an open path, in outline order.
    pub fn path(&self) -> Path {
        Path {
            start: self.segments.first().map_or(Point::default(), |s| s.1),
            segments: self.segments.iter().map(|s| s.2).collect(),
            closed: false,
        }
    }

    /// The point at the arc length `s` mm from the start of the span (in outline order, clamped
    /// to the span), and the unit direction of the outline there (`None` where it has none).
    pub fn at_length(&self, s: f64) -> (Point, Option<Point>) {
        let mut rest = s.max(0.0);
        for (index, &(_, from, segment)) in self.segments.iter().enumerate() {
            let length = self.lengths[index];
            if rest <= length || index + 1 == self.segments.len() {
                let t = segment.t_at_length(from, rest);
                return (segment.point_at(from, t), segment.direction_at(from, t));
            }
            rest -= length;
        }
        (Point::default(), None)
    }
}

/// The outline segments (by their start points) that the darts and pleats of a piece take in
/// (ticket 47): the legs of each dart and the two layers of each knife pleat (`F → M → P`). A
/// seam of the project over them does not sew them; their own seams do ([`SewnSeam::is_run`]).
/// [`Piece::taken_in`] makes it; make it once per piece for many sides.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TakenIn(BTreeSet<PointId>);

impl TakenIn {
    pub(crate) fn new(segments: BTreeSet<PointId>) -> Self {
        Self(segments)
    }

    pub fn contains(&self, segment: PointId) -> bool {
        self.0.contains(&segment)
    }
}

/// What a seam side sews ([`Piece::sewn_edge`]): its segments in runs, a run for each part between
/// the segments that a dart or a pleat takes in (one run for a side that crosses none; none for a
/// side on a dart's legs only), each in outline order.
#[derive(Debug, Clone, PartialEq)]
pub struct SewnEdge {
    pub runs: Vec<SpanGeometry>,
    /// The arc length of the runs together, mm.
    pub length: f64,
}

impl SewnEdge {
    fn new(runs: Vec<SpanGeometry>) -> Self {
        let length = runs.iter().map(|run| run.length).sum();
        Self { runs, length }
    }

    /// The segments of the runs (by their start points), in outline order.
    pub fn segments(&self) -> impl Iterator<Item = PointId> + '_ {
        self.runs
            .iter()
            .flat_map(|run| run.segments.iter().map(|s| s.0))
    }

    /// The point at the arc length `s` mm from the start of the first run, the runs one after the
    /// other (clamped to them), and the unit direction of the outline there.
    pub fn at_length(&self, s: f64) -> (Point, Option<Point>) {
        let mut rest = s.max(0.0);
        for (index, run) in self.runs.iter().enumerate() {
            if rest <= run.length || index + 1 == self.runs.len() {
                return run.at_length(rest);
            }
            rest -= run.length;
        }
        (Point::default(), None)
    }
}

impl Piece {
    /// The outline indices of the segments from the point `from` to the point `to`, in outline
    /// order. `None` if the two points are the same or one is not an outline point.
    pub(crate) fn span_indices(&self, from: PointId, to: PointId) -> Option<Vec<usize>> {
        let start = self.segment_index(from)?;
        let end = self.segment_index(to)?;
        if start == end {
            return None;
        }
        let n = self.outline().len();
        let count = (end + n - start) % n;
        Some((0..count).map(|i| (start + i) % n).collect())
    }

    /// The inner line that has `point`, and the point's place in it.
    pub fn index_in_line(&self, point: PointId) -> Option<(&InternalLine, usize)> {
        let line = self.line_of_point(point)?;
        let at = line.points().iter().position(|&p| p == point)?;
        Some((line, at))
    }

    /// Where the span from `from` to `to` is on an inner line (v2 ticket 26): the two points are
    /// of one line, `from` before `to`. The line's points between them, `from` and not `to`.
    fn line_span(&self, from: PointId, to: PointId) -> Option<&[PointId]> {
        let (line, start) = self.index_in_line(from)?;
        let (other, end) = self.index_in_line(to)?;
        (line.id() == other.id() && start < end).then(|| &line.points()[start..end])
    }

    /// The points of the inner line from `from` to `to`, both ends too.
    pub(crate) fn line_points(&self, from: PointId, to: PointId) -> Option<Vec<PointId>> {
        let mut points = self.line_span(from, to)?.to_vec();
        points.push(to);
        Some(points)
    }

    /// True if a side on this piece is on an inner line, not on the outline.
    pub fn is_on_line(&self, span: &EdgeSpan) -> bool {
        span.piece == self.id() && self.line_of_point(span.from).is_some()
    }

    /// The segments from the point `from` to the point `to` (by start point), in outline order
    /// (on an inner line, in the line's order).
    pub fn span_segments(&self, from: PointId, to: PointId) -> Option<Vec<PointId>> {
        if self.line_of_point(from).is_some() {
            return self.line_span(from, to).map(<[PointId]>::to_vec);
        }
        let outline = self.outline();
        self.span_indices(from, to)
            .map(|indices| indices.iter().map(|&i| outline[i].start).collect())
    }

    /// The geometry of the outline (or of an inner line) from `from` to `to`, or `None` if it is
    /// not a span.
    pub fn span(&self, from: PointId, to: PointId) -> Option<SpanGeometry> {
        let segments: Vec<(PointId, Point, Segment)> = self
            .span_segments(from, to)?
            .into_iter()
            .map(|start| {
                let (from, segment) = self.segment(start).expect("a segment");
                (start, from, segment)
            })
            .collect();
        let lengths: Vec<f64> = segments.iter().map(|(_, f, s)| s.length(*f)).collect();
        let length = lengths.iter().sum();
        Some(SpanGeometry {
            segments,
            lengths,
            length,
        })
    }

    /// The geometry of a side of a seam on this piece (see [`EdgeSpan`]): the drawn segments from
    /// `from` to `to`, or for a mirrored side their mirror images (the image of each segment in
    /// the same direction, so the side runs from the image of `from` to the image of `to`).
    /// `None` if it is not a span of the piece, or it is mirrored and the piece is not folded.
    pub fn edge(&self, span: &EdgeSpan) -> Option<SpanGeometry> {
        if span.piece != self.id() {
            return None;
        }
        let geometry = self.span(span.from, span.to)?;
        if !span.mirrored {
            return Some(geometry);
        }
        let mirror = self.mirror()?;
        Some(SpanGeometry {
            segments: geometry
                .segments
                .iter()
                .map(|&(id, from, segment)| {
                    let (from, segment) = mirror.segment(from, segment);
                    (id, from, segment)
                })
                .collect(),
            ..geometry
        })
    }

    /// What a seam of the project sews on a side ([`SewnEdge`]): its segments (as [`Piece::edge`])
    /// without those that the darts and pleats take in (ticket 47), in runs. `None` if it is not a
    /// span of the piece.
    pub fn sewn_edge(&self, span: &EdgeSpan) -> Option<SewnEdge> {
        self.sewn_edge_in(span, &self.taken_in())
    }

    /// [`Piece::sewn_edge`] with the piece's [`TakenIn`] made before (once for many sides).
    pub fn sewn_edge_in(&self, span: &EdgeSpan, taken: &TakenIn) -> Option<SewnEdge> {
        let geometry = self.edge(span)?;
        let mut runs: Vec<SpanGeometry> = Vec::new();
        let mut open = false;
        for (segment, length) in geometry.segments.iter().zip(&geometry.lengths) {
            if taken.contains(segment.0) {
                open = false;
                continue;
            }
            if !open {
                runs.push(SpanGeometry {
                    segments: Vec::new(),
                    lengths: Vec::new(),
                    length: 0.0,
                });
                open = true;
            }
            let run = runs.last_mut().expect("a run was opened");
            run.segments.push(*segment);
            run.lengths.push(*length);
            run.length += length;
        }
        Some(SewnEdge::new(runs))
    }

    /// True if the outline goes clockwise on the screen (y down): the inside is on the right of
    /// the direction of travel.
    pub fn is_clockwise(&self) -> bool {
        self.path().signed_area() >= 0.0
    }

    /// True if the outline turns clockwise along a side on this piece (see [`Piece::is_clockwise`]):
    /// a mirrored side turns the other way (ticket 36).
    pub fn turns_clockwise(&self, span: &EdgeSpan) -> bool {
        self.is_clockwise() != span.mirrored
    }
}

impl crate::Engine {
    /// The seams of the open project, in the order they were made (of every design).
    pub fn seams(&self) -> &[Seam] {
        self.project.as_ref().map_or(&[], |p| p.seams.as_slice())
    }

    pub fn seam(&self, id: SeamId) -> Option<&Seam> {
        self.seams().iter().find(|s| s.id == id)
    }

    /// The geometry of a span as it is in the full piece (a mirrored side: on the mirrored half),
    /// or `None` if it is not a span of a piece of the project ([`Piece::edge`]).
    pub fn span(&self, span: &EdgeSpan) -> Option<SpanGeometry> {
        self.piece(span.piece)?.edge(span)
    }

    /// The mirrors of the seams that the garment is sewn with too (ticket 36), in the order of
    /// the seams: the mirror of each seam whose two sides are on folded pieces, unless it is the
    /// seam itself (a drawn edge sewn to its own image) or another seam of the project. The 3D
    /// view sews them, and the 2D canvas draws them, as the seams of the mirrored halves.
    pub fn mirror_seams(&self) -> Vec<Seam> {
        let mut seams = self
            .project
            .as_ref()
            .map_or_else(Vec::new, Project::mirror_seams);
        // Of the design on screen (v2 ticket 12).
        seams.retain(|s| self.is_shown(s.a.piece) && self.is_shown(s.b.piece));
        seams
    }

    /// Every seam that the garment is sewn with, in this order: the seams of the project, the
    /// mirrors that are sewn too ([`crate::Engine::mirror_seams`]), then the seams of the darts and
    /// pleats (ticket 47, `Piece::dart_seams`, with their images on the mirrored half of a folded
    /// piece). The mesher matches their sides and the simulation sews them.
    pub fn sewn_seams(&self) -> Vec<SewnSeam> {
        let mut seams = self
            .project
            .as_ref()
            .map_or_else(Vec::new, Project::sewn_seams);
        // Of the design on screen (v2 ticket 12).
        seams.retain(|s| self.is_shown(s.a.piece) && self.is_shown(s.b.piece));
        seams
    }

    /// The sewn seams of a design, on screen or not (v2 ticket 34).
    pub fn design_seams(&self, design: DesignId) -> Vec<SewnSeam> {
        let mut seams = self
            .project
            .as_ref()
            .map_or_else(Vec::new, Project::sewn_seams);
        seams.retain(|s| {
            self.is_of_design(s.a.piece, design) && self.is_of_design(s.b.piece, design)
        });
        seams
    }

    /// The number of the tag that the next seam gets.
    pub fn next_seam_number(&self) -> u32 {
        self.project.as_ref().map_or(1, Project::next_seam_number)
    }
}

/// One seam as the seams list shows it. Lengths in mm.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeamSnapshot {
    pub id: SeamId,
    pub number: u32,
    /// "S1".
    pub tag: String,
    /// The color pair, 0 to 7: the token `seam-{color + 1}`.
    pub color: u32,
    pub a: SeamSideSnapshot,
    pub b: SeamSideSnapshot,
    /// See [`Seam::reversed`].
    pub reversed: bool,
    /// The length difference of the two sides, mm (not negative).
    pub difference: f64,
    /// Side A minus side B, mm (v2 ticket 05).
    pub signed_difference: f64,
    /// The ease the template plans for the seam (v2 ticket 05), or `None`.
    pub ease: Option<SeamEase>,
    /// The fold angle of the seam, degrees (v2 ticket 25, [`Seam::fold`]).
    pub fold: f64,
    /// True if the difference is a problem: more than [`SEAM_TOLERANCE`], or, for a seam with
    /// planned ease, outside the planned range (the seam with ease is "eased", not unequal).
    pub unequal: bool,
    /// True if the mirror of the seam is sewn too: its two sides are on folded pieces (ticket 36,
    /// [`crate::Engine::mirror_seams`]).
    pub mirror_sewn: bool,
}

/// One side of a seam.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeamSideSnapshot {
    pub piece: PieceId,
    pub from: PointId,
    pub to: PointId,
    /// The side is on the mirrored half of its folded piece (ticket 36).
    pub mirrored: bool,
    /// The segments of the side (by start point), in outline order, without the legs of a dart
    /// or the folds of a pleat (ticket 47: they are not sewn; `length` is without them too).
    pub segments: Vec<PointId>,
    /// The arc length, mm.
    pub length: f64,
}

impl Project {
    pub(crate) fn apply_seam(
        &mut self,
        command: Command,
        ids: &mut IdSource,
    ) -> Result<Option<&'static str>, CommandError> {
        match command {
            Command::AddSeam { a, b } => self.add_seam(a, b, ids).map(Some),
            Command::FlipSeam { seam } => {
                let seam = self
                    .seams
                    .iter_mut()
                    .find(|s| s.id == seam)
                    .ok_or(CommandError::SeamNotFound(seam))?;
                seam.reversed = !seam.reversed;
                Ok(Some("undo.flipSeam"))
            }
            Command::SetSeamFold { seam, angle } => {
                if !(angle.is_finite() && angle.abs() <= 180.0) {
                    return Err(CommandError::AngleNotValid);
                }
                let seam = self
                    .seams
                    .iter_mut()
                    .find(|s| s.id == seam)
                    .ok_or(CommandError::SeamNotFound(seam))?;
                let changed = seam.fold != angle;
                seam.fold = angle;
                Ok(changed.then_some("undo.setSeamFold"))
            }
            Command::DeleteSeams { seams } => {
                if let Some(&missing) = seams
                    .iter()
                    .find(|id| !self.seams.iter().any(|s| s.id == **id))
                {
                    return Err(CommandError::SeamNotFound(missing));
                }
                let before = self.seams.len();
                self.seams.retain(|s| !seams.contains(&s.id));
                Ok(match before - self.seams.len() {
                    0 => None,
                    1 => Some("undo.deleteSeam"),
                    _ => Some("undo.deleteSeams"),
                })
            }
            other => unreachable!("not a seam command: {other:?}"),
        }
    }

    pub(crate) fn add_seam(
        &mut self,
        a: EdgeSpan,
        b: EdgeSpan,
        ids: &mut IdSource,
    ) -> Result<&'static str, CommandError> {
        let a = self.along_line(a);
        let b = self.along_line(b);
        let (piece_a, indices_a) = self.resolve(&a)?;
        let (piece_b, indices_b) = self.resolve(&b)?;
        // The fold segment is inside the full piece: not an edge (ticket 09).
        if [(piece_a, &indices_a), (piece_b, &indices_b)]
            .iter()
            .any(|(piece, segments)| piece.fold().is_some_and(|f| segments.contains(&f)))
        {
            return Err(CommandError::SeamOnFold);
        }
        if overlap(&a, &indices_a, &b, &indices_b) {
            return Err(CommandError::SidesOverlap);
        }
        // The legs of a dart and the folds of a pleat are sewn by it (ticket 47).
        let sews = |piece: &Piece, span: &EdgeSpan| {
            piece
                .sewn_edge(span)
                .is_some_and(|edge| !edge.runs.is_empty())
        };
        if !(sews(piece_a, &a) && sews(piece_b, &b)) {
            return Err(CommandError::SeamOnDart);
        }
        let lies_on = piece_a.is_on_line(&a) || piece_b.is_on_line(&b);
        let reversed = match lies_on.then(|| same_way(piece_a, &a, piece_b, &b)) {
            // A piece sewn onto a line lies on the other the same way up (v2 ticket 26): the
            // ends that are alike go together.
            Some(Some(same)) => same,
            _ => piece_a.turns_clockwise(&a) != piece_b.turns_clockwise(&b),
        };
        let seam = Seam {
            id: ids.seam(),
            number: self.next_seam_number(),
            a,
            b,
            reversed,
            ease: None,
            fold: 0.0,
        };
        // The same two edges, or (both pieces folded) the mirror of a seam: it sews them already.
        let folded = self.is_folded(a.piece) && self.is_folded(b.piece);
        if let Some(existing) = self
            .seams
            .iter()
            .find(|s| s.same_sides(&seam) || (folded && s.same_sides(&seam.mirror())))
        {
            return Err(CommandError::AlreadySewn(existing.number));
        }
        self.seams.push(seam);
        if lies_on {
            self.place_over(a, b);
        }
        Ok("undo.sewEdges")
    }

    /// True if the side is on an inner line of its piece (v2 ticket 26).
    pub(crate) fn on_line(&self, span: &EdgeSpan) -> bool {
        self.piece(span.piece)
            .is_some_and(|piece| piece.is_on_line(span))
    }

    /// Of two sides of which exactly one is on an inner line: that one, then the edge sewn to it.
    pub(crate) fn line_and_edge(&self, a: &EdgeSpan, b: &EdgeSpan) -> Option<(EdgeSpan, EdgeSpan)> {
        match (self.on_line(a), self.on_line(b)) {
            (true, false) => Some((*a, *b)),
            (false, true) => Some((*b, *a)),
            _ => None,
        }
    }

    /// The length of each seam that has a side on an inner line, of that side, and the number of
    /// places of trims on inner lines.
    pub(crate) fn sewn_on_lines(&self) -> (Vec<(SeamId, f64)>, Vec<TrimId>) {
        let seams = self
            .seams
            .iter()
            .filter_map(|s| {
                let line = [s.a, s.b].into_iter().find(|span| self.on_line(span))?;
                Some((s.id, self.sewn_length(&line)))
            })
            .collect();
        let trims = self
            .trims
            .iter()
            .filter(|t| t.places.iter().any(|span| self.on_line(span)))
            .map(|t| t.id)
            .collect();
        (seams, trims)
    }

    /// Refuses a change that would break what was sewn or stitched on an inner line `before`
    /// it: a seam may be in parts, but not shorter. `lost` are the seams and trims that the
    /// change takes away and tells the user about.
    pub(crate) fn check_sewn_lines(
        &self,
        before: &(Vec<(SeamId, f64)>, Vec<TrimId>),
        lost: (&[SeamId], &[TrimId]),
    ) -> Result<(), CommandError> {
        let (seams, trims) = before;
        let mut total = 0.0;
        for &(id, length) in seams.iter().filter(|(id, _)| !lost.0.contains(id)) {
            let whole = self
                .seams
                .iter()
                .find(|s| s.id == id)
                .is_some_and(|s| self.seam_is_valid(s));
            if !whole {
                return Err(CommandError::SewnLine);
            }
            total += length;
        }
        let now: f64 = self.sewn_on_lines().0.iter().map(|s| s.1).sum();
        let stitched = trims.iter().filter(|id| !lost.1.contains(id)).all(|&id| {
            self.trims.iter().find(|t| t.id == id).is_some_and(|t| {
                t.places.iter().all(|span| {
                    self.piece(span.piece)
                        .is_some_and(|p| p.span_segments(span.from, span.to).is_some())
                })
            })
        });
        match now > total - 0.1 && stitched {
            true => Ok(()),
            false => Err(CommandError::SewnLine),
        }
    }

    /// A side on an inner line runs along the line, whichever end was picked first.
    fn along_line(&self, span: EdgeSpan) -> EdgeSpan {
        let backward = self.piece(span.piece).is_some_and(|piece| {
            let at = |id| piece.index_in_line(id).map(|(_, i)| i);
            matches!((at(span.from), at(span.to)), (Some(i), Some(j)) if i > j)
        });
        match backward {
            true => EdgeSpan {
                from: span.to,
                to: span.from,
                ..span
            },
            false => span,
        }
    }

    /// Where one side is on an inner line of a placed piece and the other piece is not placed:
    /// the other one goes on the avatar, just outside, where it is sewn (v2 ticket 26).
    pub(crate) fn place_over(&mut self, a: EdgeSpan, b: EdgeSpan) {
        let Some((id, piece)) = self.placed_over(a, b) else {
            return;
        };
        if self.piece(id).is_some_and(|p| p.placement().is_none())
            && let Some(index) = self.position(|p| p.id() == id)
        {
            self.pieces[index] = std::sync::Arc::new(piece);
        }
    }

    /// The piece that the seam lays on another one, as [`Project::place_over`] places it.
    pub(crate) fn placed_over(&self, a: EdgeSpan, b: EdgeSpan) -> Option<(PieceId, Piece)> {
        let (line, edge) = self.line_and_edge(&a, &b)?;
        let (host, upper) = (self.piece(line.piece)?, self.piece(edge.piece)?);
        if host.id() == upper.id() {
            return None;
        }
        let mut place = host.placement()?.clone();
        let (there, here) = (host.edge(&line)?, upper.edge(&edge)?);
        place.offset += crate::placement::OVER_MM;
        // Where the middle of the upper piece lies on the host.
        let shift = |p: Point, q: Point| Point::new(p.x - q.x, p.y - q.y);
        let moved = shift(
            there.path().bounds().center(),
            here.path().bounds().center(),
        );
        let center = host.center();
        let at = Point::new(upper.center().x + moved.x, upper.center().y + moved.y);
        let mut piece = upper.clone();
        piece.set_placement(Some(place));
        crate::reshape::keep_place(&mut piece, center, at);
        Some((upper.id(), piece))
    }

    /// The piece of a span and the outline indices of its segments (the real segments, also for
    /// a mirrored side).
    fn resolve(&self, span: &EdgeSpan) -> Result<(&Piece, Vec<PointId>), CommandError> {
        let piece = self
            .piece(span.piece)
            .ok_or(CommandError::PieceNotFound(span.piece))?;
        for point in [span.from, span.to] {
            if piece.segment_index(point).is_none() && piece.line_of_point(point).is_none() {
                return Err(if piece.point(point).is_some() {
                    CommandError::SpanNotValid
                } else {
                    CommandError::PointNotFound(point)
                });
            }
        }
        let segments = piece
            .span_segments(span.from, span.to)
            .ok_or(CommandError::SpanNotValid)?;
        if span.mirrored && piece.mirror().is_none() {
            return Err(CommandError::NoMirroredHalf);
        }
        Ok((piece, segments))
    }

    /// True if the piece is in the project and folded (it has a mirrored half).
    fn is_folded(&self, piece: PieceId) -> bool {
        self.piece(piece).is_some_and(|p| p.mirror().is_some())
    }

    /// See [`crate::Engine::sewn_seams`].
    pub(crate) fn sewn_seams(&self) -> Vec<SewnSeam> {
        let mut out: Vec<SewnSeam> = self
            .seams
            .iter()
            .map(|seam| SewnSeam::of(seam, SeamOrigin::Project(seam.id)))
            .collect();
        out.extend(
            self.mirror_seams()
                .iter()
                .map(|seam| SewnSeam::of(seam, SeamOrigin::Mirror(seam.id))),
        );
        for piece in &self.pieces {
            let folded = piece.mirror().is_some();
            for (run, a, b) in piece.dart_seams() {
                let origin = match run {
                    crate::piece::Run::Dart(dart) => SeamOrigin::Dart(dart),
                    crate::piece::Run::Pleat(pleat) => SeamOrigin::Pleat(pleat),
                };
                let seam = SewnSeam {
                    a,
                    b,
                    reversed: false,
                    fold: 0.0,
                    origin,
                };
                out.push(seam);
                // A folded piece: its mirrored half has the images of the darts and pleats.
                if folded {
                    out.push(SewnSeam {
                        a: a.mirror(),
                        b: b.mirror(),
                        ..seam
                    });
                }
            }
        }
        out
    }

    /// The mirrors of the seams that are sewn too (see [`crate::Engine::mirror_seams`]).
    pub(crate) fn mirror_seams(&self) -> Vec<Seam> {
        self.seams
            .iter()
            .filter(|seam| self.mirror_is_sewn(seam))
            .map(Seam::mirror)
            .collect()
    }

    /// True if the mirror of `seam` is sewn too: its two sides are on folded pieces, and the
    /// mirror is not the seam itself or another seam of the project.
    fn mirror_is_sewn(&self, seam: &Seam) -> bool {
        if !(self.is_folded(seam.a.piece) && self.is_folded(seam.b.piece)) {
            return false;
        }
        let mirror = seam.mirror();
        !self.seams.iter().any(|s| s.same_sides(&mirror))
    }

    /// The smallest tag number that no seam has.
    pub(crate) fn next_seam_number(&self) -> u32 {
        let used: BTreeSet<u32> = self.seams.iter().map(|s| s.number).collect();
        (1..).find(|n| !used.contains(n)).expect("a free number")
    }

    /// True if both sides of the seam are spans of pieces of the project (a mirrored side on a
    /// folded piece) and do not overlap.
    fn seam_is_valid(&self, seam: &Seam) -> bool {
        match (self.resolve(&seam.a), self.resolve(&seam.b)) {
            (Ok((_, a)), Ok((_, b))) => !overlap(&seam.a, &a, &seam.b, &b),
            _ => false,
        }
    }

    /// Removes the seams that lost a piece or an end point (a delete), or the fold of a mirrored
    /// side (ticket 36). Returns how many.
    pub(crate) fn remove_broken_seams(&mut self) -> usize {
        let before = self.seams.len();
        let valid: Vec<bool> = self.seams.iter().map(|s| self.seam_is_valid(s)).collect();
        let mut index = 0;
        self.seams.retain(|_| {
            index += 1;
            valid[index - 1]
        });
        before - self.seams.len()
    }

    /// Checks the seams of a project file: valid sides, no overlap, unique tag numbers from 1.
    pub(crate) fn check_seams(&self) -> Result<(), String> {
        let mut numbers = BTreeSet::new();
        for seam in &self.seams {
            let id = seam.id.0;
            if seam.number == 0 || !numbers.insert(seam.number) {
                return Err(format!(
                    "seam {id}: the number {} is not valid",
                    seam.number
                ));
            }
            for (name, span) in [("a", &seam.a), ("b", &seam.b)] {
                self.resolve(span)
                    .map_err(|error| format!("seam {id}: side {name}: {error}"))?;
            }
            if !self.seam_is_valid(seam) {
                return Err(format!("seam {id}: the two sides overlap"));
            }
            if !(seam.fold.is_finite() && seam.fold.abs() <= 180.0) {
                return Err(format!("seam {id}: the fold angle is out of range"));
            }
        }
        Ok(())
    }

    pub(crate) fn seam_snapshots(&self) -> Vec<SeamSnapshot> {
        self.seams
            .iter()
            .filter_map(|seam| {
                let a = self.side_snapshot(&seam.a)?;
                let b = self.side_snapshot(&seam.b)?;
                let signed_difference = a.length - b.length;
                let difference = signed_difference.abs();
                let unequal = match seam.ease {
                    Some(ease) => !ease.contains(signed_difference),
                    None => difference > SEAM_TOLERANCE,
                };
                Some(SeamSnapshot {
                    id: seam.id,
                    number: seam.number,
                    tag: seam.tag(),
                    color: seam.color(),
                    reversed: seam.reversed,
                    difference,
                    signed_difference,
                    ease: seam.ease,
                    fold: seam.fold,
                    unequal,
                    mirror_sewn: self.mirror_is_sewn(seam),
                    a,
                    b,
                })
            })
            .collect()
    }

    fn side_snapshot(&self, span: &EdgeSpan) -> Option<SeamSideSnapshot> {
        // The legs of a dart and the folds of a pleat on the side are not sewn (ticket 47).
        let edge = self.piece(span.piece)?.sewn_edge(span)?;
        Some(SeamSideSnapshot {
            piece: span.piece,
            from: span.from,
            to: span.to,
            mirrored: span.mirrored,
            segments: edge.segments().collect(),
            length: edge.length,
        })
    }
}

/// True if two sides with these outline indices overlap: on one piece and one half, with a
/// segment in common. A drawn side and a mirrored side are different edges of the full piece.
fn overlap(a: &EdgeSpan, segments_a: &[PointId], b: &EdgeSpan, segments_b: &[PointId]) -> bool {
    a.piece == b.piece
        && a.mirrored == b.mirrored
        && segments_a.iter().any(|s| segments_b.contains(s))
}

/// Whether side B runs the same way as side A (from `b.from`), for two pieces that lie on each
/// other: the way in which the two shapes fit with a turn and a shift (a piece may be drawn
/// turned). Where both ways fit alike (two straight sides), the way of the lines from the start to
/// the end of each; `None` where a side ends where it starts.
fn same_way(piece_a: &Piece, a: &EdgeSpan, piece_b: &Piece, b: &EdgeSpan) -> Option<bool> {
    const PLACES: u32 = 16;
    let (side_a, side_b) = (piece_a.edge(a)?, piece_b.edge(b)?);
    let places = |side: &SpanGeometry, reverse: bool| -> Vec<Point> {
        (0..=PLACES)
            .map(|k| {
                let k = if reverse { PLACES - k } else { k };
                side.at_length(side.length * f64::from(k) / f64::from(PLACES))
                    .0
            })
            .collect()
    };
    let from = places(&side_a, false);
    // What is left after the best turn and shift of the one onto the other, mm (root mean square).
    let left = |to: &[Point]| {
        let n = to.len() as f64;
        let middle = |p: &[Point]| scale(p.iter().copied().fold(Point::default(), add), 1.0 / n);
        let (m, o) = (middle(&from), middle(to));
        let (mut c, mut s, mut size) = (0.0, 0.0, 0.0);
        for (&p, &q) in from.iter().zip(to) {
            let (p, q) = (sub(p, m), sub(q, o));
            c += p.x * q.x + p.y * q.y;
            s += p.x * q.y - p.y * q.x;
            size += p.x * p.x + p.y * p.y + q.x * q.x + q.y * q.y;
        }
        ((size - 2.0 * f64::hypot(c, s)).max(0.0) / n).sqrt()
    };
    let (ahead, back) = (left(&places(&side_b, false)), left(&places(&side_b, true)));
    if (ahead - back).abs() > 1.0 {
        return Some(ahead < back);
    }
    let chord = |side: &SpanGeometry| sub(side.at_length(side.length).0, side.at_length(0.0).0);
    let (a, b) = (chord(&side_a), chord(&side_b));
    let dot = a.x * b.x + a.y * b.y;
    (dot.abs() > 0.01 * side_a.length * side_b.length).then_some(dot > 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::SegmentKind;
    use crate::{Engine, Snapshot};
    use serde_json::json;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    /// Two 100 × 50 mm rectangles side by side: the left one from x = 0, the right one from
    /// x = 200. Their points in outline order (clockwise from the top left).
    fn engine() -> (Engine, [PointId; 4], [PointId; 4]) {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        for x in [0.0, 200.0] {
            engine
                .apply(Command::AddPiece {
                    points: vec![p(x, 0.0), p(x + 100.0, 0.0), p(x + 100.0, 50.0), p(x, 50.0)],
                    name: "Piece".into(),
                })
                .unwrap();
        }
        let ids = |i: usize| -> [PointId; 4] {
            let outline = engine.pieces().nth(i).unwrap().outline();
            [0, 1, 2, 3].map(|k| outline[k].start)
        };
        let (left, right) = (ids(0), ids(1));
        (engine, left, right)
    }

    fn piece_id(engine: &Engine, i: usize) -> PieceId {
        engine.pieces().nth(i).unwrap().id()
    }

    fn span(engine: &Engine, piece: usize, from: PointId, to: PointId) -> EdgeSpan {
        EdgeSpan::new(piece_id(engine, piece), from, to)
    }

    fn seams(snapshot: &Snapshot) -> &[SeamSnapshot] {
        &snapshot.project.as_ref().unwrap().seams
    }

    /// The right side of the left piece (B → C, down) sewn to the left side of the right piece
    /// (D → A, up).
    fn side_seam(engine: &Engine, left: [PointId; 4], right: [PointId; 4]) -> Command {
        Command::AddSeam {
            a: span(engine, 0, left[1], left[2]),
            b: span(engine, 1, right[3], right[0]),
        }
    }

    /// Applies the command, checks its undo label, then undo (the project before) and redo
    /// (the project after, with the same IDs).
    fn apply_and_check_undo(engine: &mut Engine, command: Command, label: &str) -> Snapshot {
        let before = engine.snapshot().project;
        let after = engine.apply(command).unwrap();
        assert_eq!(after.undo.as_deref(), Some(label));
        assert_ne!(after.project, before, "{label} changed the project");
        let undone = engine.apply(Command::Undo).unwrap();
        assert_eq!(undone.project, before, "undo of {label}");
        assert_eq!(undone.redo.as_deref(), Some(label));
        let redone = engine.apply(Command::Redo).unwrap();
        assert_eq!(redone.project, after.project, "redo of {label}");
        redone
    }

    #[test]
    fn sew_two_pieces() {
        let (mut engine, left, right) = engine();
        let command = side_seam(&engine, left, right);
        let snapshot = apply_and_check_undo(&mut engine, command, "undo.sewEdges");
        let [seam] = seams(&snapshot) else {
            panic!("one seam")
        };
        assert_eq!(seam.number, 1);
        assert_eq!(seam.tag, "S1");
        assert_eq!(seam.color, 0);
        assert_eq!(seam.a.piece, piece_id(&engine, 0));
        assert_eq!(seam.a.segments, [left[1]]);
        assert_eq!(seam.b.segments, [right[3]]);
        assert_eq!((seam.a.length, seam.b.length), (50.0, 50.0));
        assert_eq!((seam.difference, seam.unequal), (0.0, false));
        // Both outlines are clockwise: B runs against its outline, like a zip. The top of the
        // left piece's right side (B) is sewn to the top of the right piece's left side (A).
        assert!(!seam.reversed);
        let model = &engine.seams()[0];
        assert_eq!(model.b_start(), right[0]);
        assert!(
            seam.id.0 > right[3].0,
            "the seam ID comes from the same counter"
        );
    }

    #[test]
    fn sew_two_edges_of_one_piece_and_tags_take_the_smallest_free_number() {
        let (mut engine, left, right) = engine();
        // A sleeve: the left and the right side of one piece.
        let sleeve = Command::AddSeam {
            a: span(&engine, 0, left[1], left[2]),
            b: span(&engine, 0, left[3], left[0]),
        };
        let first = engine.apply(sleeve).unwrap();
        assert_eq!(seams(&first)[0].a.piece, seams(&first)[0].b.piece);
        assert!(!seams(&first)[0].reversed);
        // M:N: the same edge in a second seam.
        engine
            .apply(Command::AddSeam {
                a: span(&engine, 0, left[1], left[2]),
                b: span(&engine, 1, right[3], right[0]),
            })
            .unwrap();
        engine
            .apply(Command::AddSeam {
                a: span(&engine, 0, left[0], left[1]),
                b: span(&engine, 1, right[0], right[1]),
            })
            .unwrap();
        let tags =
            |engine: &Engine| -> Vec<String> { engine.seams().iter().map(Seam::tag).collect() };
        assert_eq!(tags(&engine), ["S1", "S2", "S3"]);
        let s1 = engine.seams()[0].id;
        engine
            .apply(Command::DeleteSeams { seams: vec![s1] })
            .unwrap();
        assert_eq!(tags(&engine), ["S2", "S3"], "tags do not change");
        engine
            .apply(Command::AddSeam {
                a: span(&engine, 0, left[2], left[3]),
                b: span(&engine, 1, right[2], right[3]),
            })
            .unwrap();
        assert_eq!(
            tags(&engine),
            ["S2", "S3", "S1"],
            "the smallest free number"
        );
        // Nine seams: the colors go around.
        let seam = Seam {
            id: SeamId(1),
            number: 9,
            a: span(&engine, 0, left[0], left[1]),
            b: span(&engine, 0, left[2], left[3]),
            reversed: false,
            ease: None,
            fold: 0.0,
        };
        assert_eq!(seam.color(), 0);
    }

    /// A pocket drawn upside down is sewn the same: the shapes of the two sides say which end
    /// goes where.
    #[test]
    fn a_piece_drawn_upside_down_is_sewn_onto_the_line_without_a_twist() {
        for degrees in [0.0, 90.0, 180.0] {
            let (mut engine, _, _) = engine();
            let host = piece_id(&engine, 0);
            engine
                .apply(Command::AddInternalLine {
                    piece: host,
                    points: vec![p(20.0, 10.0), p(20.0, 40.0), p(50.0, 40.0), p(50.0, 10.0)],
                })
                .unwrap();
            let line = engine.piece(host).unwrap().internal_lines()[0]
                .points()
                .to_vec();
            engine
                .apply(Command::AddPiece {
                    points: vec![p(200.0, 0.0), p(230.0, 0.0), p(230.0, 30.0), p(200.0, 30.0)],
                    name: "Pocket".into(),
                })
                .unwrap();
            let pocket = engine.pieces().last().unwrap();
            let id = pocket.id();
            let at: Vec<PointId> = pocket.outline().iter().map(|s| s.start).collect();
            engine
                .apply(Command::RotatePieces {
                    pieces: vec![id],
                    angle: degrees,
                })
                .unwrap();
            let side = EdgeSpan {
                piece: id,
                from: at[1],
                to: at[0],
                mirrored: false,
            };
            engine
                .apply(Command::AddSeam {
                    a: side,
                    b: span(&engine, 0, line[0], line[3]),
                })
                .unwrap();
            // The pocket's right side goes to the right end of the line, however it was drawn.
            assert_eq!(engine.seams()[0].b_start(), line[3], "{degrees}");
        }
    }

    /// v2 ticket 26: a side can be a span of an inner line: a pocket's sides and bottom on the U
    /// drawn on the front.
    #[test]
    fn sew_edges_to_an_inner_line() {
        let (mut engine, left, right) = engine();
        // A U in the left piece, 30 wide and 20 deep, open at the top, drawn left to right.
        let host = piece_id(&engine, 0);
        engine
            .apply(Command::AddInternalLine {
                piece: host,
                points: vec![p(20.0, 10.0), p(20.0, 30.0), p(50.0, 30.0), p(50.0, 10.0)],
            })
            .unwrap();
        let line: Vec<PointId> = engine.piece(host).unwrap().internal_lines()[0]
            .points()
            .to_vec();
        // The pocket: a 30 × 20 rectangle; its right, bottom and left sides.
        engine
            .apply(Command::MovePoints {
                points: right.to_vec(),
                delta: p(100.0, 0.0),
            })
            .unwrap();
        for (point, to) in
            right
                .iter()
                .zip([p(0.0, 0.0), p(30.0, 0.0), p(30.0, 20.0), p(0.0, 20.0)])
        {
            let at = engine
                .piece(piece_id(&engine, 1))
                .unwrap()
                .point(*point)
                .unwrap();
            engine
                .apply(Command::MovePoints {
                    points: vec![*point],
                    delta: p(to.x + 200.0 - at.x, to.y - at.y),
                })
                .unwrap();
        }
        let side = span(&engine, 1, right[1], right[0]);
        // The points of the line in either order: a side runs along the line.
        let command = Command::AddSeam {
            a: side,
            b: span(&engine, 0, line[3], line[0]),
        };
        let snapshot = apply_and_check_undo(&mut engine, command, "undo.sewEdges");
        let [seam] = seams(&snapshot) else {
            panic!("one seam")
        };
        assert_eq!((seam.a.length, seam.b.length), (70.0, 70.0));
        assert_eq!(seam.b.segments, line[..3]);
        assert_eq!((seam.b.from, seam.b.to), (line[0], line[3]));
        // The pocket lies on the piece the same way up: its right side goes to the right end of
        // the line. It starts at its top right corner, so B runs from its end.
        assert!(!seam.reversed);
        assert_eq!(engine.seams()[0].b_start(), line[3]);
        // Saved and loaded in the form of any seam.
        let bytes = engine.save().unwrap();
        let file: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(
            file["project"]["seams"][0]["b"],
            json!({ "piece": host.0, "from": line[0].0, "to": line[3].0 })
        );
        let mut copy = Engine::new();
        copy.load(&bytes).unwrap();
        assert_eq!(copy.seams(), engine.seams());
        // A point added on the line stays in the side; an end point deleted removes the seam.
        let added = engine
            .apply(Command::InsertPoint {
                segment: line[1],
                t: 0.5,
            })
            .unwrap();
        assert_eq!(seams(&added)[0].b.segments.len(), 4);
        let removed = engine
            .apply(Command::DeletePoints {
                points: vec![line[0]],
            })
            .unwrap();
        assert!(seams(&removed).is_empty());
        // Two sides on one line overlap; a point of the outline and one of a line are no span.
        engine.apply(Command::Undo).unwrap();
        assert_eq!(
            engine.apply(Command::AddSeam {
                a: span(&engine, 0, line[0], line[2]),
                b: span(&engine, 0, line[1], line[3]),
            }),
            Err(CommandError::SidesOverlap)
        );
        assert_eq!(
            engine.apply(Command::AddSeam {
                a: span(&engine, 0, left[0], line[1]),
                b: side,
            }),
            Err(CommandError::SpanNotValid)
        );
    }

    #[test]
    fn sew_refuses_spans_that_are_not_valid() {
        let (mut engine, left, right) = engine();
        let before = engine.snapshot();
        let valid = span(&engine, 1, right[3], right[0]);
        let cases = [
            (
                span(&engine, 0, left[1], left[1]),
                CommandError::SpanNotValid,
            ),
            (
                EdgeSpan::new(PieceId(999), left[1], left[2]),
                CommandError::PieceNotFound(PieceId(999)),
            ),
            (
                span(&engine, 0, left[1], PointId(999)),
                CommandError::PointNotFound(PointId(999)),
            ),
            // A point of the other piece.
            (
                span(&engine, 0, left[1], right[2]),
                CommandError::PointNotFound(right[2]),
            ),
        ];
        for (a, error) in cases {
            assert_eq!(engine.apply(Command::AddSeam { a, b: valid }), Err(error));
        }
        // Overlapping sides on one piece: B → D and C → A share C → D.
        assert_eq!(
            engine.apply(Command::AddSeam {
                a: span(&engine, 0, left[1], left[3]),
                b: span(&engine, 0, left[2], left[0]),
            }),
            Err(CommandError::SidesOverlap)
        );
        assert_eq!(
            engine.apply(Command::AddSeam {
                a: span(&engine, 0, left[1], left[2]),
                b: span(&engine, 0, left[1], left[2]),
            }),
            Err(CommandError::SidesOverlap)
        );
        assert_eq!(engine.snapshot(), before, "nothing changed");
        // The same two sides again, in any order.
        engine.apply(side_seam(&engine, left, right)).unwrap();
        let swapped = Command::AddSeam {
            a: valid,
            b: span(&engine, 0, left[1], left[2]),
        };
        assert_eq!(engine.apply(swapped), Err(CommandError::AlreadySewn(1)));
        assert_eq!(
            CommandError::AlreadySewn(1).to_string(),
            "error.alreadySewn { tag: \"S1\" }"
        );
    }

    #[test]
    fn a_span_walks_over_the_end_of_the_outline() {
        let (mut engine, left, right) = engine();
        // D → A → B: the last segment and the first one.
        let around = span(&engine, 0, left[3], left[1]);
        let piece = engine.piece(around.piece).unwrap();
        assert_eq!(
            piece.span_segments(left[3], left[1]).unwrap(),
            [left[3], left[0]]
        );
        assert_eq!(
            piece.span_segments(left[1], left[3]).unwrap(),
            [left[1], left[2]]
        );
        assert_eq!(piece.span_segments(left[0], left[3]).unwrap().len(), 3);
        assert_eq!(piece.span_segments(left[0], left[0]), None);
        let geometry = engine.span(&around).unwrap();
        assert_eq!(geometry.length, 150.0);
        assert_eq!(geometry.path().start, p(0.0, 50.0));
        assert_eq!(
            geometry.path().segments.last().unwrap().end(),
            p(100.0, 0.0)
        );
        // Halfway along 150 mm: on the top edge, 25 mm from A, going right.
        assert_eq!(geometry.at_length(75.0), (p(25.0, 0.0), Some(p(1.0, 0.0))));
        assert_eq!(geometry.at_length(-5.0).0, p(0.0, 50.0), "clamped");
        assert_eq!(geometry.at_length(500.0).0, p(100.0, 0.0), "clamped");

        let snapshot = engine
            .apply(Command::AddSeam {
                a: around,
                b: span(&engine, 1, right[1], right[3]),
            })
            .unwrap();
        let seam = &seams(&snapshot)[0];
        assert_eq!(seam.a.segments, [left[3], left[0]]);
        assert_eq!((seam.a.length, seam.b.length), (150.0, 150.0));
    }

    #[test]
    fn lengths_follow_curves_and_show_the_difference() {
        let (mut engine, left, right) = engine();
        engine.apply(side_seam(&engine, left, right)).unwrap();
        // Bend the left piece's right side: a curve is longer than its chord.
        engine
            .apply(Command::ConvertSegment {
                segment: left[1],
                kind: SegmentKind::Cubic,
            })
            .unwrap();
        let snapshot = engine
            .apply(Command::MoveHandle {
                segment: left[1],
                handle: crate::HandleEnd::Start,
                position: p(130.0, 15.0),
            })
            .unwrap();
        let seam = &seams(&snapshot)[0];
        let (from, curve) = engine.pieces().next().unwrap().segment(left[1]).unwrap();
        assert_eq!(seam.a.length, curve.length(from));
        assert!(seam.a.length > 50.0 + SEAM_TOLERANCE, "{}", seam.a.length);
        assert_eq!(seam.difference, seam.a.length - 50.0);
        assert!(seam.unequal);
        // Exactly at the tolerance: equal enough.
        let snapshot = engine
            .apply(Command::ConvertSegment {
                segment: left[1],
                kind: SegmentKind::Line,
            })
            .unwrap();
        assert!(!seams(&snapshot)[0].unequal);
        let snapshot = engine
            .apply(Command::SetSegmentLength {
                segment: right[3],
                length: 50.0 - SEAM_TOLERANCE,
            })
            .unwrap();
        let seam = &seams(&snapshot)[0];
        assert!((seam.difference - SEAM_TOLERANCE).abs() < 1e-9);
        let snapshot = engine
            .apply(Command::SetSegmentLength {
                segment: right[3],
                length: 46.9,
            })
            .unwrap();
        assert!(seams(&snapshot)[0].unequal);
    }

    #[test]
    fn the_default_direction_follows_the_outlines() {
        let (mut engine, left, right) = engine();
        // Drag C of the right piece far left: its outline turns counterclockwise.
        let flipped = engine
            .apply(Command::MovePoints {
                points: vec![right[1], right[2]],
                delta: p(-300.0, 0.0),
            })
            .unwrap();
        assert!(!engine.pieces().nth(1).unwrap().is_clockwise());
        assert!(flipped.project.unwrap().pieces[1].area > 0.0);
        let snapshot = engine.apply(side_seam(&engine, left, right)).unwrap();
        assert!(
            seams(&snapshot)[0].reversed,
            "the outlines turn in opposite ways"
        );
    }

    #[test]
    fn flip_changes_the_direction_of_side_b() {
        let (mut engine, left, right) = engine();
        engine.apply(side_seam(&engine, left, right)).unwrap();
        let id = engine.seams()[0].id;
        let snapshot =
            apply_and_check_undo(&mut engine, Command::FlipSeam { seam: id }, "undo.flipSeam");
        assert!(seams(&snapshot)[0].reversed);
        assert_eq!(engine.seams()[0].b_start(), right[3]);
        engine.apply(Command::FlipSeam { seam: id }).unwrap();
        assert!(!engine.seams()[0].reversed);
        assert_eq!(
            engine.apply(Command::FlipSeam { seam: SeamId(999) }),
            Err(CommandError::SeamNotFound(SeamId(999)))
        );
    }

    /// v2 ticket 25: a seam's fold angle is one undo step, goes through a save and a load, and
    /// only a seam with one has the field.
    #[test]
    fn a_seam_takes_a_fold_angle() {
        let (mut engine, left, right) = engine();
        engine.apply(side_seam(&engine, left, right)).unwrap();
        let id = engine.seams()[0].id;
        let file = |engine: &mut Engine| String::from_utf8(engine.save().unwrap()).unwrap();
        let folds = |text: &str| text.contains("\"fold\": -180.0");
        assert!(!folds(&file(&mut engine)));
        let set = |angle| Command::SetSeamFold { seam: id, angle };
        let snapshot = apply_and_check_undo(&mut engine, set(-180.0), "undo.setSeamFold");
        assert_eq!(seams(&snapshot)[0].fold, -180.0);
        let saved = file(&mut engine);
        assert!(folds(&saved), "{saved}");
        let mut other = Engine::new();
        other.load(saved.as_bytes()).unwrap();
        assert_eq!(other.seams()[0].fold, -180.0);
        // The same angle again is no step; an angle out of range is refused.
        let steps = engine.snapshot().undo;
        assert_eq!(engine.apply(set(-180.0)).unwrap().undo, steps);
        for bad in [180.5, f64::NAN] {
            assert_eq!(engine.apply(set(bad)), Err(CommandError::AngleNotValid));
        }
        let damaged = saved.replace("\"fold\": -180.0", "\"fold\": -190.0");
        assert!(Engine::new().load(damaged.as_bytes()).is_err());
    }

    #[test]
    fn delete_seams() {
        let (mut engine, left, right) = engine();
        engine.apply(side_seam(&engine, left, right)).unwrap();
        engine
            .apply(Command::AddSeam {
                a: span(&engine, 0, left[0], left[1]),
                b: span(&engine, 1, right[0], right[1]),
            })
            .unwrap();
        let ids: Vec<SeamId> = engine.seams().iter().map(|s| s.id).collect();
        let one = apply_and_check_undo(
            &mut engine,
            Command::DeleteSeams {
                seams: vec![ids[0]],
            },
            "undo.deleteSeam",
        );
        assert_eq!(seams(&one).len(), 1);
        let none = apply_and_check_undo(
            &mut engine,
            Command::DeleteSeams {
                seams: vec![ids[1]],
            },
            "undo.deleteSeam",
        );
        assert_eq!(seams(&none).len(), 0);
        engine.apply(Command::Undo).unwrap();
        engine.apply(Command::Undo).unwrap();
        apply_and_check_undo(
            &mut engine,
            Command::DeleteSeams { seams: ids.clone() },
            "undo.deleteSeams",
        );
        // All deleted now: deleting them again is refused; an empty list changes nothing.
        let before = engine.snapshot();
        assert_eq!(
            engine.apply(Command::DeleteSeams { seams: ids.clone() }),
            Err(CommandError::SeamNotFound(ids[0]))
        );
        assert_eq!(
            engine.apply(Command::DeleteSeams { seams: vec![] }),
            Ok(before.clone())
        );
        assert_eq!(engine.snapshot(), before);
    }

    #[test]
    fn deleting_an_end_point_removes_the_seam_in_the_same_step() {
        let (mut engine, left, right) = engine();
        // A over two segments: A → B → C. B is inside the span, C is its end.
        engine
            .apply(Command::AddSeam {
                a: span(&engine, 0, left[0], left[2]),
                b: span(&engine, 1, right[1], right[3]),
            })
            .unwrap();
        // A point inside the span: the seam stays, with one segment less.
        let inside = apply_and_check_undo(
            &mut engine,
            Command::DeletePoints {
                points: vec![left[1]],
            },
            "undo.deletePoint",
        );
        let seam = &seams(&inside)[0];
        assert_eq!(seam.a.segments, [left[0]]);
        assert!((seam.a.length - 100.0_f64.hypot(50.0)).abs() < 1e-9);
        engine.apply(Command::Undo).unwrap();
        // An added point inside the span: the span keeps it.
        let added = engine
            .apply(Command::InsertPoint {
                segment: left[1],
                t: 0.5,
            })
            .unwrap();
        assert_eq!(seams(&added)[0].a.segments.len(), 3);
        assert_eq!(seams(&added)[0].a.length, 150.0);
        engine.apply(Command::Undo).unwrap();
        // The end point C: the seam goes, in the same undo step.
        let removed = apply_and_check_undo(
            &mut engine,
            Command::DeletePoints {
                points: vec![left[2]],
            },
            "undo.deletePoint",
        );
        assert!(seams(&removed).is_empty());
        engine.apply(Command::Undo).unwrap();
        assert_eq!(
            engine.seams().len(),
            1,
            "one undo brings back the point and the seam"
        );
        // A point of B's piece at its start.
        engine
            .apply(Command::DeletePoints {
                points: vec![right[1]],
            })
            .unwrap();
        assert!(engine.seams().is_empty());
    }

    #[test]
    fn deleting_a_piece_removes_its_seams() {
        let (mut engine, left, right) = engine();
        engine.apply(side_seam(&engine, left, right)).unwrap();
        // A seam on the right piece only stays.
        engine
            .apply(Command::AddSeam {
                a: span(&engine, 1, right[0], right[1]),
                b: span(&engine, 1, right[2], right[3]),
            })
            .unwrap();
        let first = piece_id(&engine, 0);
        let snapshot = apply_and_check_undo(
            &mut engine,
            Command::DeletePieces {
                pieces: vec![first],
            },
            "undo.deletePiece",
        );
        assert_eq!(seams(&snapshot).len(), 1);
        assert_eq!(seams(&snapshot)[0].tag, "S2");
    }

    #[test]
    fn a_seam_follows_moved_points() {
        let (mut engine, left, right) = engine();
        engine.apply(side_seam(&engine, left, right)).unwrap();
        let snapshot = engine
            .apply(Command::MovePoints {
                points: vec![left[2]],
                delta: p(0.0, 10.0),
            })
            .unwrap();
        let seam = &seams(&snapshot)[0];
        assert_eq!(seam.a.length, 60.0);
        assert_eq!(seam.difference, 10.0);
        assert!(seam.unequal);
    }

    #[test]
    fn a_gesture_that_changes_only_seams_is_a_step() {
        let (mut engine, left, right) = engine();
        engine.apply(Command::BeginGesture).unwrap();
        engine.apply(side_seam(&engine, left, right)).unwrap();
        let snapshot = engine.apply(Command::CommitGesture).unwrap();
        assert_eq!(snapshot.undo.as_deref(), Some("undo.sewEdges"));
        engine.apply(Command::BeginGesture).unwrap();
        let id = engine.seams()[0].id;
        engine.apply(Command::FlipSeam { seam: id }).unwrap();
        engine.apply(Command::CancelGesture).unwrap();
        assert!(!engine.seams()[0].reversed, "cancel puts back the seam");
    }

    #[test]
    fn seam_wire_format() {
        let command = Command::AddSeam {
            a: EdgeSpan::new(PieceId(1), PointId(2), PointId(3)),
            b: EdgeSpan::new(PieceId(6), PointId(9), PointId(7)),
        };
        let wire = json!({ "type": "addSeam", "a": { "piece": 1, "from": 2, "to": 3 }, "b": { "piece": 6, "from": 9, "to": 7 } });
        // Ticket 36: a side on the mirrored half has "mirrored": true; a drawn side has none.
        let mirrored = Command::AddSeam {
            a: EdgeSpan::new(PieceId(1), PointId(2), PointId(3)).mirror(),
            b: EdgeSpan::new(PieceId(6), PointId(9), PointId(7)),
        };
        let mirrored_wire = json!({ "type": "addSeam", "a": { "piece": 1, "from": 2, "to": 3, "mirrored": true }, "b": { "piece": 6, "from": 9, "to": 7 } });
        assert_eq!(
            serde_json::from_value::<Command>(json!({ "type": "addSeam", "a": { "piece": 1, "from": 2, "to": 3, "mirrored": false }, "b": { "piece": 6, "from": 9, "to": 7 } })).unwrap(),
            command
        );
        for (command, wire) in [
            (command, wire),
            (mirrored, mirrored_wire),
            (
                Command::FlipSeam { seam: SeamId(11) },
                json!({ "type": "flipSeam", "seam": 11 }),
            ),
            (
                Command::DeleteSeams {
                    seams: vec![SeamId(11)],
                },
                json!({ "type": "deleteSeams", "seams": [11] }),
            ),
        ] {
            assert_eq!(serde_json::to_value(&command).unwrap(), wire);
            assert_eq!(serde_json::from_value::<Command>(wire).unwrap(), command);
        }

        let (mut engine, left, right) = engine();
        engine.apply(side_seam(&engine, left, right)).unwrap();
        let wire = serde_json::to_value(engine.snapshot()).unwrap();
        assert_eq!(
            wire["project"]["seams"],
            json!([{
                "id": 11, "number": 1, "tag": "S1", "color": 0,
                "a": { "piece": 1, "from": 3, "to": 4, "mirrored": false, "segments": [3], "length": 50.0 },
                "b": { "piece": 6, "from": 10, "to": 7, "mirrored": false, "segments": [10], "length": 50.0 },
                "reversed": false, "difference": 0.0, "signedDifference": 0.0, "ease": null,
                "unequal": false, "mirrorSewn": false, "fold": 0.0
            }])
        );
    }

    // Ticket 36: seams on the mirrored half of a folded piece.

    /// A folded front, a folded back and a plain piece. The front and the back are the right half
    /// of a 200 × 100 mm rectangle (from x = 0 to 100, the back 300 mm to the right), folded on
    /// their left side (D → A). The plain piece is 100 × 100 mm at x = 600. The points of each
    /// in outline order (clockwise from the top left): A, B, C, D.
    fn folded() -> (Engine, [PieceId; 3], [[PointId; 4]; 3]) {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        for x in [0.0, 300.0, 600.0] {
            engine
                .apply(Command::AddPiece {
                    points: vec![
                        p(x, 0.0),
                        p(x + 100.0, 0.0),
                        p(x + 100.0, 100.0),
                        p(x, 100.0),
                    ],
                    name: "Piece".into(),
                })
                .unwrap();
        }
        let pieces = [0, 1, 2].map(|i| piece_id(&engine, i));
        let points = [0, 1, 2].map(|i| {
            let outline = engine.pieces().nth(i).unwrap().outline();
            [0, 1, 2, 3].map(|k| outline[k].start)
        });
        for i in [0, 1] {
            engine
                .apply(Command::SetFold {
                    segment: points[i][3],
                })
                .unwrap();
        }
        (engine, pieces, points)
    }

    /// The positions sewn together at the two ends of a seam: (start of A, start of B) and (end
    /// of A, end of B), each pair sorted and the two pairs sorted, µm.
    fn sewn_ends(engine: &Engine, seam: &Seam) -> [[(i64, i64); 2]; 2] {
        let a = engine.span(&seam.a).unwrap().path();
        let b = engine.span(&seam.b).unwrap().path();
        let ends = |path: &Path| (path.start, path.segments.last().unwrap().end());
        let (a0, a1) = ends(&a);
        let (b_from, b_to) = ends(&b);
        let (b0, b1) = if seam.reversed {
            (b_from, b_to)
        } else {
            (b_to, b_from)
        };
        let round = |q: Point| ((q.x * 1000.0).round() as i64, (q.y * 1000.0).round() as i64);
        let pair = |u: Point, v: Point| {
            let mut pair = [round(u), round(v)];
            pair.sort();
            pair
        };
        let mut ends = [pair(a0, b0), pair(a1, b1)];
        ends.sort();
        ends
    }

    /// What the garment sews: the ends of every seam and of the mirrors that are sewn, sorted.
    fn garment(engine: &Engine) -> Vec<[[(i64, i64); 2]; 2]> {
        let mut all: Vec<_> = engine
            .seams()
            .iter()
            .chain(&engine.mirror_seams())
            .map(|seam| sewn_ends(engine, seam))
            .collect();
        all.sort();
        all
    }

    #[test]
    fn a_side_on_the_mirrored_half_is_the_image_of_its_segments() {
        let (engine, [front, _, plain], [f, _, k]) = folded();
        let drawn = EdgeSpan::new(front, f[1], f[2]);
        let mirrored = drawn.mirror();
        assert!(mirrored.mirrored && mirrored.mirror() == drawn);
        let path = engine.span(&drawn).unwrap().path();
        assert_eq!(
            (path.start, path.segments[0].end()),
            (p(100.0, 0.0), p(100.0, 100.0))
        );
        // The image runs the same way: from the image of B to the image of C.
        let image = engine.span(&mirrored).unwrap();
        let path = image.path();
        assert_eq!(
            (path.start, path.segments[0].end()),
            (p(-100.0, 0.0), p(-100.0, 100.0))
        );
        assert_eq!(image.length, 100.0);
        assert_eq!(image.at_length(25.0), (p(-100.0, 25.0), Some(p(0.0, 1.0))));
        // A mirror turns the outline the other way.
        let piece = engine.piece(front).unwrap();
        assert!(piece.turns_clockwise(&drawn) && !piece.turns_clockwise(&mirrored));
        // A piece without a fold has no mirrored half.
        assert_eq!(
            engine.span(&EdgeSpan::new(plain, k[1], k[2]).mirror()),
            None
        );
    }

    #[test]
    fn sew_an_edge_of_the_mirrored_half_to_a_plain_piece_with_undo_and_redo() {
        let (mut engine, [front, _, plain], [f, _, k]) = folded();
        // The front's left side (the image of B → C, at x = -100) to the plain piece's left side.
        let a = EdgeSpan::new(front, f[1], f[2]).mirror();
        let b = EdgeSpan::new(plain, k[3], k[0]);
        let snapshot =
            apply_and_check_undo(&mut engine, Command::AddSeam { a, b }, "undo.sewEdges");
        let [seam] = seams(&snapshot) else {
            panic!("one seam")
        };
        assert!(seam.a.mirrored && !seam.b.mirrored);
        assert_eq!(
            (seam.a.segments.as_slice(), seam.a.length),
            ([f[1]].as_slice(), 100.0)
        );
        // The mirrored side turns the other way: B runs in its outline order. The top of the
        // front's left side (the image of B) is sewn to the bottom of the plain piece's left side,
        // as two left sides of plain pieces are sewn (a zip, top to bottom).
        assert!(seam.reversed);
        assert_eq!(
            sewn_ends(&engine, &engine.seams()[0]),
            [
                [(-100_000, 0), (600_000, 100_000)],
                [(-100_000, 100_000), (600_000, 0)]
            ]
        );
        // The plain piece is not folded: no mirror is sewn.
        assert!(!seam.mirror_sewn);
        assert!(engine.mirror_seams().is_empty());
        // The saved project has the side; a load gives the same seam.
        let bytes = engine.save().unwrap();
        let file: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(file["project"]["seams"][0]["a"]["mirrored"], json!(true));
        assert!(file["project"]["seams"][0]["b"].get("mirrored").is_none());
        let mut copy = Engine::new();
        copy.load(&bytes).unwrap();
        assert_eq!(copy.seams(), engine.seams());
        // The drawn half of the same edge is another edge: it can be sewn too.
        engine
            .apply(Command::AddSeam {
                a: EdgeSpan::new(front, f[1], f[2]),
                b: EdgeSpan::new(plain, k[1], k[2]),
            })
            .unwrap();
        assert_eq!(engine.seams().len(), 2);
    }

    #[test]
    fn a_seam_between_two_folded_pieces_also_sews_its_mirror() {
        let (mut engine, [front, back, _], [f, b, _]) = folded();
        // The front's right side (drawn) to the back's left side (mirrored).
        let seam = Command::AddSeam {
            a: EdgeSpan::new(front, f[1], f[2]),
            b: EdgeSpan::new(back, b[1], b[2]).mirror(),
        };
        let snapshot = engine.apply(seam).unwrap();
        assert!(seams(&snapshot)[0].mirror_sewn);
        let s1 = engine.seams()[0].clone();
        let mirrors = engine.mirror_seams();
        assert_eq!(mirrors, [s1.mirror()]);
        // The mirror: the front's left side (mirrored) to the back's right side (drawn), with the
        // same tag and direction, sewn top to top as the seam.
        let mirror = &mirrors[0];
        assert!(mirror.a.mirrored && !mirror.b.mirrored);
        assert_eq!((mirror.id, mirror.number), (s1.id, 1));
        assert_eq!(
            sewn_ends(&engine, &s1),
            [
                [(100_000, 0), (200_000, 0)],
                [(100_000, 100_000), (200_000, 100_000)]
            ]
        );
        assert_eq!(
            sewn_ends(&engine, mirror),
            [
                [(-100_000, 0), (400_000, 0)],
                [(-100_000, 100_000), (400_000, 100_000)]
            ]
        );
        // The mirror's edges are sewn already, in either order of the sides.
        for (a, b) in [(mirror.a, mirror.b), (mirror.b, mirror.a), (s1.b, s1.a)] {
            assert_eq!(
                engine.apply(Command::AddSeam { a, b }),
                Err(CommandError::AlreadySewn(1))
            );
        }
        // The front's right side sewn to its own image (a tube): its mirror is itself.
        let snapshot = engine
            .apply(Command::AddSeam {
                a: EdgeSpan::new(front, f[0], f[1]),
                b: EdgeSpan::new(front, f[0], f[1]).mirror(),
            })
            .unwrap();
        assert!(!seams(&snapshot)[1].mirror_sewn);
        assert_eq!(engine.mirror_seams().len(), 1);
        // A seam and its own mirror drawn as two seams (a file): neither sews a third.
        let mut file: serde_json::Value = serde_json::from_slice(&engine.save().unwrap()).unwrap();
        let mut second = file["project"]["seams"][0].clone();
        second["id"] = json!(99);
        second["number"] = json!(3);
        second["a"]["mirrored"] = json!(true);
        second["b"].as_object_mut().unwrap().remove("mirrored");
        file["project"]["seams"]
            .as_array_mut()
            .unwrap()
            .push(second);
        let mut copy = Engine::new();
        copy.load(&serde_json::to_vec(&file).unwrap()).unwrap();
        assert_eq!(copy.seams().len(), 3);
        assert!(copy.mirror_seams().is_empty());
        // Clear the back's fold: its mirrored side goes (the app says so), and with it the seam.
        let snapshot = apply_and_check_undo(
            &mut engine,
            Command::ClearFold { piece: back },
            "undo.clearFoldLine",
        );
        assert_eq!(
            seams(&snapshot).len(),
            1,
            "the seam on the mirrored half is removed"
        );
        assert!(engine.mirror_seams().is_empty());
    }

    #[test]
    fn sides_on_the_mirrored_half_follow_the_rules_of_seams() {
        let (mut engine, [front, back, plain], [f, b, k]) = folded();
        let before = engine.snapshot();
        let other = EdgeSpan::new(plain, k[3], k[0]);
        let cases = [
            // No fold, no mirrored half.
            (
                EdgeSpan::new(plain, k[1], k[2]).mirror(),
                other,
                CommandError::NoMirroredHalf,
            ),
            // C → A covers the fold segment D → A on either half.
            (
                EdgeSpan::new(front, f[2], f[0]).mirror(),
                other,
                CommandError::SeamOnFold,
            ),
            // Two sides on the mirrored half with B → C in common.
            (
                EdgeSpan::new(back, b[0], b[2]).mirror(),
                EdgeSpan::new(back, b[1], b[3]).mirror(),
                CommandError::SidesOverlap,
            ),
        ];
        for (a, b, error) in cases {
            assert_eq!(engine.apply(Command::AddSeam { a, b }), Err(error));
        }
        assert_eq!(engine.snapshot(), before, "nothing changed");
        assert_eq!(
            CommandError::NoMirroredHalf.to_string(),
            "error.noMirroredHalf"
        );
        // The same segments on the two halves do not overlap. A seam may end at a fold point.
        engine
            .apply(Command::AddSeam {
                a: EdgeSpan::new(back, b[0], b[2]),
                b: EdgeSpan::new(back, b[1], b[3]).mirror(),
            })
            .unwrap();
        // The fold cannot go under a mirrored side either.
        engine
            .apply(Command::AddSeam {
                a: EdgeSpan::new(front, f[2], f[3]).mirror(),
                b: other,
            })
            .unwrap();
        assert_eq!(
            engine.apply(Command::SetFold { segment: f[2] }),
            Err(CommandError::SeamOnFold)
        );
    }

    #[test]
    fn unfold_keeps_the_garment_sewn() {
        let (mut engine, [front, back, plain], [f, b, k]) = folded();
        // S1: the front's right side to the back's left side (its mirror: the front's left side to
        // the back's right side). S2: the front's top on the mirrored half to the plain piece's
        // top. S3: a dart on the front, from its top to its right side, both on the mirrored half.
        for (a, b) in [
            (
                EdgeSpan::new(front, f[1], f[2]),
                EdgeSpan::new(back, b[1], b[2]).mirror(),
            ),
            (
                EdgeSpan::new(front, f[0], f[1]).mirror(),
                EdgeSpan::new(plain, k[0], k[1]),
            ),
            (
                EdgeSpan::new(front, f[2], f[3]).mirror(),
                EdgeSpan::new(front, f[1], f[2]).mirror(),
            ),
        ] {
            engine.apply(Command::AddSeam { a, b }).unwrap();
        }
        // S1 and S3 have their mirrors sewn (the dart is on the drawn half too); S2 does not.
        assert_eq!(engine.mirror_seams().len(), 2);
        let sewn = garment(&engine);
        assert_eq!(sewn.len(), 5);
        let before = engine.snapshot().project;
        let snapshot = engine.apply(Command::Unfold { piece: front }).unwrap();
        assert_eq!(snapshot.undo.as_deref(), Some("undo.unfold"));
        // The front's sides are all on its drawn outline now; the back is still folded. The
        // mirrors of S1 and S3 are S4 and S5, seams of their own.
        let seams = &snapshot.project.as_ref().unwrap().seams;
        let tags: Vec<&str> = seams.iter().map(|s| s.tag.as_str()).collect();
        assert_eq!(tags, ["S1", "S2", "S3", "S4", "S5"]);
        assert!(seams.iter().all(|s| {
            [&s.a, &s.b]
                .iter()
                .all(|side| side.piece != front || !side.mirrored)
        }));
        assert!(seams[0].b.mirrored && !seams[3].b.mirrored);
        assert!(engine.mirror_seams().is_empty());
        // The same edges are sewn, end to end, as before.
        assert_eq!(garment(&engine), sewn);
        // One undo step.
        let undone = engine.apply(Command::Undo).unwrap();
        assert_eq!(undone.project, before);
    }

    #[test]
    fn the_hit_tests_say_which_half() {
        let (engine, [front, ..], [f, ..]) = folded();
        let hit = engine.outline_at(p(-101.0, 30.0), 2.0).unwrap();
        assert_eq!((hit.piece, hit.segment, hit.mirrored), (front, f[1], true));
        let hit = engine.outline_at(p(101.0, 30.0), 2.0).unwrap();
        assert_eq!((hit.segment, hit.mirrored), (f[1], false));
        let hit = engine.outline_point_at(p(-99.0, 99.0), 2.0).unwrap();
        assert_eq!((hit.point, hit.mirrored), (f[2], true));
        // A fold end is its own image: on the drawn half.
        let hit = engine.outline_point_at(p(0.5, 0.5), 2.0).unwrap();
        assert_eq!((hit.point, hit.mirrored), (f[0], false));
    }

    /// A version 10 file (ticket 36): a folded front (its fold D → A, from point 5) and a plain
    /// piece, sewn from the front's mirrored half. Keep this test (the fixture test of the
    /// version; see `document.rs`).
    const VERSION_10: &str = r#"{
  "format": "toile",
  "version": 10,
  "nextId": 12,
  "project": {
    "name": "Mirrored seam",
    "pieces": [
      {
        "id": 1,
        "name": "Front",
        "points": {
          "2": { "x": 0.0, "y": 0.0 },
          "3": { "x": 100.0, "y": 0.0 },
          "4": { "x": 100.0, "y": 100.0 },
          "5": { "x": 0.0, "y": 100.0 }
        },
        "outline": [
          { "start": 2, "curve": { "type": "line" } },
          { "start": 3, "curve": { "type": "line" } },
          { "start": 4, "curve": { "type": "line" } },
          { "start": 5, "curve": { "type": "line" } }
        ],
        "fold": 5
      },
      {
        "id": 6,
        "name": "Back",
        "points": {
          "7": { "x": 300.0, "y": 0.0 },
          "8": { "x": 400.0, "y": 0.0 },
          "9": { "x": 400.0, "y": 100.0 },
          "10": { "x": 300.0, "y": 100.0 }
        },
        "outline": [
          { "start": 7, "curve": { "type": "line" } },
          { "start": 8, "curve": { "type": "line" } },
          { "start": 9, "curve": { "type": "line" } },
          { "start": 10, "curve": { "type": "line" } }
        ]
      }
    ],
    "seams": [
      {
        "id": 11,
        "number": 1,
        "a": { "piece": 1, "from": 3, "to": 4, "mirrored": true },
        "b": { "piece": 6, "from": 8, "to": 9 },
        "reversed": false
      }
    ]
  }
}"#;

    #[test]
    fn the_version_10_file_opens_with_its_mirrored_side() {
        let mut engine = Engine::new();
        let snapshot = engine.load(VERSION_10.as_bytes()).unwrap();
        let seam = &seams(&snapshot)[0];
        assert!(seam.a.mirrored && !seam.b.mirrored);
        assert_eq!((seam.a.length, seam.b.length), (100.0, 100.0));
        let path = engine.span(&engine.seams()[0].a).unwrap().path();
        assert_eq!(path.start, p(-100.0, 0.0));
        // Saved again: only the mirrored side has "mirrored".
        let file: serde_json::Value = serde_json::from_slice(&engine.save().unwrap()).unwrap();
        assert_eq!(file["version"], json!(crate::FILE_VERSION));
        assert_eq!(file["project"]["seams"][0]["a"]["mirrored"], json!(true));
        assert!(file["project"]["seams"][0]["b"].get("mirrored").is_none());
        // A mirrored side on a piece without a fold, or over the fold, is damaged data.
        let plain = VERSION_10.replace(",\n        \"fold\": 5", "");
        let on_fold = VERSION_10.replace(
            r#""a": { "piece": 1, "from": 3, "to": 4, "mirrored": true }"#,
            r#""a": { "piece": 1, "from": 4, "to": 2, "mirrored": true }"#,
        );
        for text in [plain, on_fold] {
            assert_ne!(text, VERSION_10);
            assert!(matches!(
                Engine::new().load(text.as_bytes()),
                Err(crate::LoadError::Damaged(_))
            ));
        }
    }

    #[test]
    fn an_older_file_opens_with_its_seams_on_the_drawn_half() {
        // A version 9 file: the same project, its seam on the drawn half (no "mirrored").
        let old = VERSION_10
            .replace(r#""version": 10"#, r#""version": 9"#)
            .replace(r#", "mirrored": true"#, "");
        assert!(!old.contains("mirrored"));
        let mut engine = Engine::new();
        let snapshot = engine.load(old.as_bytes()).unwrap();
        let seam = &seams(&snapshot)[0];
        assert!(!seam.a.mirrored && !seam.b.mirrored);
        let path = engine.span(&engine.seams()[0].a).unwrap().path();
        assert_eq!(path.start, p(100.0, 0.0), "the drawn half, as before");
        // Saved as version 10 with the same seam, still on the drawn half.
        let bytes = engine.save().unwrap();
        let text = String::from_utf8(bytes.clone()).unwrap();
        assert!(!text.contains("mirrored"));
        let mut copy = Engine::new();
        copy.load(&bytes).unwrap();
        assert_eq!(copy.seams(), engine.seams());
    }

    /// A version 23 file (v2 ticket 26): a rectangle sewn along its bottom to a line drawn in
    /// another one.
    const VERSION_23: &str = r#"{
  "format": "toile",
  "version": 23,
  "nextId": 16,
  "project": {
    "name": "Sewn onto a line",
    "pieces": [
      {
        "id": 1,
        "name": "Front",
        "points": {
          "2": { "x": 0.0, "y": 0.0 },
          "3": { "x": 100.0, "y": 0.0 },
          "4": { "x": 100.0, "y": 100.0 },
          "5": { "x": 0.0, "y": 100.0 },
          "13": { "x": 20.0, "y": 50.0 },
          "14": { "x": 60.0, "y": 50.0 }
        },
        "outline": [
          { "start": 2, "curve": { "type": "line" } },
          { "start": 3, "curve": { "type": "line" } },
          { "start": 4, "curve": { "type": "line" } },
          { "start": 5, "curve": { "type": "line" } }
        ],
        "internalLines": [{ "id": 12, "points": [13, 14], "curves": [{ "type": "line" }] }]
      },
      {
        "id": 6,
        "name": "Flap",
        "points": {
          "7": { "x": 200.0, "y": 0.0 },
          "8": { "x": 240.0, "y": 0.0 },
          "9": { "x": 240.0, "y": 30.0 },
          "10": { "x": 200.0, "y": 30.0 }
        },
        "outline": [
          { "start": 7, "curve": { "type": "line" } },
          { "start": 8, "curve": { "type": "line" } },
          { "start": 9, "curve": { "type": "line" } },
          { "start": 10, "curve": { "type": "line" } }
        ]
      }
    ],
    "seams": [
      {
        "id": 15,
        "number": 1,
        "a": { "piece": 6, "from": 9, "to": 10 },
        "b": { "piece": 1, "from": 13, "to": 14 },
        "reversed": false
      }
    ]
  }
}"#;

    #[test]
    fn the_version_23_file_opens_with_its_seam_on_a_line() {
        let mut engine = Engine::new();
        let snapshot = engine.load(VERSION_23.as_bytes()).unwrap();
        let seam = &seams(&snapshot)[0];
        assert_eq!((seam.a.length, seam.b.length), (40.0, 40.0));
        assert_eq!(seam.b.segments, [PointId(13)]);
        let saved: serde_json::Value = serde_json::from_slice(&engine.save().unwrap()).unwrap();
        let file: serde_json::Value = serde_json::from_str(VERSION_23).unwrap();
        assert_eq!(saved["project"]["seams"], file["project"]["seams"]);
    }
}
