//! The marks of a piece (ticket 08): internal lines, notches and the grainline. Their commands,
//! their snapshots and their hit tests. The data and the rules are in `piece/lines.rs`,
//! `piece/notches.rs` and `piece/grain.rs`.
//!
//! - An internal line is an open path of its own points (straight lines or cubic curves) inside
//!   the outline or on it. Its points and segments take the point and curve edits of ticket 05
//!   (`movePoints`, `convertSegment`, `moveHandle`, `insertPoint`, `deletePoints`,
//!   `setSegmentLength`) with the same gesture and undo rules. `deletePoints` deletes a line that
//!   has fewer than 2 points left; `deleteInternalLines` deletes whole lines.
//! - A notch is on an outline segment at a fraction of its arc length, so it keeps its relative
//!   place when the outline changes.
//! - The grainline is an angle (the warp direction) and where the canvas draws it.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::Engine;
use crate::command::Command;
use crate::error::CommandError;
use crate::geometry::{Point, distance_to_segment};
use crate::id::{IdSource, InternalLineId, NotchId, PieceId, PointId};
use crate::piece::{NOTCH_DEPTH, Piece, Run};
use crate::project::Project;
use crate::snapshot::{PointSnapshot, SegmentSnapshot};

/// One internal line. Its points and segments have the shape of the outline's, so the point and
/// segment inspector shows them too.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InternalLineSnapshot {
    pub id: InternalLineId,
    /// In order along the line.
    pub points: Vec<PointSnapshot>,
    /// Segment i goes from point i to point i + 1.
    pub segments: Vec<SegmentSnapshot>,
    /// The arc length, mm.
    pub length: f64,
    /// Degrees, -180 to 180: positive folds toward the right side of the cloth; 0 is flat.
    pub fold_angle: f64,
}

/// One notch: its segment and fraction (what the file keeps), and where it is.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotchSnapshot {
    pub id: NotchId,
    /// The outline segment, by its start point.
    pub segment: PointId,
    /// The fraction of the segment's arc length from its start point, 0 to 1.
    pub fraction: f64,
    /// The arc length from the segment's start point to the notch, mm.
    pub distance: f64,
    /// The position on the outline, mm.
    pub x: f64,
    pub y: f64,
}

/// The grainline of a piece.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GrainlineSnapshot {
    /// Degrees in (-90, 90]: 0 is along the pattern's y axis, a positive angle turns clockwise on
    /// the screen.
    pub angle: f64,
    /// Where the canvas draws it: its center and its length, mm.
    pub center: Point,
    pub length: f64,
    /// True if it is at the center of the piece (not drawn by the user).
    pub automatic: bool,
}

/// A notch under the pointer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NotchHit {
    pub piece: PieceId,
    pub notch: NotchId,
    /// mm.
    pub distance: f64,
}

/// A dart or a pleat under the pointer (ticket 47).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RunHit {
    pub piece: PieceId,
    pub run: Run,
    /// mm.
    pub distance: f64,
}

/// A position on an outline under the pointer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OutlineHit {
    pub piece: PieceId,
    /// The segment's start point.
    pub segment: PointId,
    /// The fraction of the segment's arc length.
    pub fraction: f64,
    /// mm.
    pub distance: f64,
    /// True if the position is on the mirrored half of a folded piece: the image of the segment
    /// (ticket 36; `segment` and `fraction` are the real segment's).
    pub mirrored: bool,
}

impl Project {
    /// Applies one command of the marks. Returns the label of the undo step, or `None` if the
    /// command changed nothing.
    pub(crate) fn apply_marks(
        &mut self,
        command: Command,
        ids: &mut IdSource,
    ) -> Result<Option<&'static str>, CommandError> {
        match command {
            Command::AddInternalLine { piece, points } => {
                let index = self.index_of(piece)?;
                let line = ids.line();
                let point_ids: Vec<PointId> = points.iter().map(|_| ids.point()).collect();
                self.change(index, |p| {
                    p.add_internal_line(line, &points, &point_ids)
                        .map(|()| true)
                })?;
                Ok(Some("undo.addInternalLine"))
            }
            Command::DeleteInternalLines { lines } => {
                let groups = group(&lines, |id| {
                    self.position(|p| p.internal_line(id).is_some())
                        .ok_or(CommandError::InternalLineNotFound(id))
                })?;
                let mut changed = false;
                for (index, ids) in &groups {
                    changed |= self.change(*index, |p| Ok(p.delete_internal_lines(ids)))?;
                }
                Ok(changed.then_some(plural(
                    &groups,
                    "undo.deleteInternalLine",
                    "undo.deleteInternalLines",
                )))
            }
            Command::SetFoldAngle { lines, angle } => {
                let groups = group(&lines, |id| {
                    self.position(|p| p.internal_line(id).is_some())
                        .ok_or(CommandError::InternalLineNotFound(id))
                })?;
                let mut changed = false;
                for (index, ids) in &groups {
                    changed |= self.change(*index, |p| p.set_fold_angle(ids, angle))?;
                }
                Ok(changed.then_some("undo.changeFoldAngle"))
            }
            Command::AddNotch { segment, fraction } => {
                let index = self
                    .position(|p| p.segment_index(segment).is_some())
                    .ok_or(CommandError::SegmentNotFound(segment))?;
                let id = ids.notch();
                self.change(index, |p| p.add_notch(id, segment, fraction).map(|()| true))?;
                Ok(Some("undo.addNotch"))
            }
            Command::MoveNotch {
                notch,
                segment,
                fraction,
            } => {
                let index = self
                    .position(|p| p.notch(notch).is_some())
                    .ok_or(CommandError::NotchNotFound(notch))?;
                self.change(index, |p| p.move_notch(notch, segment, fraction))
                    .map(|changed| changed.then_some("undo.moveNotch"))
            }
            Command::DeleteNotches { notches } => {
                let groups = group(&notches, |id| {
                    self.position(|p| p.notch(id).is_some())
                        .ok_or(CommandError::NotchNotFound(id))
                })?;
                let mut changed = false;
                for (index, ids) in &groups {
                    changed |= self.change(*index, |p| Ok(p.delete_notches(ids)))?;
                }
                Ok(changed.then_some(plural(&groups, "undo.deleteNotch", "undo.deleteNotches")))
            }
            Command::SetGrainAngle { piece, angle } => {
                let index = self.index_of(piece)?;
                self.change(index, |p| p.set_grain_angle(angle))
                    .map(|changed| changed.then_some("undo.changeGrainAngle"))
            }
            Command::SetGrainline {
                piece,
                angle,
                placement,
            } => {
                let index = self.index_of(piece)?;
                let label = if placement.is_some() {
                    "undo.drawGrainline"
                } else {
                    "undo.centerGrainline"
                };
                self.change(index, |p| p.set_grainline(angle, placement))
                    .map(|changed| changed.then_some(label))
            }
            other => unreachable!("not a command of the marks: {other:?}"),
        }
    }

    /// The index of the first piece for which `test` is true.
    pub(crate) fn position(&self, test: impl Fn(&Piece) -> bool) -> Option<usize> {
        self.pieces.iter().position(|piece| test(piece))
    }
}

/// The IDs by the index of their piece. Fails on the first ID that is not in the project.
pub(crate) fn group<T: Copy + Ord>(
    ids: &[T],
    mut piece_of: impl FnMut(T) -> Result<usize, CommandError>,
) -> Result<BTreeMap<usize, BTreeSet<T>>, CommandError> {
    let mut groups: BTreeMap<usize, BTreeSet<T>> = BTreeMap::new();
    for &id in ids {
        groups.entry(piece_of(id)?).or_default().insert(id);
    }
    Ok(groups)
}

/// `one` if the groups have one ID, else `more`.
pub(crate) fn plural<T>(
    groups: &BTreeMap<usize, BTreeSet<T>>,
    one: &'static str,
    more: &'static str,
) -> &'static str {
    if groups.values().map(BTreeSet::len).sum::<usize>() == 1 {
        one
    } else {
        more
    }
}

impl SegmentSnapshot {
    fn of(piece: &Piece, start: PointId) -> Option<SegmentSnapshot> {
        use crate::edit::SegmentKind;
        use crate::geometry::Segment;
        let (from, segment) = piece.segment(start)?;
        let (kind, ctrl1, ctrl2) = match segment {
            Segment::Line { .. } => (SegmentKind::Line, None, None),
            Segment::Cubic { ctrl1, ctrl2, .. } => (SegmentKind::Cubic, Some(ctrl1), Some(ctrl2)),
        };
        Some(SegmentSnapshot {
            start,
            end: piece.segment_end(start)?,
            kind,
            ctrl1,
            ctrl2,
            length: segment.length(from),
        })
    }
}

pub(crate) fn line_snapshots(piece: &Piece) -> Vec<InternalLineSnapshot> {
    piece
        .internal_lines()
        .iter()
        .map(|line| {
            let points = line
                .points()
                .iter()
                .filter_map(|&id| {
                    let at = piece.point(id)?;
                    Some(PointSnapshot {
                        id,
                        x: at.x,
                        y: at.y,
                    })
                })
                .collect();
            let segments: Vec<SegmentSnapshot> = line.points()[..line.curves().len()]
                .iter()
                .filter_map(|&start| SegmentSnapshot::of(piece, start))
                .collect();
            InternalLineSnapshot {
                id: line.id(),
                points,
                length: segments.iter().map(|s| s.length).sum(),
                segments,
                fold_angle: line.fold_angle(),
            }
        })
        .collect()
}

pub(crate) fn notch_snapshots(piece: &Piece) -> Vec<NotchSnapshot> {
    piece
        .notches()
        .iter()
        .filter_map(|notch| {
            let (at, _) = piece.notch_frame(notch)?;
            let (from, segment) = piece.segment(notch.segment())?;
            Some(NotchSnapshot {
                id: notch.id(),
                segment: notch.segment(),
                fraction: notch.fraction(),
                distance: notch.fraction() * segment.length(from),
                x: at.x,
                y: at.y,
            })
        })
        .collect()
}

pub(crate) fn grainline_snapshot(piece: &Piece) -> GrainlineSnapshot {
    let placement = piece.grainline_placement();
    GrainlineSnapshot {
        angle: piece.grainline().angle(),
        center: placement.center,
        length: placement.length,
        automatic: piece.grainline().placement().is_none(),
    }
}

impl Engine {
    /// The nearest notch within `tolerance` mm of `at`: the distance to its slit (from the
    /// outline [`NOTCH_DEPTH`] mm into the piece). On a tie, the piece on top.
    pub fn notch_at(&self, at: Point, tolerance: f64) -> Option<NotchHit> {
        if !at.is_finite() {
            return None;
        }
        let mut best: Option<NotchHit> = None;
        for piece in self.pieces() {
            // A folded piece: also the mirrored notches, which give their real notch.
            for (notch, on, inward, _) in piece.notch_images() {
                let tip = Point::new(on.x + inward.x * NOTCH_DEPTH, on.y + inward.y * NOTCH_DEPTH);
                let distance = distance_to_segment(at, on, tip);
                if distance <= tolerance && best.is_none_or(|b| distance <= b.distance) {
                    best = Some(NotchHit {
                        piece: piece.id(),
                        notch,
                        distance,
                    });
                }
            }
        }
        best
    }

    /// The nearest dart or pleat within `tolerance` mm of `at` (ticket 47): the distance to a
    /// dart's centre line, or to a pleat's fold lines and direction marks (on a folded piece also
    /// their images, which give the real dart or pleat). On a tie, the piece on top.
    pub fn run_at(&self, at: Point, tolerance: f64) -> Option<RunHit> {
        if !at.is_finite() {
            return None;
        }
        let mut best: Option<RunHit> = None;
        for piece in self.project.iter().flat_map(|project| &project.pieces) {
            let images = crate::darts::cached_run_images(piece);
            let darts = images.darts.iter().map(|dart| {
                let distance = distance_to_segment(at, dart.middle, dart.apex);
                (Run::Dart(dart.dart), distance)
            });
            let pleats = images.pleats.iter().map(|pleat| {
                let lines = pleat.lines.iter().map(|line| (line.from, line.to));
                let distance = lines
                    .chain(pleat.arrows.iter().copied())
                    .map(|(a, b)| distance_to_segment(at, a, b))
                    .fold(f64::INFINITY, f64::min);
                (Run::Pleat(pleat.pleat), distance)
            });
            for (run, distance) in darts.chain(pleats) {
                if distance <= tolerance && best.is_none_or(|b| distance <= b.distance) {
                    best = Some(RunHit {
                        piece: piece.id(),
                        run,
                        distance,
                    });
                }
            }
        }
        best
    }

    /// The nearest position on an outline within `tolerance` mm of `at` (internal lines are not
    /// outlines). On a tie, the piece on top. On a folded piece: the full outline (a position on
    /// the mirrored half gives the real segment and the same fraction), not the fold segment.
    pub fn outline_at(&self, at: Point, tolerance: f64) -> Option<OutlineHit> {
        let flatten = (tolerance * 0.25).clamp(1e-3, 0.5);
        let mut best: Option<OutlineHit> = None;
        for piece in self.pieces() {
            let Some((segment, fraction, distance, mirrored)) =
                piece.nearest_outline_image(at, flatten)
            else {
                continue;
            };
            if distance <= tolerance && best.is_none_or(|b| distance <= b.distance) {
                best = Some(OutlineHit {
                    piece: piece.id(),
                    segment,
                    fraction,
                    distance,
                    mirrored,
                });
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Snapshot;
    use crate::edit::{HandleEnd, SegmentKind};
    use crate::geometry::Segment;
    use crate::piece::{Curve, GrainPlacement};

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn close(a: Point, b: Point, tolerance: f64) -> bool {
        a.distance(b) <= tolerance
    }

    /// An engine with one 200 × 100 mm rectangle: points A(0, 0) B(200, 0) C(200, 100) D(0, 100).
    fn engine() -> (Engine, PieceId, [PointId; 4]) {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        engine
            .apply(Command::AddPiece {
                points: vec![p(0.0, 0.0), p(200.0, 0.0), p(200.0, 100.0), p(0.0, 100.0)],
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

    fn model(engine: &Engine) -> Vec<Piece> {
        engine.pieces().cloned().collect()
    }

    /// Applies the command, then checks undo and redo (the same IDs), and gives the snapshot.
    fn apply_and_check_undo(engine: &mut Engine, command: Command, label: &str) -> Snapshot {
        let before = model(engine);
        let snapshot = engine.apply(command).unwrap();
        assert_eq!(snapshot.undo.as_deref(), Some(label));
        let after = model(engine);
        assert_ne!(before, after, "{label} changed the project");
        engine.apply(Command::Undo).unwrap();
        assert_eq!(model(engine), before);
        let redone = engine.apply(Command::Redo).unwrap();
        assert_eq!(model(engine), after);
        redone
    }

    fn add_line(engine: &mut Engine, piece: PieceId, points: &[Point]) -> InternalLineId {
        engine
            .apply(Command::AddInternalLine {
                piece,
                points: points.to_vec(),
            })
            .unwrap();
        engine
            .piece(piece)
            .unwrap()
            .internal_lines()
            .last()
            .unwrap()
            .id()
    }

    fn line_points(engine: &Engine, piece: PieceId, line: InternalLineId) -> Vec<Point> {
        let piece = engine.piece(piece).unwrap();
        let line = piece.internal_line(line).unwrap();
        line.points()
            .iter()
            .map(|&id| piece.point(id).unwrap())
            .collect()
    }

    fn add_notch(engine: &mut Engine, segment: PointId, fraction: f64) -> NotchId {
        engine
            .apply(Command::AddNotch { segment, fraction })
            .unwrap();
        let piece = engine
            .pieces()
            .find(|p| p.segment_index(segment).is_some())
            .unwrap();
        piece.notches().last().unwrap().id()
    }

    fn notch_position(engine: &Engine, notch: NotchId) -> Point {
        engine
            .pieces()
            .find_map(|piece| piece.notch_frame(piece.notch(notch)?))
            .unwrap()
            .0
    }

    fn notch(engine: &Engine, id: NotchId) -> Notch {
        *engine.pieces().find_map(|piece| piece.notch(id)).unwrap()
    }

    use crate::piece::Notch;

    #[test]
    fn add_an_internal_line_with_undo_and_its_snapshot() {
        let (mut engine, id, _) = engine();
        let snapshot = apply_and_check_undo(
            &mut engine,
            Command::AddInternalLine {
                piece: id,
                points: vec![p(50.0, 20.0), p(100.0, 80.0), p(150.0, 20.0)],
            },
            "undo.addInternalLine",
        );
        let piece_now = piece(&engine, id);
        let line = &piece_now.internal_lines()[0];
        assert_eq!(line.points().len(), 3);
        assert!(line.curves().iter().all(|c| *c == Curve::Line));
        let wire = &snapshot.project.unwrap().pieces[0];
        assert_eq!(wire.point_count, 4, "the outline points only");
        let lines = &wire.internal_lines;
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].points[1].x, 100.0);
        assert_eq!(lines[0].segments.len(), 2);
        assert_eq!(lines[0].segments[0].end, lines[0].points[1].id);
        let expected = 2.0 * 50f64.hypot(60.0);
        assert!((lines[0].length - expected).abs() < 1e-9);
        // New IDs from the one counter: the line, then its points.
        assert!(line.points().iter().all(|p| p.0 > line.id().0));
    }

    #[test]
    fn an_internal_line_needs_two_points_inside_the_outline() {
        let (mut engine, id, _) = engine();
        let before = engine.snapshot();
        for (points, error) in [
            (vec![p(10.0, 10.0)], CommandError::TooFewLinePoints),
            (vec![], CommandError::TooFewLinePoints),
            (
                vec![p(10.0, 10.0), p(10.0, 10.0)],
                CommandError::ZeroLengthSegment,
            ),
            (
                vec![p(10.0, 10.0), p(f64::NAN, 10.0)],
                CommandError::PointNotValid,
            ),
            (
                vec![p(10.0, 10.0), p(250.0, 50.0)],
                CommandError::OutsidePiece,
            ),
            (
                vec![p(-5.0, 10.0), p(50.0, 50.0)],
                CommandError::OutsidePiece,
            ),
        ] {
            assert_eq!(
                engine.apply(Command::AddInternalLine {
                    piece: id,
                    points: points.clone()
                }),
                Err(error),
                "{points:?}"
            );
        }
        assert_eq!(
            engine.apply(Command::AddInternalLine {
                piece: PieceId(99),
                points: vec![p(10.0, 10.0), p(20.0, 20.0)]
            }),
            Err(CommandError::PieceNotFound(PieceId(99)))
        );
        assert_eq!(engine.snapshot(), before, "a refused line changes nothing");
        // On the outline is allowed: a line from edge to edge, and along an edge.
        add_line(&mut engine, id, &[p(0.0, 50.0), p(200.0, 50.0)]);
        add_line(&mut engine, id, &[p(20.0, 0.0), p(80.0, 0.0)]);
        // Within the tolerance of the outline too.
        add_line(&mut engine, id, &[p(-0.05, 30.0), p(100.0, 30.0)]);
    }

    #[test]
    fn an_internal_line_cannot_cross_out_of_a_concave_piece() {
        // A U shape: the gap between its two arms is outside.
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
                    p(40.0, 0.0),
                    p(40.0, 60.0),
                    p(60.0, 60.0),
                    p(60.0, 0.0),
                    p(100.0, 0.0),
                    p(100.0, 100.0),
                    p(0.0, 100.0),
                ],
                name: "Piece".into(),
            })
            .unwrap();
        let id = engine.pieces().next().unwrap().id();
        // From one arm to the other: both ends inside, the middle outside.
        assert_eq!(
            engine.apply(Command::AddInternalLine {
                piece: id,
                points: vec![p(20.0, 30.0), p(80.0, 30.0)]
            }),
            Err(CommandError::OutsidePiece)
        );
        // From corner to corner over the gap: both ends on the outline, all of it outside.
        assert_eq!(
            engine.apply(Command::AddInternalLine {
                piece: id,
                points: vec![p(40.0, 0.0), p(60.0, 0.0)]
            }),
            Err(CommandError::OutsidePiece)
        );
        // Under the gap is inside.
        add_line(&mut engine, id, &[p(20.0, 80.0), p(80.0, 80.0)]);
        // A curve that bulges into the gap is refused.
        let start = engine.piece(id).unwrap().internal_lines()[0].points()[0];
        engine
            .apply(Command::ConvertSegment {
                segment: start,
                kind: SegmentKind::Cubic,
            })
            .unwrap();
        assert_eq!(
            engine.apply(Command::MoveHandle {
                segment: start,
                handle: HandleEnd::Start,
                position: p(40.0, 20.0)
            }),
            Err(CommandError::OutsidePiece)
        );
    }

    #[test]
    fn internal_line_points_take_the_point_and_curve_edits() {
        let (mut engine, id, [a, ..]) = engine();
        let line = add_line(&mut engine, id, &[p(50.0, 50.0), p(150.0, 50.0)]);
        let [s, e] = piece(&engine, id).internal_line(line).unwrap().points()[..] else {
            unreachable!()
        };
        // Move a point: the same command and undo as an outline point.
        apply_and_check_undo(
            &mut engine,
            Command::MovePoints {
                points: vec![e],
                delta: p(10.0, 20.0),
            },
            "undo.movePoint",
        );
        assert_eq!(line_points(&engine, id, line)[1], p(160.0, 70.0));
        // Out of the piece: refused.
        assert_eq!(
            engine.apply(Command::SetPointPosition {
                point: e,
                position: p(260.0, 70.0)
            }),
            Err(CommandError::OutsidePiece)
        );
        // A gesture of moves is one undo step, also when a move in it is refused.
        let before = model(&engine);
        engine.apply(Command::BeginGesture).unwrap();
        for dx in [5.0, 5.0, 500.0, 5.0] {
            let _ = engine.apply(Command::MovePoints {
                points: vec![s],
                delta: p(dx, 0.0),
            });
        }
        let committed = engine.apply(Command::CommitGesture).unwrap();
        assert_eq!(committed.undo.as_deref(), Some("undo.movePoint"));
        assert_eq!(line_points(&engine, id, line)[0], p(65.0, 50.0));
        engine.apply(Command::Undo).unwrap();
        assert_eq!(model(&engine), before);

        // A curve: convert, move a handle, the segment snapshot has it.
        apply_and_check_undo(
            &mut engine,
            Command::ConvertSegment {
                segment: s,
                kind: SegmentKind::Cubic,
            },
            "undo.changeToCurve",
        );
        let snapshot = apply_and_check_undo(
            &mut engine,
            Command::MoveHandle {
                segment: s,
                handle: HandleEnd::Start,
                position: p(80.0, 10.0),
            },
            "undo.moveHandle",
        );
        let segment = &snapshot.project.unwrap().pieces[0].internal_lines[0].segments[0];
        assert_eq!(segment.kind, SegmentKind::Cubic);
        assert_eq!(segment.ctrl1, Some(p(80.0, 10.0)));
        assert!(segment.length > 110.0f64.hypot(20.0));
        // Add a point on it: the shape stays.
        let (from, curve) = piece(&engine, id).segment(s).unwrap();
        apply_and_check_undo(
            &mut engine,
            Command::InsertPoint { segment: s, t: 0.5 },
            "undo.addPoint",
        );
        let points = line_points(&engine, id, line);
        assert_eq!(points.len(), 3);
        assert!(close(points[1], curve.point_at(from, 0.5), 1e-12));
        // A typed length scales the segment about its start point.
        let middle = piece(&engine, id).internal_line(line).unwrap().points()[1];
        apply_and_check_undo(
            &mut engine,
            Command::SetSegmentLength {
                segment: middle,
                length: 20.0,
            },
            "undo.changeLength",
        );
        let (from, second) = piece(&engine, id).segment(middle).unwrap();
        assert!((second.length(from) - 20.0).abs() < 1e-6);
        // The outline is the same all the time.
        assert_eq!(piece(&engine, id).point(a), Some(p(0.0, 0.0)));
    }

    #[test]
    fn delete_internal_line_points_and_lines() {
        let (mut engine, id, [a, ..]) = engine();
        let line = add_line(
            &mut engine,
            id,
            &[p(20.0, 20.0), p(60.0, 80.0), p(100.0, 20.0)],
        );
        let ids = piece(&engine, id)
            .internal_line(line)
            .unwrap()
            .points()
            .to_vec();
        // Delete the middle point: the two segments become one line.
        apply_and_check_undo(
            &mut engine,
            Command::DeletePoints {
                points: vec![ids[1]],
            },
            "undo.deletePoint",
        );
        assert_eq!(
            line_points(&engine, id, line),
            [p(20.0, 20.0), p(100.0, 20.0)]
        );
        assert_eq!(piece(&engine, id).point(ids[1]), None);
        // An end point with an outline point: the line has 1 point left, so it goes; the outline
        // keeps 3 points.
        let snapshot = apply_and_check_undo(
            &mut engine,
            Command::DeletePoints {
                points: vec![ids[2], a],
            },
            "undo.deletePoints",
        );
        let piece_now = piece(&engine, id);
        assert!(piece_now.internal_lines().is_empty());
        assert_eq!(piece_now.point(ids[0]), None, "its last point goes too");
        assert_eq!(snapshot.project.unwrap().pieces[0].point_count, 3);
        engine.apply(Command::Undo).unwrap();

        // Delete whole lines, in one step.
        let other = add_line(&mut engine, id, &[p(150.0, 10.0), p(150.0, 90.0)]);
        apply_and_check_undo(
            &mut engine,
            Command::DeleteInternalLines {
                lines: vec![line, other],
            },
            "undo.deleteInternalLines",
        );
        let piece_now = piece(&engine, id);
        assert!(piece_now.internal_lines().is_empty());
        assert_eq!(piece_now.path_points().count(), 4);
        assert_eq!(
            engine.apply(Command::DeleteInternalLines {
                lines: vec![InternalLineId(999)]
            }),
            Err(CommandError::InternalLineNotFound(InternalLineId(999)))
        );
        engine.apply(Command::Undo).unwrap();
        apply_and_check_undo(
            &mut engine,
            Command::DeleteInternalLines { lines: vec![other] },
            "undo.deleteInternalLine",
        );
    }

    #[test]
    fn an_outline_edit_that_leaves_an_internal_line_outside_is_refused() {
        let (mut engine, id, [_, b, c, _]) = engine();
        add_line(&mut engine, id, &[p(150.0, 50.0), p(190.0, 50.0)]);
        let before = engine.snapshot();
        // B and C to x = 120: the line end at x = 190 is outside.
        assert_eq!(
            engine.apply(Command::MovePoints {
                points: vec![b, c],
                delta: p(-80.0, 0.0)
            }),
            Err(CommandError::OutsidePiece)
        );
        assert_eq!(engine.snapshot(), before);
        // To x = 190 is allowed: the end is on the outline.
        engine
            .apply(Command::MovePoints {
                points: vec![b, c],
                delta: p(-10.0, 0.0),
            })
            .unwrap();
    }

    #[test]
    fn a_notch_keeps_its_relative_place_when_its_segment_changes() {
        let (mut engine, id, [a, b, c, _]) = engine();
        // On A -> B at a quarter: (50, 0).
        let snapshot = apply_and_check_undo(
            &mut engine,
            Command::AddNotch {
                segment: a,
                fraction: 0.25,
            },
            "undo.addNotch",
        );
        let notch_id = piece(&engine, id).notches()[0].id();
        let wire = &snapshot.project.unwrap().pieces[0].notches[0];
        assert_eq!((wire.segment, wire.fraction), (a, 0.25));
        assert_eq!((wire.x, wire.y, wire.distance), (50.0, 0.0, 50.0));
        // The normal points into the piece (down).
        let (_, inward) = piece(&engine, id)
            .notch_frame(&piece(&engine, id).notches()[0])
            .unwrap();
        assert!(close(inward, p(0.0, 1.0), 1e-12));

        // Move the end point B to (400, 0): the notch is a quarter of the way, at (100, 0).
        engine
            .apply(Command::SetPointPosition {
                point: b,
                position: p(400.0, 0.0),
            })
            .unwrap();
        assert!(close(
            notch_position(&engine, notch_id),
            p(100.0, 0.0),
            1e-9
        ));
        // A typed length (scale about A): still a quarter.
        engine
            .apply(Command::SetSegmentLength {
                segment: a,
                length: 200.0,
            })
            .unwrap();
        assert!(close(notch_position(&engine, notch_id), p(50.0, 0.0), 1e-9));
        // Line -> curve: the shape and the notch stay.
        engine
            .apply(Command::ConvertSegment {
                segment: a,
                kind: SegmentKind::Cubic,
            })
            .unwrap();
        assert!(close(notch_position(&engine, notch_id), p(50.0, 0.0), 1e-6));
        // A bent curve: the notch is at a quarter of the arc length.
        engine
            .apply(Command::MoveHandle {
                segment: a,
                handle: HandleEnd::Start,
                position: p(50.0, -60.0),
            })
            .unwrap();
        let (from, curve) = piece(&engine, id).segment(a).unwrap();
        let at = notch_position(&engine, notch_id);
        let (t, _) = curve.nearest(from, at, 1e-4);
        let along = curve.split(from, t).0.length(from);
        assert!((along / curve.length(from) - 0.25).abs() < 1e-4);
        // The notch of another segment does not move when this one changes.
        let other = add_notch(&mut engine, c, 0.5);
        let before = notch_position(&engine, other);
        engine
            .apply(Command::MovePoints {
                points: vec![a],
                delta: p(0.0, 10.0),
            })
            .unwrap();
        assert_eq!(notch_position(&engine, other), before);
    }

    #[test]
    fn a_notch_stays_in_place_when_a_point_is_added_before_or_after_it() {
        let (mut engine, id, [a, b, ..]) = engine();
        let notch_id = add_notch(&mut engine, a, 0.75); // (150, 0)
        // A point at (50, 0), before the notch: the notch goes to the new second segment.
        engine
            .apply(Command::InsertPoint {
                segment: a,
                t: 0.25,
            })
            .unwrap();
        let new = piece(&engine, id).segment_end(a).unwrap();
        let moved = notch(&engine, notch_id);
        assert_eq!(moved.segment(), new);
        assert!((moved.fraction() - 2.0 / 3.0).abs() < 1e-12);
        assert!(close(
            notch_position(&engine, notch_id),
            p(150.0, 0.0),
            1e-9
        ));
        // A point after it, at (180, 0): the notch stays on the first part.
        engine
            .apply(Command::InsertPoint {
                segment: new,
                t: 0.8,
            })
            .unwrap();
        assert_eq!(notch(&engine, notch_id).segment(), new);
        assert!(close(
            notch_position(&engine, notch_id),
            p(150.0, 0.0),
            1e-9
        ));
        // On a curve too: the place on the curve is the same.
        let mut curved = Engine::new();
        curved
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        curved
            .apply(Command::AddPiece {
                points: vec![p(0.0, 0.0), p(200.0, 0.0), p(200.0, 100.0), p(0.0, 100.0)],
                name: "Piece".into(),
            })
            .unwrap();
        let a = curved.pieces().next().unwrap().outline()[0].start;
        curved
            .apply(Command::ConvertSegment {
                segment: a,
                kind: SegmentKind::Cubic,
            })
            .unwrap();
        curved
            .apply(Command::MoveHandle {
                segment: a,
                handle: HandleEnd::End,
                position: p(180.0, -80.0),
            })
            .unwrap();
        let notch_id = add_notch(&mut curved, a, 0.6);
        let before = notch_position(&curved, notch_id);
        curved
            .apply(Command::InsertPoint { segment: a, t: 0.3 })
            .unwrap();
        assert!(close(notch_position(&curved, notch_id), before, 1e-6));
        let _ = b;
    }

    #[test]
    fn a_notch_goes_to_the_nearest_place_when_a_point_of_its_segment_is_deleted() {
        // A pentagon: A(0, 0) B(100, -40) C(200, 0) D(200, 100) E(0, 100). The notch is on B -> C.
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
                    p(100.0, -40.0),
                    p(200.0, 0.0),
                    p(200.0, 100.0),
                    p(0.0, 100.0),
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
        let on_bc = add_notch(&mut engine, b, 0.5); // (150, -20)
        let on_cd = add_notch(&mut engine, c, 0.5); // (200, 50)
        // Delete B: A -> C is one line, and the notch goes to its nearest point, (150, 0).
        let snapshot = apply_and_check_undo(
            &mut engine,
            Command::DeletePoints { points: vec![b] },
            "undo.deletePoint",
        );
        let moved = notch(&engine, on_bc);
        assert_eq!(moved.segment(), a);
        assert!((moved.fraction() - 0.75).abs() < 1e-9);
        assert!(close(notch_position(&engine, on_bc), p(150.0, 0.0), 1e-9));
        assert_eq!(
            snapshot.project.unwrap().pieces[0].notches.len(),
            2,
            "not removed"
        );
        assert_eq!(notch(&engine, on_cd).segment(), c, "the other notch stays");
        assert!(close(notch_position(&engine, on_cd), p(200.0, 50.0), 1e-9));
        // Undo puts it back on B -> C.
        engine.apply(Command::Undo).unwrap();
        assert_eq!(notch(&engine, on_bc).segment(), b);
        // Delete C, the end point of its segment: B -> D, nearest to (150, -20).
        engine
            .apply(Command::DeletePoints { points: vec![c] })
            .unwrap();
        let moved = notch(&engine, on_bc);
        assert_eq!(moved.segment(), b);
        let at = notch_position(&engine, on_bc);
        let d = p(200.0, 100.0);
        let expected = {
            let (from, to) = (p(100.0, -40.0), d);
            let v = p(to.x - from.x, to.y - from.y);
            let t = ((150.0 - from.x) * v.x + (-20.0 - from.y) * v.y) / (v.x * v.x + v.y * v.y);
            from.lerp(to, t)
        };
        assert!(close(at, expected, 1e-9), "{at:?} vs {expected:?}");
        // The notch on C -> D (C deleted) goes to B -> D too.
        assert_eq!(notch(&engine, on_cd).segment(), b);
    }

    #[test]
    fn move_and_delete_notches() {
        let (mut engine, id, [a, b, c, d]) = engine();
        let first = add_notch(&mut engine, a, 0.5);
        let second = add_notch(&mut engine, c, 0.1);
        apply_and_check_undo(
            &mut engine,
            Command::MoveNotch {
                notch: first,
                segment: b,
                fraction: 0.5,
            },
            "undo.moveNotch",
        );
        assert!(close(notch_position(&engine, first), p(200.0, 50.0), 1e-12));
        let revision = engine.revision();
        engine
            .apply(Command::MoveNotch {
                notch: first,
                segment: b,
                fraction: 0.5,
            })
            .unwrap();
        assert_eq!(engine.revision(), revision, "the same place: no step");
        for (fraction, segment, error) in [
            (1.5, b, CommandError::PositionNotValid),
            (-0.1, b, CommandError::PositionNotValid),
            (f64::NAN, b, CommandError::PositionNotValid),
            (
                0.5,
                PointId(999),
                CommandError::SegmentNotFound(PointId(999)),
            ),
        ] {
            assert_eq!(
                engine.apply(Command::MoveNotch {
                    notch: first,
                    segment,
                    fraction
                }),
                Err(error)
            );
        }
        assert_eq!(
            engine.apply(Command::AddNotch {
                segment: d,
                fraction: 2.0
            }),
            Err(CommandError::PositionNotValid)
        );
        // Not on an internal line: notches are on the outline.
        let line = add_line(&mut engine, id, &[p(50.0, 50.0), p(100.0, 50.0)]);
        let start = piece(&engine, id).internal_line(line).unwrap().points()[0];
        assert_eq!(
            engine.apply(Command::AddNotch {
                segment: start,
                fraction: 0.5
            }),
            Err(CommandError::SegmentNotFound(start))
        );
        // Not to another piece.
        engine
            .apply(Command::AddPiece {
                points: vec![p(300.0, 0.0), p(400.0, 0.0), p(350.0, 80.0)],
                name: "Piece".into(),
            })
            .unwrap();
        let other = engine.pieces().nth(1).unwrap().outline()[0].start;
        assert_eq!(
            engine.apply(Command::MoveNotch {
                notch: first,
                segment: other,
                fraction: 0.5
            }),
            Err(CommandError::SegmentNotFound(other))
        );
        apply_and_check_undo(
            &mut engine,
            Command::DeleteNotches {
                notches: vec![first, second],
            },
            "undo.deleteNotches",
        );
        assert!(piece(&engine, id).notches().is_empty());
        assert_eq!(
            engine.apply(Command::DeleteNotches {
                notches: vec![NotchId(5000)]
            }),
            Err(CommandError::NotchNotFound(NotchId(5000)))
        );
    }

    #[test]
    fn the_grainline_angle_and_its_presets() {
        let (mut engine, id, _) = engine();
        // Default: vertical, at the center, 60 % of the height.
        let grain = &engine.snapshot().project.unwrap().pieces[0].grainline;
        assert_eq!(
            *grain,
            GrainlineSnapshot {
                angle: 0.0,
                center: p(100.0, 50.0),
                length: 60.0,
                automatic: true
            }
        );
        assert_eq!(piece(&engine, id).grain_direction(), p(0.0, 1.0));
        // Horizontal: 60 % of the width.
        let snapshot = apply_and_check_undo(
            &mut engine,
            Command::SetGrainAngle {
                piece: id,
                angle: 90.0,
            },
            "undo.changeGrainAngle",
        );
        let grain = &snapshot.project.unwrap().pieces[0].grainline;
        assert_eq!((grain.angle, grain.length), (90.0, 120.0));
        assert!(close(
            piece(&engine, id).grain_direction(),
            p(-1.0, 0.0),
            1e-12
        ));
        assert!(close(
            piece(&engine, id).grainline().weft(),
            p(0.0, 1.0),
            1e-12
        ));
        // Bias 45°: "/" on the screen (y is down): the warp goes down to the left.
        engine
            .apply(Command::SetGrainAngle {
                piece: id,
                angle: 45.0,
            })
            .unwrap();
        let h = std::f64::consts::FRAC_1_SQRT_2;
        let grain = piece(&engine, id).grainline().to_owned();
        assert!(close(grain.warp(), p(-h, h), 1e-12));
        assert!(close(grain.weft(), p(h, h), 1e-12));
        // Angles are kept in (-90, 90]: a grainline has no direction.
        for (typed, kept) in [
            (135.0, -45.0),
            (-90.0, 90.0),
            (180.0, 0.0),
            (270.0, 90.0),
            (-30.0, -30.0),
            (450.5, 90.5 - 180.0),
        ] {
            engine
                .apply(Command::SetGrainAngle {
                    piece: id,
                    angle: typed,
                })
                .unwrap();
            assert!(
                (piece(&engine, id).grainline().angle() - kept).abs() < 1e-9,
                "{typed}"
            );
        }
        for angle in [f64::NAN, f64::INFINITY] {
            assert_eq!(
                engine.apply(Command::SetGrainAngle { piece: id, angle }),
                Err(CommandError::AngleNotValid)
            );
        }
        // The same angle (450.5° is kept as -89.5°): no step.
        let revision = engine.revision();
        engine
            .apply(Command::SetGrainAngle {
                piece: id,
                angle: -89.5,
            })
            .unwrap();
        assert_eq!(engine.revision(), revision);
    }

    #[test]
    fn a_drawn_grainline_has_its_place_and_moves_with_the_piece() {
        let (mut engine, id, ids) = engine();
        let placement = GrainPlacement {
            center: p(40.0, 30.0),
            length: 50.0,
        };
        let snapshot = apply_and_check_undo(
            &mut engine,
            Command::SetGrainline {
                piece: id,
                angle: 30.0,
                placement: Some(placement),
            },
            "undo.drawGrainline",
        );
        let grain = &snapshot.project.unwrap().pieces[0].grainline;
        assert_eq!(
            (grain.angle, grain.center, grain.length, grain.automatic),
            (30.0, p(40.0, 30.0), 50.0, false)
        );
        // The angle field keeps the place.
        engine
            .apply(Command::SetGrainAngle {
                piece: id,
                angle: 0.0,
            })
            .unwrap();
        assert_eq!(piece(&engine, id).grainline_placement(), placement);
        // A move of some points does not move it; a move of the whole outline does.
        engine
            .apply(Command::MovePoints {
                points: vec![ids[1]],
                delta: p(10.0, 0.0),
            })
            .unwrap();
        assert_eq!(
            piece(&engine, id).grainline_placement().center,
            p(40.0, 30.0)
        );
        engine
            .apply(Command::MovePoints {
                points: ids.to_vec(),
                delta: p(5.0, -5.0),
            })
            .unwrap();
        assert_eq!(
            piece(&engine, id).grainline_placement().center,
            p(45.0, 25.0)
        );
        // Center: automatic again.
        apply_and_check_undo(
            &mut engine,
            Command::SetGrainline {
                piece: id,
                angle: 0.0,
                placement: None,
            },
            "undo.centerGrainline",
        );
        assert_eq!(piece(&engine, id).grainline().placement(), None);
        for bad in [
            GrainPlacement {
                center: p(0.0, 0.0),
                length: 0.5,
            },
            GrainPlacement {
                center: p(f64::NAN, 0.0),
                length: 50.0,
            },
            GrainPlacement {
                center: p(0.0, 0.0),
                length: f64::INFINITY,
            },
        ] {
            assert_eq!(
                engine.apply(Command::SetGrainline {
                    piece: id,
                    angle: 0.0,
                    placement: Some(bad)
                }),
                Err(CommandError::GrainlineNotValid)
            );
        }
    }

    #[test]
    fn hit_tests_find_notches_and_outline_positions() {
        let (mut engine, _, [a, b, ..]) = engine();
        let notch_id = add_notch(&mut engine, a, 0.5); // (100, 0), the slit to (100, 6)
        let hit = engine.notch_at(p(101.0, 4.0), 2.0).unwrap();
        assert_eq!(hit.notch, notch_id);
        assert!((hit.distance - 1.0).abs() < 1e-12);
        assert_eq!(engine.notch_at(p(104.0, 4.0), 2.0), None);
        assert_eq!(engine.notch_at(p(f64::NAN, 4.0), 2.0), None);
        let hit = engine.outline_at(p(201.0, 25.0), 2.0).unwrap();
        assert_eq!(hit.segment, b);
        assert!((hit.fraction - 0.25).abs() < 1e-12);
        assert_eq!(
            engine.outline_at(p(100.0, 50.0), 2.0),
            None,
            "inside, far from the outline"
        );
    }

    #[test]
    fn the_select_tool_hit_tests_see_internal_lines() {
        let (mut engine, id, _) = engine();
        let line = add_line(&mut engine, id, &[p(50.0, 50.0), p(150.0, 50.0)]);
        let [s, e] = piece(&engine, id).internal_line(line).unwrap().points()[..] else {
            unreachable!()
        };
        assert_eq!(engine.point_at(p(151.0, 50.0), 2.0).unwrap().point, e);
        let hit = engine.segment_at(p(100.0, 51.0), 2.0).unwrap();
        assert_eq!((hit.segment, hit.t), (s, 0.5));
        let mut rect = crate::geometry::Rect::at(p(40.0, 40.0));
        rect.include(p(60.0, 60.0));
        assert_eq!(engine.points_in(rect), [s]);
        engine
            .apply(Command::ConvertSegment {
                segment: s,
                kind: SegmentKind::Cubic,
            })
            .unwrap();
        let handle = engine.handle_at(p(83.0, 50.0), 2.0, &[s]).unwrap();
        assert_eq!((handle.segment, handle.handle), (s, HandleEnd::Start));
    }

    #[test]
    fn the_api_for_the_mesher_and_the_fabric() {
        let (mut engine, id, _) = engine();
        let line = add_line(
            &mut engine,
            id,
            &[p(20.0, 20.0), p(100.0, 80.0), p(180.0, 20.0)],
        );
        let start = piece(&engine, id).internal_line(line).unwrap().points()[0];
        engine
            .apply(Command::ConvertSegment {
                segment: start,
                kind: SegmentKind::Cubic,
            })
            .unwrap();
        engine
            .apply(Command::MoveHandle {
                segment: start,
                handle: HandleEnd::Start,
                position: p(30.0, 70.0),
            })
            .unwrap();
        let piece_now = piece(&engine, id);
        let polylines = piece_now.internal_polylines(0.1);
        assert_eq!(polylines.len(), 1);
        let polyline = &polylines[0];
        assert_eq!(polyline.first(), Some(&p(20.0, 20.0)));
        assert_eq!(polyline.last(), Some(&p(180.0, 20.0)));
        assert!(polyline.len() > 4, "the curve is flattened");
        assert!(polyline.contains(&p(100.0, 80.0)));
        let (from, curve) = piece_now.segment(start).unwrap();
        for point in &polyline[..polyline.iter().position(|q| *q == p(100.0, 80.0)).unwrap()] {
            let (_, distance) = curve.nearest(from, *point, 1e-4);
            assert!(distance < 1e-3);
        }
        assert!(matches!(
            piece_now.line_path(&piece_now.internal_lines()[0]).segments[0],
            Segment::Cubic { .. }
        ));
        // The grain direction is a unit vector.
        engine
            .apply(Command::SetGrainAngle {
                piece: id,
                angle: 20.0,
            })
            .unwrap();
        let warp = engine.piece(id).unwrap().grain_direction();
        assert!((warp.x.hypot(warp.y) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn seams_and_marks_live_together() {
        use crate::seam::EdgeSpan;
        // The rectangle A B C D, a seam from its top edge (A -> B) to its bottom edge (C -> D), a
        // notch on B -> C and an internal line near the bottom left corner.
        let (mut engine, id, [a, b, c, d]) = engine();
        let span = |from, to| EdgeSpan::new(id, from, to);
        engine
            .apply(Command::AddSeam {
                a: span(a, b),
                b: span(c, d),
            })
            .unwrap();
        let on_bc = add_notch(&mut engine, b, 0.5);
        let line = add_line(&mut engine, id, &[p(20.0, 80.0), p(60.0, 80.0)]);
        // One ID counter for every kind: never the same ID two times.
        let seam = engine.seams()[0].id;
        let line_point = piece(&engine, id).internal_lines()[0].points()[0];
        assert!(seam.0 < on_bc.0 && on_bc.0 < line.0 && line.0 < line_point.0);
        // A seam side ends on outline points only: an internal line point is not one.
        assert_eq!(
            engine.apply(Command::AddSeam {
                a: span(b, c),
                b: span(d, line_point),
            }),
            Err(CommandError::SpanNotValid)
        );
        // The Sew tool sees outline points only; the Select tool sees the internal line too.
        assert_eq!(
            engine.point_at(p(20.5, 80.0), 2.0).unwrap().point,
            line_point
        );
        assert_eq!(engine.outline_point_at(p(20.5, 80.0), 2.0), None);
        assert_eq!(engine.outline_point_at(p(1.0, 99.0), 2.0).unwrap().point, d);
        // An outline edit that puts the internal line outside is refused, also with a seam.
        assert_eq!(
            engine.apply(Command::SetPointPosition {
                point: d,
                position: p(0.0, 50.0),
            }),
            Err(CommandError::OutsidePiece)
        );
        assert_eq!(engine.seams().len(), 1);
        // Delete B, the end of the seam's side A and the start of the notch's segment: in one step
        // the seam goes (ticket 10) and the notch goes to the joined segment A -> C (ticket 08).
        let before = engine.save().unwrap();
        let snapshot = engine
            .apply(Command::DeletePoints { points: vec![b] })
            .unwrap();
        assert_eq!(snapshot.undo.as_deref(), Some("undo.deletePoint"));
        assert!(snapshot.project.as_ref().unwrap().seams.is_empty());
        assert_eq!(notch(&engine, on_bc).segment(), a);
        assert_eq!(snapshot.project.unwrap().pieces[0].internal_lines.len(), 1);
        // Undo puts back the seam and the notch on B -> C.
        engine.apply(Command::Undo).unwrap();
        assert_eq!(engine.seams().len(), 1);
        assert_eq!(notch(&engine, on_bc).segment(), b);
        assert_eq!(engine.save().unwrap(), before);
        // The file keeps both (version 3).
        let mut copy = Engine::new();
        copy.load(&before).unwrap();
        assert_eq!(copy.seams(), engine.seams());
        assert_eq!(model(&copy), model(&engine));
    }

    /// v2 ticket 23: the fold angle of internal lines, one undo step for all of them.
    #[test]
    fn a_fold_angle_is_set_on_lines_in_one_undo_step() {
        let (mut engine, id, _) = engine();
        let first = add_line(&mut engine, id, &[p(20.0, 20.0), p(180.0, 20.0)]);
        let second = add_line(&mut engine, id, &[p(20.0, 60.0), p(180.0, 60.0)]);
        let set = |lines: &[InternalLineId], angle: f64| Command::SetFoldAngle {
            lines: lines.to_vec(),
            angle,
        };
        let snapshot = apply_and_check_undo(
            &mut engine,
            set(&[first, second], -90.0),
            "undo.changeFoldAngle",
        );
        let lines = &snapshot.project.as_ref().unwrap().pieces[0].internal_lines;
        assert_eq!(
            lines.iter().map(|l| l.fold_angle).collect::<Vec<_>>(),
            [-90.0, -90.0]
        );
        // The same angle again changes nothing.
        let revision = engine.revision();
        engine.apply(set(&[first], -90.0)).unwrap();
        assert_eq!(engine.revision(), revision);
        // From -180 to 180 degrees only; a refused command changes nothing.
        for angle in [180.5, -181.0, f64::NAN, f64::INFINITY] {
            assert_eq!(
                engine.apply(set(&[first], angle)).unwrap_err(),
                CommandError::AngleNotValid
            );
        }
        assert_eq!(engine.revision(), revision);
        assert_eq!(
            engine.apply(set(&[InternalLineId(999)], 45.0)).unwrap_err(),
            CommandError::InternalLineNotFound(InternalLineId(999))
        );
        // A copy of the piece keeps the angle.
        let mut ids = engine.ids.clone();
        let (copy, _) = piece(&engine, id).copy_with_new_ids(&mut ids);
        assert_eq!(
            copy.internal_lines()
                .iter()
                .map(|l| l.fold_angle())
                .collect::<Vec<_>>(),
            [-90.0, -90.0]
        );
    }
}
