//! Seams (ticket 10): two edges of the pattern that are sewn together.
//!
//! A seam has two sides, A and B. Each side is an [`EdgeSpan`]: one or more outline segments of
//! one piece that follow each other, from the point `from` along the outline (in outline order)
//! to the point `to`. A span can go over the end of the outline list (it walks around the closed
//! outline); `from == to` is not a span. A span refers to points by ID, so it follows the edits:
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

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::command::Command;
use crate::error::CommandError;
use crate::geometry::{Path, Point, Segment};
use crate::id::{IdSource, PieceId, PointId, SeamId};
use crate::piece::Piece;
use crate::project::Project;

/// The largest length difference of the two sides of a seam that is not shown as a problem, mm.
/// Later a project setting.
pub const SEAM_TOLERANCE: f64 = 3.0;
/// The number of seam color pairs (`seam-1` … `seam-8`).
pub const SEAM_COLORS: u32 = 8;

/// One side of a seam: the outline of `piece` from the point `from` to the point `to`, in
/// outline order. Wire and file format: `{ "piece": 1, "from": 2, "to": 4 }`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EdgeSpan {
    pub piece: PieceId,
    pub from: PointId,
    pub to: PointId,
}

/// Two edges sewn together. File format: `{ "id", "number", "a", "b", "reversed" }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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

    /// The point where side B starts: the point that is sewn to `a.from`.
    pub fn b_start(&self) -> PointId {
        if self.reversed {
            self.b.from
        } else {
            self.b.to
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

    /// The segments from the point `from` to the point `to` (by start point), in outline order.
    pub fn span_segments(&self, from: PointId, to: PointId) -> Option<Vec<PointId>> {
        let outline = self.outline();
        self.span_indices(from, to)
            .map(|indices| indices.iter().map(|&i| outline[i].start).collect())
    }

    /// The geometry of the outline from `from` to `to`, or `None` if it is not a span.
    pub fn span(&self, from: PointId, to: PointId) -> Option<SpanGeometry> {
        let indices = self.span_indices(from, to)?;
        let outline = self.outline();
        let segments: Vec<(PointId, Point, Segment)> = indices
            .iter()
            .map(|&i| {
                let start = outline[i].start;
                let (from, segment) = self.segment(start).expect("an outline segment");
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

    /// True if the outline goes clockwise on the screen (y down): the inside is on the right of
    /// the direction of travel.
    pub fn is_clockwise(&self) -> bool {
        self.path().signed_area() >= 0.0
    }
}

impl crate::Engine {
    /// The seams of the open project, in the order they were made.
    pub fn seams(&self) -> &[Seam] {
        self.project.as_ref().map_or(&[], |p| p.seams.as_slice())
    }

    pub fn seam(&self, id: SeamId) -> Option<&Seam> {
        self.seams().iter().find(|s| s.id == id)
    }

    /// The geometry of a span, or `None` if it is not a span of a piece of the project.
    pub fn span(&self, span: &EdgeSpan) -> Option<SpanGeometry> {
        self.piece(span.piece)?.span(span.from, span.to)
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
    /// True if the difference is more than [`SEAM_TOLERANCE`].
    pub unequal: bool,
}

/// One side of a seam.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeamSideSnapshot {
    pub piece: PieceId,
    pub from: PointId,
    pub to: PointId,
    /// The segments of the side (by start point), in outline order.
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
                Ok(Some("Flip seam"))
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
                    1 => Some("Delete seam"),
                    _ => Some("Delete seams"),
                })
            }
            other => unreachable!("not a seam command: {other:?}"),
        }
    }

    fn add_seam(
        &mut self,
        a: EdgeSpan,
        b: EdgeSpan,
        ids: &mut IdSource,
    ) -> Result<&'static str, CommandError> {
        let (piece_a, indices_a) = self.resolve(&a)?;
        let (piece_b, indices_b) = self.resolve(&b)?;
        // The fold segment is inside the full piece: not an edge (ticket 09).
        if [(piece_a, &indices_a), (piece_b, &indices_b)]
            .iter()
            .any(|(piece, indices)| piece.fold_index().is_some_and(|i| indices.contains(&i)))
        {
            return Err(CommandError::SeamOnFold);
        }
        if a.piece == b.piece && indices_a.iter().any(|i| indices_b.contains(i)) {
            return Err(CommandError::SidesOverlap);
        }
        if let Some(existing) = self
            .seams
            .iter()
            .find(|s| (s.a == a && s.b == b) || (s.a == b && s.b == a))
        {
            return Err(CommandError::AlreadySewn(existing.number));
        }
        let reversed = piece_a.is_clockwise() != piece_b.is_clockwise();
        let seam = Seam {
            id: ids.seam(),
            number: self.next_seam_number(),
            a,
            b,
            reversed,
        };
        self.seams.push(seam);
        Ok("Sew edges")
    }

    /// The piece of a span and the outline indices of its segments.
    fn resolve(&self, span: &EdgeSpan) -> Result<(&Piece, Vec<usize>), CommandError> {
        let piece = self
            .piece(span.piece)
            .ok_or(CommandError::PieceNotFound(span.piece))?;
        for point in [span.from, span.to] {
            if piece.segment_index(point).is_none() {
                return Err(if piece.point(point).is_some() {
                    CommandError::SpanNotValid
                } else {
                    CommandError::PointNotFound(point)
                });
            }
        }
        let indices = piece
            .span_indices(span.from, span.to)
            .ok_or(CommandError::SpanNotValid)?;
        Ok((piece, indices))
    }

    /// The smallest tag number that no seam has.
    pub(crate) fn next_seam_number(&self) -> u32 {
        let used: BTreeSet<u32> = self.seams.iter().map(|s| s.number).collect();
        (1..).find(|n| !used.contains(n)).expect("a free number")
    }

    /// True if both sides of the seam are spans of pieces of the project and do not overlap.
    fn seam_is_valid(&self, seam: &Seam) -> bool {
        match (self.resolve(&seam.a), self.resolve(&seam.b)) {
            (Ok((_, a)), Ok((_, b))) => {
                seam.a.piece != seam.b.piece || a.iter().all(|i| !b.contains(i))
            }
            _ => false,
        }
    }

    /// Removes the seams that lost a piece or an end point (a delete). Returns how many.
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
        }
        Ok(())
    }

    pub(crate) fn seam_snapshots(&self) -> Vec<SeamSnapshot> {
        self.seams
            .iter()
            .filter_map(|seam| {
                let a = self.side_snapshot(&seam.a)?;
                let b = self.side_snapshot(&seam.b)?;
                let difference = (a.length - b.length).abs();
                Some(SeamSnapshot {
                    id: seam.id,
                    number: seam.number,
                    tag: seam.tag(),
                    color: seam.color(),
                    reversed: seam.reversed,
                    difference,
                    unequal: difference > SEAM_TOLERANCE,
                    a,
                    b,
                })
            })
            .collect()
    }

    fn side_snapshot(&self, span: &EdgeSpan) -> Option<SeamSideSnapshot> {
        let piece = self.piece(span.piece)?;
        let geometry = piece.span(span.from, span.to)?;
        Some(SeamSideSnapshot {
            piece: span.piece,
            from: span.from,
            to: span.to,
            segments: geometry.segments.iter().map(|s| s.0).collect(),
            length: geometry.length,
        })
    }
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
        engine.apply(Command::NewProject).unwrap();
        for x in [0.0, 200.0] {
            engine
                .apply(Command::AddPiece {
                    points: vec![p(x, 0.0), p(x + 100.0, 0.0), p(x + 100.0, 50.0), p(x, 50.0)],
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
        EdgeSpan {
            piece: piece_id(engine, piece),
            from,
            to,
        }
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
        let snapshot = apply_and_check_undo(&mut engine, command, "Sew edges");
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
        };
        assert_eq!(seam.color(), 0);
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
                EdgeSpan {
                    piece: PieceId(999),
                    from: left[1],
                    to: left[2],
                },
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
            "The two edges are already sewn together in seam S1."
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
            apply_and_check_undo(&mut engine, Command::FlipSeam { seam: id }, "Flip seam");
        assert!(seams(&snapshot)[0].reversed);
        assert_eq!(engine.seams()[0].b_start(), right[3]);
        engine.apply(Command::FlipSeam { seam: id }).unwrap();
        assert!(!engine.seams()[0].reversed);
        assert_eq!(
            engine.apply(Command::FlipSeam { seam: SeamId(999) }),
            Err(CommandError::SeamNotFound(SeamId(999)))
        );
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
            "Delete seam",
        );
        assert_eq!(seams(&one).len(), 1);
        let none = apply_and_check_undo(
            &mut engine,
            Command::DeleteSeams {
                seams: vec![ids[1]],
            },
            "Delete seam",
        );
        assert_eq!(seams(&none).len(), 0);
        engine.apply(Command::Undo).unwrap();
        engine.apply(Command::Undo).unwrap();
        apply_and_check_undo(
            &mut engine,
            Command::DeleteSeams { seams: ids.clone() },
            "Delete seams",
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
            "Delete point",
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
            "Delete point",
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
            "Delete piece",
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
        assert_eq!(snapshot.undo.as_deref(), Some("Sew edges"));
        engine.apply(Command::BeginGesture).unwrap();
        let id = engine.seams()[0].id;
        engine.apply(Command::FlipSeam { seam: id }).unwrap();
        engine.apply(Command::CancelGesture).unwrap();
        assert!(!engine.seams()[0].reversed, "cancel puts back the seam");
    }

    #[test]
    fn seam_wire_format() {
        let command = Command::AddSeam {
            a: EdgeSpan {
                piece: PieceId(1),
                from: PointId(2),
                to: PointId(3),
            },
            b: EdgeSpan {
                piece: PieceId(6),
                from: PointId(9),
                to: PointId(7),
            },
        };
        let wire = json!({ "type": "addSeam", "a": { "piece": 1, "from": 2, "to": 3 }, "b": { "piece": 6, "from": 9, "to": 7 } });
        for (command, wire) in [
            (command, wire),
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
                "a": { "piece": 1, "from": 3, "to": 4, "segments": [3], "length": 50.0 },
                "b": { "piece": 6, "from": 10, "to": 7, "segments": [10], "length": 50.0 },
                "reversed": false, "difference": 0.0, "unequal": false
            }])
        );
    }
}
