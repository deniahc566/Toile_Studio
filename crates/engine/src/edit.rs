//! The point and curve edits of a project (ticket 05): move points, put a point at a position,
//! change a segment between a line and a curve, move a handle, add a point on a segment, delete
//! points and give a segment a length.
//!
//! A point ID is unique in the project (one ID counter for all pieces), so a command names a point
//! without its piece; a segment is named by its start point. Each edit is checked with
//! [`Piece::check`](crate::piece::Piece) after the change. A drag sends many edits between
//! `BeginGesture` and `CommitGesture`; they are one undo step (see `gesture.rs`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::command::Command;
use crate::error::CommandError;
use crate::geometry::Point;
use crate::id::{IdSource, PointId};
use crate::piece::{Piece, SegmentAt};
use crate::project::Project;

/// The kind of an outline segment. Wire format: `"line"` or `"cubic"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SegmentKind {
    Line,
    /// A cubic Bézier curve.
    Cubic,
}

/// One of the two handles of a curve: the handle of its start point (`ctrl1`) or of its end point
/// (`ctrl2`). Wire format: `"start"` or `"end"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HandleEnd {
    Start,
    End,
}

impl Project {
    /// Applies one point or curve edit. Returns the label of the undo step, or `None` if the
    /// command changed nothing.
    pub(crate) fn apply_edit(
        &mut self,
        command: Command,
        ids: &mut IdSource,
    ) -> Result<Option<&'static str>, CommandError> {
        match command {
            Command::MovePoints { points, delta } => self.move_points(&points, delta),
            Command::SetPointPosition { point, position } => {
                let index = self.piece_with_point(point)?;
                self.change(index, |piece| Ok(piece.set_point(point, position)))
                    .map(|changed| changed.then_some("undo.movePoint"))
            }
            Command::ConvertSegment { segment, kind } => {
                let (index, at) = self.piece_with_segment(segment)?;
                let label = match kind {
                    SegmentKind::Line => "undo.changeToLine",
                    SegmentKind::Cubic => "undo.changeToCurve",
                };
                self.change(index, |piece| {
                    let changed = piece.convert(at, kind);
                    if changed && kind == SegmentKind::Line {
                        piece.clear_bend(segment);
                    }
                    Ok(changed)
                })
                .map(|changed| changed.then_some(label))
            }
            Command::MoveHandle {
                segment,
                handle,
                position,
            } => {
                let (index, at) = self.piece_with_segment(segment)?;
                self.change(index, |piece| piece.set_handle(at, handle, position))
                    .map(|changed| changed.then_some("undo.moveHandle"))
            }
            Command::InsertPoint { segment, t } => {
                let (index, at) = self.piece_with_segment(segment)?;
                let id = ids.point();
                self.change(index, |piece| piece.insert_point(at, t, id).map(|()| true))
                    .map(|_| Some("undo.addPoint"))
            }
            Command::DeletePoints { points } => self.delete_points(&points),
            Command::SetSegmentLength { segment, length } => {
                let (index, at) = self.piece_with_segment(segment)?;
                self.change(index, |piece| piece.set_segment_length(at, length))
                    .map(|changed| changed.then_some("undo.changeLength"))
            }
            other => unreachable!("not a point or curve edit: {other:?}"),
        }
    }

    /// The index of the piece that has the point.
    fn piece_with_point(&self, id: PointId) -> Result<usize, CommandError> {
        self.pieces
            .iter()
            .position(|piece| piece.point(id).is_some())
            .ok_or(CommandError::PointNotFound(id))
    }

    /// The index of the piece that has the segment, and where the segment is in it (its outline
    /// or an internal line).
    fn piece_with_segment(&self, id: PointId) -> Result<(usize, SegmentAt), CommandError> {
        self.pieces
            .iter()
            .enumerate()
            .find_map(|(i, piece)| piece.locate_segment(id).map(|at| (i, at)))
            .ok_or(CommandError::SegmentNotFound(id))
    }

    /// Changes the piece at `index` with `edit`, then checks it. True if the piece changed.
    pub(crate) fn change(
        &mut self,
        index: usize,
        edit: impl FnOnce(&mut Piece) -> Result<bool, CommandError>,
    ) -> Result<bool, CommandError> {
        let piece = Arc::make_mut(&mut self.pieces[index]);
        let fold = piece.fold_ends();
        let changed = edit(piece)?;
        if changed {
            // An edit that breaks the fold segment clears the fold (ticket 09, piece/fold.rs), one
            // that takes the points of a dart or a pleat out of order removes it (ticket 47).
            piece.settle_fold(fold);
            piece.settle_runs();
            piece.check()?;
        }
        Ok(changed)
    }

    /// The points by piece index. Fails on the first point that is not in the project.
    fn group_points(
        &self,
        points: &[PointId],
    ) -> Result<BTreeMap<usize, BTreeSet<PointId>>, CommandError> {
        let mut groups: BTreeMap<usize, BTreeSet<PointId>> = BTreeMap::new();
        for &id in points {
            groups
                .entry(self.piece_with_point(id)?)
                .or_default()
                .insert(id);
        }
        Ok(groups)
    }

    fn move_points(
        &mut self,
        points: &[PointId],
        delta: Point,
    ) -> Result<Option<&'static str>, CommandError> {
        let groups = self.group_points(points)?;
        if !delta.is_finite() {
            return Err(CommandError::PointNotValid);
        }
        let mut changed = false;
        for (index, ids) in &groups {
            changed |= self.change(*index, |piece| Ok(piece.translate_points(ids, delta)))?;
        }
        let count: usize = groups.values().map(BTreeSet::len).sum();
        Ok(changed.then_some(if count == 1 {
            "undo.movePoint"
        } else {
            "undo.movePoints"
        }))
    }

    fn delete_points(&mut self, points: &[PointId]) -> Result<Option<&'static str>, CommandError> {
        let groups = self.group_points(points)?;
        let mut changed = false;
        for (index, ids) in &groups {
            changed |= self.change(*index, |piece| piece.delete_points(ids))?;
        }
        let count: usize = groups.values().map(BTreeSet::len).sum();
        Ok(changed.then_some(if count == 1 {
            "undo.deletePoint"
        } else {
            "undo.deletePoints"
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Segment;
    use crate::piece::Curve;
    use crate::{Engine, PieceId, Snapshot};

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    /// An engine with one 100 × 50 mm rectangle: points A(0, 0) B(100, 0) C(100, 50) D(0, 50).
    fn engine() -> (Engine, PieceId, [PointId; 4]) {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        engine
            .apply(Command::AddPiece {
                points: vec![p(0.0, 0.0), p(100.0, 0.0), p(100.0, 50.0), p(0.0, 50.0)],
                name: "Piece".into(),
            })
            .unwrap();
        let piece = engine.pieces().next().unwrap();
        let id = piece.id();
        let ids: Vec<PointId> = piece.outline().iter().map(|s| s.start).collect();
        (engine, id, [ids[0], ids[1], ids[2], ids[3]])
    }

    fn piece(engine: &Engine, id: PieceId) -> Piece {
        engine.piece(id).unwrap().clone()
    }

    fn position(engine: &Engine, id: PointId) -> Point {
        engine.pieces().find_map(|piece| piece.point(id)).unwrap()
    }

    /// Applies the command, then checks undo and redo: undo gives `before` back, redo the state
    /// after the command, with the same IDs.
    fn apply_and_check_undo(engine: &mut Engine, command: Command, label: &str) -> Snapshot {
        let before: Vec<Piece> = engine.pieces().cloned().collect();
        let snapshot = engine.apply(command).unwrap();
        assert_eq!(snapshot.undo.as_deref(), Some(label));
        let after: Vec<Piece> = engine.pieces().cloned().collect();
        assert_ne!(before, after, "{label} changed the project");
        engine.apply(Command::Undo).unwrap();
        assert_eq!(engine.pieces().cloned().collect::<Vec<_>>(), before);
        let redone = engine.apply(Command::Redo).unwrap();
        assert_eq!(engine.pieces().cloned().collect::<Vec<_>>(), after);
        redone
    }

    fn cubic(piece: &Piece, start: PointId) -> (Point, Segment) {
        let (from, segment) = piece.segment(start).unwrap();
        assert!(matches!(segment, Segment::Cubic { .. }), "{segment:?}");
        (from, segment)
    }

    #[test]
    fn move_points_moves_many_points_in_one_step() {
        let (mut engine, id, [a, b, c, _]) = engine();
        let snapshot = apply_and_check_undo(
            &mut engine,
            Command::MovePoints {
                points: vec![b, c, b],
                delta: p(10.0, -5.0),
            },
            "undo.movePoints",
        );
        assert_eq!(position(&engine, b), p(110.0, -5.0));
        assert_eq!(position(&engine, c), p(110.0, 45.0));
        assert_eq!(position(&engine, a), p(0.0, 0.0));
        let piece = &snapshot.project.unwrap().pieces[0];
        assert_eq!(piece.width, 110.0);
        assert_eq!(piece.points[1].x, 110.0);
        // One point: "Move point". Zero delta or no points: no step.
        engine
            .apply(Command::MovePoints {
                points: vec![a],
                delta: p(-1.0, 0.0),
            })
            .unwrap();
        assert_eq!(engine.snapshot().undo.as_deref(), Some("undo.movePoint"));
        let revision = engine.revision();
        for points in [vec![a], vec![]] {
            engine
                .apply(Command::MovePoints {
                    points,
                    delta: p(0.0, 0.0),
                })
                .unwrap();
        }
        assert_eq!(engine.revision(), revision);
        assert_eq!(piece_ids(&engine), vec![id]);
    }

    fn piece_ids(engine: &Engine) -> Vec<PieceId> {
        engine.pieces().map(Piece::id).collect()
    }

    #[test]
    fn move_points_across_pieces_and_refusals() {
        let (mut engine, _, [a, ..]) = engine();
        engine
            .apply(Command::AddPiece {
                points: vec![p(200.0, 0.0), p(300.0, 0.0), p(250.0, 50.0)],
                name: "Piece".into(),
            })
            .unwrap();
        let other = engine.pieces().nth(1).unwrap().outline()[0].start;
        engine
            .apply(Command::MovePoints {
                points: vec![a, other],
                delta: p(0.0, 10.0),
            })
            .unwrap();
        assert_eq!(position(&engine, a), p(0.0, 10.0));
        assert_eq!(position(&engine, other), p(200.0, 10.0));
        let before = engine.snapshot();
        assert_eq!(
            engine.apply(Command::MovePoints {
                points: vec![a, PointId(999)],
                delta: p(1.0, 0.0)
            }),
            Err(CommandError::PointNotFound(PointId(999)))
        );
        assert_eq!(
            engine.apply(Command::MovePoints {
                points: vec![a],
                delta: p(f64::NAN, 0.0)
            }),
            Err(CommandError::PointNotValid)
        );
        assert_eq!(
            engine.snapshot(),
            before,
            "a refused command changes nothing"
        );
    }

    #[test]
    fn a_move_that_breaks_the_piece_is_refused() {
        let (mut engine, _, [a, b, c, d]) = engine();
        let before = engine.snapshot();
        // B onto A: a segment without length.
        assert_eq!(
            engine.apply(Command::SetPointPosition {
                point: b,
                position: p(0.0, 0.0)
            }),
            Err(CommandError::ZeroLengthSegment)
        );
        // All points on one line: no area.
        assert_eq!(
            engine.apply(Command::MovePoints {
                points: vec![c, d],
                delta: p(-25.0, -50.0)
            }),
            Err(CommandError::NoArea)
        );
        assert_eq!(
            engine.apply(Command::SetPointPosition {
                point: a,
                position: p(1e9, 0.0)
            }),
            Err(CommandError::PointNotValid)
        );
        assert_eq!(engine.snapshot(), before);
        // Across the piece is allowed: the outline now crosses itself.
        engine
            .apply(Command::SetPointPosition {
                point: a,
                position: p(150.0, 10.0),
            })
            .unwrap();
    }

    #[test]
    fn set_point_position_and_its_undo() {
        let (mut engine, _, [_, b, ..]) = engine();
        apply_and_check_undo(
            &mut engine,
            Command::SetPointPosition {
                point: b,
                position: p(120.5, -3.25),
            },
            "undo.movePoint",
        );
        assert_eq!(position(&engine, b), p(120.5, -3.25));
        let revision = engine.revision();
        engine
            .apply(Command::SetPointPosition {
                point: b,
                position: p(120.5, -3.25),
            })
            .unwrap();
        assert_eq!(engine.revision(), revision, "the same position: no step");
    }

    #[test]
    fn convert_segment_to_a_curve_and_back() {
        let (mut engine, id, [a, b, ..]) = engine();
        let snapshot = apply_and_check_undo(
            &mut engine,
            Command::ConvertSegment {
                segment: a,
                kind: SegmentKind::Cubic,
            },
            "undo.changeToCurve",
        );
        let (from, segment) = cubic(&piece(&engine, id), a);
        assert_eq!(from, p(0.0, 0.0));
        let Segment::Cubic { ctrl1, ctrl2, to } = segment else {
            unreachable!()
        };
        assert!(ctrl1.distance(p(100.0 / 3.0, 0.0)) < 1e-12);
        assert!(ctrl2.distance(p(200.0 / 3.0, 0.0)) < 1e-12);
        assert_eq!(to, p(100.0, 0.0));
        // The shape and the length do not change yet.
        let seg = &snapshot.project.as_ref().unwrap().pieces[0].segments[0];
        assert_eq!(seg.kind, SegmentKind::Cubic);
        assert!((seg.length - 100.0).abs() < 1e-9);
        assert_eq!(seg.start, a);
        assert_eq!(seg.end, b);
        // Already a curve: no step.
        let revision = engine.revision();
        engine
            .apply(Command::ConvertSegment {
                segment: a,
                kind: SegmentKind::Cubic,
            })
            .unwrap();
        assert_eq!(engine.revision(), revision);
        apply_and_check_undo(
            &mut engine,
            Command::ConvertSegment {
                segment: a,
                kind: SegmentKind::Line,
            },
            "undo.changeToLine",
        );
        assert_eq!(piece(&engine, id).outline()[0].curve, Curve::Line);
        assert_eq!(
            engine.apply(Command::ConvertSegment {
                segment: PointId(77),
                kind: SegmentKind::Line
            }),
            Err(CommandError::SegmentNotFound(PointId(77)))
        );
    }

    #[test]
    fn move_handle_bends_the_curve_and_its_handles_follow_the_points() {
        let (mut engine, id, [a, b, ..]) = engine();
        assert_eq!(
            engine.apply(Command::MoveHandle {
                segment: a,
                handle: HandleEnd::Start,
                position: p(30.0, -40.0)
            }),
            Err(CommandError::NotACurve)
        );
        engine
            .apply(Command::ConvertSegment {
                segment: a,
                kind: SegmentKind::Cubic,
            })
            .unwrap();
        let area_before = piece(&engine, id).path().signed_area();
        apply_and_check_undo(
            &mut engine,
            Command::MoveHandle {
                segment: a,
                handle: HandleEnd::Start,
                position: p(30.0, -40.0),
            },
            "undo.moveHandle",
        );
        engine
            .apply(Command::MoveHandle {
                segment: a,
                handle: HandleEnd::End,
                position: p(70.0, -40.0),
            })
            .unwrap();
        let piece_now = piece(&engine, id);
        let (_, segment) = cubic(&piece_now, a);
        assert_eq!(
            segment,
            Segment::Cubic {
                ctrl1: p(30.0, -40.0),
                ctrl2: p(70.0, -40.0),
                to: p(100.0, 0.0)
            }
        );
        assert!(
            piece_now.path().signed_area() > area_before,
            "the curve bulges out"
        );
        // Moving B moves its handle with it.
        engine
            .apply(Command::MovePoints {
                points: vec![b],
                delta: p(10.0, 5.0),
            })
            .unwrap();
        let (_, segment) = cubic(&piece(&engine, id), a);
        assert_eq!(
            segment,
            Segment::Cubic {
                ctrl1: p(30.0, -40.0),
                ctrl2: p(80.0, -35.0),
                to: p(110.0, 5.0)
            }
        );
    }

    #[test]
    fn insert_point_on_a_line() {
        let (mut engine, id, [a, b, ..]) = engine();
        let snapshot = apply_and_check_undo(
            &mut engine,
            Command::InsertPoint {
                segment: a,
                t: 0.25,
            },
            "undo.addPoint",
        );
        let piece = piece(&engine, id);
        assert_eq!(piece.outline().len(), 5);
        let new = piece.outline()[1].start;
        assert!(new.0 > b.0, "a new ID");
        assert_eq!(piece.point(new), Some(p(25.0, 0.0)));
        assert_eq!(piece.segment_end(a), Some(new));
        assert_eq!(piece.segment_end(new), Some(b));
        assert_eq!(snapshot.project.unwrap().pieces[0].point_count, 5);
        for t in [0.0, 1.0, f64::NAN, -0.5] {
            assert_eq!(
                engine.apply(Command::InsertPoint { segment: a, t }),
                Err(CommandError::PositionNotValid)
            );
        }
        // Too near the end point: a segment shorter than the minimum.
        assert_eq!(
            engine.apply(Command::InsertPoint {
                segment: a,
                t: 1e-6
            }),
            Err(CommandError::ZeroLengthSegment)
        );
    }

    #[test]
    fn insert_point_on_a_curve_keeps_its_shape() {
        let (mut engine, id, [a, b, ..]) = engine();
        engine
            .apply(Command::ConvertSegment {
                segment: a,
                kind: SegmentKind::Cubic,
            })
            .unwrap();
        engine
            .apply(Command::MoveHandle {
                segment: a,
                handle: HandleEnd::Start,
                position: p(10.0, -60.0),
            })
            .unwrap();
        engine
            .apply(Command::MoveHandle {
                segment: a,
                handle: HandleEnd::End,
                position: p(130.0, 30.0),
            })
            .unwrap();
        let (from, original) = cubic(&piece(&engine, id), a);
        let length = original.length(from);
        let t = 0.37;
        engine
            .apply(Command::InsertPoint { segment: a, t })
            .unwrap();
        let piece = piece(&engine, id);
        let new = piece.segment_end(a).unwrap();
        assert_eq!(piece.segment_end(new), Some(b));
        let (_, first) = cubic(&piece, a);
        let (middle, second) = cubic(&piece, new);
        assert!(middle.distance(original.point_at(from, t)) < 1e-12);
        // Sampled points of the two halves are on the old curve.
        for i in 0..=50 {
            let u = i as f64 / 50.0;
            let on_first = first.point_at(from, u);
            let on_second = second.point_at(middle, u);
            assert!(on_first.distance(original.point_at(from, t * u)) < 1e-9);
            assert!(on_second.distance(original.point_at(from, t + (1.0 - t) * u)) < 1e-9);
        }
        let halves = first.length(from) + second.length(middle);
        assert!((halves - length).abs() < 1e-6, "{halves} vs {length}");
    }

    #[test]
    fn delete_points_keeps_the_piece_closed() {
        let (mut engine, id, [a, b, c, d]) = engine();
        engine
            .apply(Command::InsertPoint { segment: a, t: 0.5 })
            .unwrap();
        let e = piece(&engine, id).segment_end(a).unwrap();
        apply_and_check_undo(
            &mut engine,
            Command::DeletePoints { points: vec![e] },
            "undo.deletePoint",
        );
        let piece_now = piece(&engine, id);
        assert_eq!(piece_now.outline().len(), 4);
        assert_eq!(piece_now.segment_end(a), Some(b));
        assert_eq!(piece_now.point(e), None);
        // A, B, C, D -> delete A and B: 2 points left, refused.
        let before = engine.snapshot();
        assert_eq!(
            engine.apply(Command::DeletePoints { points: vec![a, b] }),
            Err(CommandError::TooFewPointsLeft)
        );
        assert_eq!(engine.snapshot(), before);
        // Delete the first point: the outline is B, C, D, closed.
        apply_and_check_undo(
            &mut engine,
            Command::DeletePoints { points: vec![a] },
            "undo.deletePoint",
        );
        let piece_now = piece(&engine, id);
        let starts: Vec<PointId> = piece_now.outline().iter().map(|s| s.start).collect();
        assert_eq!(starts, [b, c, d]);
        assert_eq!(piece_now.segment_end(d), Some(b));
        assert_eq!(piece_now.path().signed_area(), 2500.0);
        // 3 points left: no more deletes.
        assert_eq!(
            engine.apply(Command::DeletePoints { points: vec![c] }),
            Err(CommandError::TooFewPointsLeft)
        );
        assert_eq!(
            engine.apply(Command::DeletePoints {
                points: vec![PointId(500)]
            }),
            Err(CommandError::PointNotFound(PointId(500)))
        );
        // Nothing to delete: no step.
        let revision = engine.revision();
        engine
            .apply(Command::DeletePoints { points: vec![] })
            .unwrap();
        assert_eq!(engine.revision(), revision);
    }

    #[test]
    fn delete_points_merges_curves_and_refuses_a_piece_without_area() {
        // A pentagon: A(0,0) B(50,-20) C(100,0) D(100,50) E(0,50). Delete B between A -> B (a
        // curve) and B -> C (a line).
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        engine
            .apply(Command::AddPiece {
                points: vec![
                    p(0.0, 0.0),
                    p(50.0, -20.0),
                    p(100.0, 0.0),
                    p(100.0, 50.0),
                    p(0.0, 50.0),
                ],
                name: "Piece".into(),
            })
            .unwrap();
        let id = engine.pieces().next().unwrap().id();
        let ids: Vec<PointId> = piece(&engine, id)
            .outline()
            .iter()
            .map(|s| s.start)
            .collect();
        let (a, b, c) = (ids[0], ids[1], ids[2]);
        engine
            .apply(Command::ConvertSegment {
                segment: a,
                kind: SegmentKind::Cubic,
            })
            .unwrap();
        engine
            .apply(Command::MoveHandle {
                segment: a,
                handle: HandleEnd::Start,
                position: p(5.0, -30.0),
            })
            .unwrap();
        engine
            .apply(Command::DeletePoints { points: vec![b] })
            .unwrap();
        let (_, segment) = cubic(&piece(&engine, id), a);
        let Segment::Cubic { ctrl1, ctrl2, to } = segment else {
            unreachable!()
        };
        // The first handle stays; the line side gets a handle at 1/3 of the new chord.
        assert_eq!((ctrl1, to), (p(5.0, -30.0), p(100.0, 0.0)));
        assert!(ctrl2.distance(p(200.0 / 3.0, 0.0)) < 1e-12, "{ctrl2:?}");
        assert_eq!(piece(&engine, id).segment_end(a), Some(c));
        // Two lines merge into a line.
        let d = ids[3];
        engine
            .apply(Command::DeletePoints { points: vec![d] })
            .unwrap();
        assert_eq!(
            piece(&engine, id).segment(c).unwrap().1,
            Segment::Line { to: p(0.0, 50.0) }
        );
        // A triangle A, C, E stays; a piece with no area is refused.
        let mut flat = Engine::new();
        flat.apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
        flat.apply(Command::AddPiece {
            points: vec![p(0.0, 0.0), p(10.0, 10.0), p(20.0, 0.0), p(10.0, 0.0)],
            name: "Piece".into(),
        })
        .unwrap();
        let flat_piece = flat.pieces().next().unwrap();
        let top = flat_piece
            .outline()
            .iter()
            .map(|s| s.start)
            .find(|&id| flat_piece.point(id) == Some(p(10.0, 10.0)))
            .unwrap();
        assert_eq!(
            flat.apply(Command::DeletePoints { points: vec![top] }),
            Err(CommandError::NoArea)
        );
    }

    #[test]
    fn set_segment_length_moves_the_end_point_along_the_segment() {
        let (mut engine, id, [a, b, c, _]) = engine();
        let snapshot = apply_and_check_undo(
            &mut engine,
            Command::SetSegmentLength {
                segment: a,
                length: 120.0,
            },
            "undo.changeLength",
        );
        assert_eq!(position(&engine, b), p(120.0, 0.0));
        assert_eq!(
            snapshot.project.unwrap().pieces[0].segments[0].length,
            120.0
        );
        // A slanted segment: B (120, 0) -> C (100, 50). C moves towards B, on the same line.
        engine
            .apply(Command::SetSegmentLength {
                segment: b,
                length: 25.0,
            })
            .unwrap();
        let moved = position(&engine, c);
        let along = 25.0 / 2900f64.sqrt();
        assert!(moved.distance(p(120.0 - 20.0 * along, 50.0 * along)) < 1e-12);
        let (from, segment) = piece(&engine, id).segment(b).unwrap();
        assert!((segment.length(from) - 25.0).abs() < 1e-12);
        for length in [0.0, -5.0, f64::NAN, f64::INFINITY] {
            assert_eq!(
                engine.apply(Command::SetSegmentLength { segment: a, length }),
                Err(CommandError::LengthNotValid)
            );
        }
        // The same length: no step.
        let revision = engine.revision();
        engine
            .apply(Command::SetSegmentLength {
                segment: a,
                length: 120.0,
            })
            .unwrap();
        assert_eq!(engine.revision(), revision);
    }

    #[test]
    fn set_segment_length_of_a_curve_scales_it_about_its_start() {
        let (mut engine, id, [a, b, ..]) = engine();
        engine
            .apply(Command::ConvertSegment {
                segment: a,
                kind: SegmentKind::Cubic,
            })
            .unwrap();
        engine
            .apply(Command::MoveHandle {
                segment: a,
                handle: HandleEnd::Start,
                position: p(20.0, -50.0),
            })
            .unwrap();
        let (from, before) = cubic(&piece(&engine, id), a);
        let target = 1.5 * before.length(from);
        engine
            .apply(Command::SetSegmentLength {
                segment: a,
                length: target,
            })
            .unwrap();
        let (from, after) = cubic(&piece(&engine, id), a);
        assert!((after.length(from) - target).abs() < 1e-6);
        // The end point moved along the chord, and the shape is the same at 1.5 times the size.
        assert!(position(&engine, b).distance(p(150.0, 0.0)) < 1e-9);
        for i in 0..=10 {
            let t = i as f64 / 10.0;
            let scaled = before.point_at(from, t);
            assert!(
                after
                    .point_at(from, t)
                    .distance(p(scaled.x * 1.5, scaled.y * 1.5))
                    < 1e-9
            );
        }
    }

    #[test]
    fn edits_keep_point_ids_and_never_give_an_id_twice() {
        let (mut engine, id, [a, b, c, d]) = engine();
        engine
            .apply(Command::InsertPoint { segment: a, t: 0.5 })
            .unwrap();
        let first = piece(&engine, id).segment_end(a).unwrap();
        engine.apply(Command::Undo).unwrap();
        engine
            .apply(Command::InsertPoint { segment: a, t: 0.5 })
            .unwrap();
        let second = piece(&engine, id).segment_end(a).unwrap();
        assert_ne!(first, second, "undo does not free an ID");
        engine
            .apply(Command::MovePoints {
                points: vec![b, c],
                delta: p(5.0, 5.0),
            })
            .unwrap();
        let starts: Vec<PointId> = piece(&engine, id)
            .outline()
            .iter()
            .map(|s| s.start)
            .collect();
        assert_eq!(starts, [a, second, b, c, d]);
    }
}
