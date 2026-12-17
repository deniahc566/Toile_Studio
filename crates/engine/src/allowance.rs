//! The seam allowance commands (ticket 07): the width of pieces ([`Command::SetAllowance`]) and of
//! single outline segments ([`Command::SetSegmentAllowance`]), each one undo step. The data is in
//! `piece/allowance.rs`, the cutting line in `offset.rs`. The canvas draws the cutting line
//! (`toile-web`, `pattern_allowance.rs`); the snapshot says what the inspector shows, and why a
//! piece has no cutting line.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Weak};

use serde::Serialize;

use crate::Engine;
use crate::command::Command;
use crate::error::CommandError;
use crate::geometry::Point;
use crate::id::{PieceId, PointId};
use crate::offset::AllowanceError;
use crate::piece::Piece;
use crate::project::Project;

/// The seam allowance of a new piece, and of a piece from a file without one, in mm.
pub const DEFAULT_ALLOWANCE: f64 = 10.0;
/// The largest seam allowance, in mm.
pub const MAX_ALLOWANCE: f64 = 100.0;
/// The tolerance of the cutting line that the snapshot checks and the canvas draws
/// ([`Engine::cutting_line`]), mm.
pub const SNAPSHOT_TOLERANCE: f64 = 0.05;
/// The tolerance of [`crate::Engine::cutting_outline`], mm (for an export).
pub const EXPORT_TOLERANCE: f64 = 0.01;

/// True if `width` is a seam allowance that a piece or a segment can have: 0 to 100 mm.
pub(crate) fn is_valid_allowance(width: f64) -> bool {
    width.is_finite() && (0.0..=MAX_ALLOWANCE).contains(&width)
}

/// The seam allowance of a piece as the inspector shows it. Wire format:
/// `{ "width": 10.0, "segments": [{ "segment": 7, "width": 15.0 }], "error": null }`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AllowanceSnapshot {
    /// The width of the piece, mm (0: no allowance).
    pub width: f64,
    /// The outline segments with a width of their own, in the order of their start point IDs.
    pub segments: Vec<SegmentAllowanceSnapshot>,
    /// Why the piece has no cutting line, or `None`: a message key for the user (ticket 39).
    pub error: Option<String>,
}

/// One outline segment with a seam allowance of its own (by its start point), mm.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SegmentAllowanceSnapshot {
    pub segment: PointId,
    pub width: f64,
}

/// A cutting line ([`Piece::cutting_line`]), shared.
pub type CuttingLine = Result<Arc<[Point]>, AllowanceError>;

thread_local! {
    /// The cutting line of each piece at [`SNAPSHOT_TOLERANCE`], with the piece it is for. A
    /// command that does not change a piece keeps its `Arc`, and a change makes a new one (with
    /// `Arc::make_mut`, the old `Weak` no longer upgrades): so a drag makes the line of one piece
    /// again, not of all of them. The snapshot and the canvas both use it.
    static CUTTING_LINES: RefCell<HashMap<PieceId, (Weak<Piece>, CuttingLine)>> =
        RefCell::default();
}

/// The cutting line of `piece` at [`SNAPSHOT_TOLERANCE`], from the cache if the piece did not
/// change.
pub(crate) fn cached_cutting_line(piece: &Arc<Piece>) -> CuttingLine {
    CUTTING_LINES.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some((cached, line)) = cache.get(&piece.id())
            && cached.upgrade().is_some_and(|p| Arc::ptr_eq(&p, piece))
        {
            return line.clone();
        }
        let line: CuttingLine = piece.cutting_line(SNAPSHOT_TOLERANCE).map(Arc::from);
        if cache.len() >= 256 {
            cache.retain(|_, (cached, _)| cached.strong_count() > 0);
        }
        cache.insert(piece.id(), (Arc::downgrade(piece), line.clone()));
        line
    })
}

impl Engine {
    /// The cutting line of a piece (ticket 07): its outline offset by the seam allowance, as a
    /// closed polyline in mm, within [`SNAPSHOT_TOLERANCE`] of the true offset (for the canvas;
    /// kept until the piece changes). With no allowance, the flattened outline. `None` if the
    /// piece is not in the project.
    pub fn cutting_line(&self, piece: PieceId) -> Option<CuttingLine> {
        let project = self.project.as_ref()?;
        let piece = project.pieces.iter().find(|p| p.id() == piece)?;
        Some(cached_cutting_line(piece))
    }

    /// The cutting line of a piece within [`EXPORT_TOLERANCE`] of the true offset, for an
    /// export (made again each time). `None` if the piece is not in the project.
    pub fn cutting_outline(&self, piece: PieceId) -> Option<Result<Vec<Point>, AllowanceError>> {
        Some(self.piece(piece)?.cutting_line(EXPORT_TOLERANCE))
    }
}

pub(crate) fn allowance_snapshot(piece: &Arc<Piece>) -> AllowanceSnapshot {
    let allowance = piece.allowance();
    let error = if piece.has_allowance() {
        cached_cutting_line(piece)
            .err()
            .map(|e| e.message().key.to_owned())
    } else {
        None
    };
    AllowanceSnapshot {
        width: allowance.width(),
        segments: allowance
            .segments()
            .map(|(segment, width)| SegmentAllowanceSnapshot { segment, width })
            .collect(),
        error,
    }
}

impl Project {
    /// [`Command::SetAllowance`] and [`Command::SetSegmentAllowance`]. `None` if nothing changed.
    pub(crate) fn apply_allowance(
        &mut self,
        command: Command,
    ) -> Result<Option<&'static str>, CommandError> {
        match command {
            Command::SetAllowance { pieces, width } => {
                if !is_valid_allowance(width) {
                    return Err(CommandError::AllowanceNotValid);
                }
                let indices = pieces
                    .iter()
                    .map(|&id| self.index_of(id))
                    .collect::<Result<Vec<_>, _>>()?;
                let mut changed = false;
                for index in indices {
                    if self.pieces[index].allowance().width() != width {
                        changed |=
                            Arc::make_mut(&mut self.pieces[index]).set_allowance_width(width);
                    }
                }
                Ok(changed.then_some("undo.changeSeamAllowance"))
            }
            Command::SetSegmentAllowance { segments, width } => {
                if width.is_some_and(|w| !is_valid_allowance(w)) {
                    return Err(CommandError::AllowanceNotValid);
                }
                let mut targets = Vec::with_capacity(segments.len());
                for &segment in &segments {
                    let index = self
                        .pieces
                        .iter()
                        .position(|p| p.segment_index(segment).is_some())
                        .ok_or(CommandError::SegmentNotFound(segment))?;
                    if self.pieces[index].fold() == Some(segment) {
                        return Err(CommandError::AllowanceOnFold);
                    }
                    targets.push((index, segment));
                }
                let mut changed = false;
                for (index, segment) in targets {
                    let piece = &self.pieces[index];
                    let same = match width {
                        Some(w) => piece.allowance().segments().any(|s| s == (segment, w)),
                        None => piece.allowance().segments().all(|(s, _)| s != segment),
                    };
                    if !same {
                        changed |= Arc::make_mut(&mut self.pieces[index])
                            .set_segment_allowance(segment, width);
                    }
                }
                let label = if width.is_some() {
                    "undo.changeSegmentAllowance"
                } else {
                    "undo.resetSegmentAllowance"
                };
                Ok(changed.then_some(label))
            }
            _ => unreachable!("not a seam allowance command: {command:?}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Engine;
    use crate::geometry::Point;
    use crate::id::PieceId;
    use crate::{AllowanceError, HandleEnd, SegmentKind};

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    /// An engine with a 100 × 50 mm rectangle (clockwise on the screen from (0, 0)).
    fn engine() -> (Engine, PieceId, Vec<PointId>) {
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
        let (id, starts) = (
            piece.id(),
            piece.outline().iter().map(|s| s.start).collect(),
        );
        (engine, id, starts)
    }

    fn piece(engine: &Engine) -> &Piece {
        engine.pieces().next().unwrap()
    }

    fn snapshot(engine: &Engine) -> AllowanceSnapshot {
        engine.snapshot().project.unwrap().pieces[0]
            .allowance
            .clone()
    }

    fn overrides(engine: &Engine) -> Vec<(PointId, f64)> {
        piece(engine).allowance().segments().collect()
    }

    /// The farthest the cutting line goes in x and y: (min x, min y, max x, max y).
    fn extent(line: &[Point]) -> (f64, f64, f64, f64) {
        line.iter().fold(
            (f64::MAX, f64::MAX, f64::MIN, f64::MIN),
            |(a, b, c, d), q| (a.min(q.x), b.min(q.y), c.max(q.x), d.max(q.y)),
        )
    }

    #[test]
    fn a_new_piece_has_10_mm_and_a_cutting_line_at_that_distance() {
        let (engine, id, _) = engine();
        assert_eq!(
            snapshot(&engine),
            AllowanceSnapshot {
                width: 10.0,
                segments: vec![],
                error: None
            }
        );
        let line = engine.cutting_outline(id).unwrap().unwrap();
        assert_eq!(
            line,
            [
                p(-10.0, -10.0),
                p(110.0, -10.0),
                p(110.0, 60.0),
                p(-10.0, 60.0)
            ]
        );
        assert_eq!(engine.cutting_outline(PieceId(99)), None);
    }

    #[test]
    fn set_allowance_is_one_undo_step_and_zero_is_no_allowance() {
        let (mut engine, id, _) = engine();
        let result = engine
            .apply(Command::SetAllowance {
                pieces: vec![id],
                width: 15.0,
            })
            .unwrap();
        assert_eq!(result.undo.as_deref(), Some("undo.changeSeamAllowance"));
        assert_eq!(result.project.unwrap().pieces[0].allowance.width, 15.0);
        let line = engine.cutting_outline(id).unwrap().unwrap();
        assert_eq!(extent(&line), (-15.0, -15.0, 115.0, 65.0));

        // The same width again: no step.
        let again = engine
            .apply(Command::SetAllowance {
                pieces: vec![id],
                width: 15.0,
            })
            .unwrap();
        assert_eq!(again.revision, result.revision);

        engine
            .apply(Command::SetAllowance {
                pieces: vec![id],
                width: 0.0,
            })
            .unwrap();
        assert!(!piece(&engine).has_allowance());
        let line = engine.cutting_outline(id).unwrap().unwrap();
        assert_eq!(extent(&line), (0.0, 0.0, 100.0, 50.0), "the outline itself");

        engine.apply(Command::Undo).unwrap();
        assert_eq!(piece(&engine).allowance().width(), 15.0);
        engine.apply(Command::Undo).unwrap();
        assert_eq!(piece(&engine).allowance().width(), 10.0);
        engine.apply(Command::Redo).unwrap();
        assert_eq!(piece(&engine).allowance().width(), 15.0);
    }

    #[test]
    fn a_width_must_be_from_0_to_100_mm() {
        let (mut engine, id, starts) = engine();
        let revision = engine.snapshot().revision;
        for width in [-1.0, 100.5, f64::NAN, f64::INFINITY] {
            assert_eq!(
                engine.apply(Command::SetAllowance {
                    pieces: vec![id],
                    width
                }),
                Err(CommandError::AllowanceNotValid)
            );
            assert_eq!(
                engine.apply(Command::SetSegmentAllowance {
                    segments: vec![starts[0]],
                    width: Some(width)
                }),
                Err(CommandError::AllowanceNotValid)
            );
        }
        assert_eq!(
            engine.apply(Command::SetAllowance {
                pieces: vec![PieceId(99)],
                width: 5.0
            }),
            Err(CommandError::PieceNotFound(PieceId(99)))
        );
        assert_eq!(
            engine.apply(Command::SetSegmentAllowance {
                segments: vec![PointId(99)],
                width: Some(5.0)
            }),
            Err(CommandError::SegmentNotFound(PointId(99)))
        );
        assert_eq!(engine.snapshot().revision, revision);
        assert_eq!(
            CommandError::AllowanceNotValid.to_string(),
            "error.allowanceNotValid { max: 100 }"
        );
    }

    #[test]
    fn a_segment_override_changes_its_side_and_resets_to_the_piece_width() {
        let (mut engine, id, starts) = engine();
        // The right side (from (100, 0) to (100, 50)) gets 25 mm, the bottom 0.
        let result = engine
            .apply(Command::SetSegmentAllowance {
                segments: vec![starts[1]],
                width: Some(25.0),
            })
            .unwrap();
        assert_eq!(result.undo.as_deref(), Some("undo.changeSegmentAllowance"));
        engine
            .apply(Command::SetSegmentAllowance {
                segments: vec![starts[2]],
                width: Some(0.0),
            })
            .unwrap();
        assert_eq!(
            snapshot(&engine).segments,
            [
                SegmentAllowanceSnapshot {
                    segment: starts[1],
                    width: 25.0
                },
                SegmentAllowanceSnapshot {
                    segment: starts[2],
                    width: 0.0
                }
            ]
        );
        assert_eq!(piece(&engine).segment_allowance(starts[1]), 25.0);
        assert_eq!(piece(&engine).segment_allowance(starts[0]), 10.0);
        let line = engine.cutting_outline(id).unwrap().unwrap();
        assert_eq!(
            line,
            [
                p(-10.0, -10.0),
                p(125.0, -10.0),
                p(125.0, 50.0),
                p(-10.0, 50.0)
            ]
        );

        let result = engine
            .apply(Command::SetSegmentAllowance {
                segments: vec![starts[1], starts[2]],
                width: None,
            })
            .unwrap();
        assert_eq!(result.undo.as_deref(), Some("undo.resetSegmentAllowance"));
        assert_eq!(overrides(&engine), []);
        // Nothing to reset: no step.
        let again = engine
            .apply(Command::SetSegmentAllowance {
                segments: vec![starts[1]],
                width: None,
            })
            .unwrap();
        assert_eq!(again.revision, result.revision);
        engine.apply(Command::Undo).unwrap();
        assert_eq!(overrides(&engine), [(starts[1], 25.0), (starts[2], 0.0)]);
    }

    #[test]
    fn an_override_follows_its_segment_when_a_point_is_added_or_deleted() {
        let (mut engine, _, starts) = engine();
        engine
            .apply(Command::SetSegmentAllowance {
                segments: vec![starts[0]],
                width: Some(20.0),
            })
            .unwrap();
        // A point on the top side: the two halves keep 20 mm.
        engine
            .apply(Command::InsertPoint {
                segment: starts[0],
                t: 0.5,
            })
            .unwrap();
        let new = piece(&engine).outline()[1].start;
        assert_eq!(overrides(&engine), [(starts[0], 20.0), (new, 20.0)]);
        let line = engine
            .cutting_outline(piece(&engine).id())
            .unwrap()
            .unwrap();
        assert_eq!(extent(&line).1, -20.0);

        // Delete the new point: the joined segment keeps the override of the first half.
        engine
            .apply(Command::DeletePoints { points: vec![new] })
            .unwrap();
        assert_eq!(overrides(&engine), [(starts[0], 20.0)]);

        // Delete the start point of a segment with an override: the override goes; the joined
        // segment (from the point before) keeps its own width.
        engine
            .apply(Command::SetSegmentAllowance {
                segments: vec![starts[1]],
                width: Some(30.0),
            })
            .unwrap();
        engine
            .apply(Command::DeletePoints {
                points: vec![starts[1]],
            })
            .unwrap();
        assert_eq!(overrides(&engine), [(starts[0], 20.0)]);
        assert!(snapshot(&engine).error.is_none());

        // Undo brings back the point and its override.
        engine.apply(Command::Undo).unwrap();
        assert_eq!(overrides(&engine), [(starts[0], 20.0), (starts[1], 30.0)]);
    }

    #[test]
    fn the_cutting_line_follows_a_drag_and_the_gesture_is_one_step() {
        let (mut engine, id, starts) = engine();
        engine.apply(Command::BeginGesture).unwrap();
        for x in [110.0, 120.0, 130.0] {
            engine
                .apply(Command::SetPointPosition {
                    point: starts[1],
                    position: p(x, 0.0),
                })
                .unwrap();
            // The top side's allowance line ends at the miter, beyond the moved corner.
            let line = engine.cutting_outline(id).unwrap().unwrap();
            let outline = piece(&engine).path();
            assert!(line.iter().any(|q| q.y == -10.0 && q.x > x + 10.0));
            for q in &line {
                let distance = outline.distance_to(*q, 1e-3);
                assert!(distance >= 10.0 - 1e-9, "{q:?} at {distance}");
            }
        }
        let result = engine.apply(Command::CommitGesture).unwrap();
        assert_eq!(result.undo.as_deref(), Some("undo.movePoint"));
    }

    #[test]
    fn the_cutting_line_is_made_again_only_for_a_piece_that_changed() {
        let (mut engine, id, starts) = engine();
        engine
            .apply(Command::AddPiece {
                points: vec![p(200.0, 0.0), p(300.0, 0.0), p(300.0, 50.0)],
                name: "Piece".into(),
            })
            .unwrap();
        let other = engine.pieces().nth(1).unwrap().id();
        let line = |engine: &Engine, id| engine.cutting_line(id).unwrap().unwrap();
        let (first, second) = (line(&engine, id), line(&engine, other));
        assert!(Arc::ptr_eq(&first, &line(&engine, id)), "the same line");
        engine
            .apply(Command::MovePoints {
                points: vec![starts[0]],
                delta: p(-5.0, 0.0),
            })
            .unwrap();
        let moved = line(&engine, id);
        assert!(!Arc::ptr_eq(&first, &moved));
        assert!(moved.iter().any(|q| q.x < -15.0), "{moved:?}");
        assert!(Arc::ptr_eq(&second, &line(&engine, other)), "not changed");
        // Undo gives the old piece: its line again.
        engine.apply(Command::Undo).unwrap();
        assert_eq!(line(&engine, id), first);
        assert_eq!(engine.cutting_line(PieceId(99)), None);
    }

    #[test]
    fn a_folded_piece_has_its_cutting_line_around_both_halves_and_none_on_the_fold() {
        // The rectangle folded on its left side (from (0, 50) to (0, 0)): the full piece is
        // 200 × 50, from x = -100 to 100.
        let (mut engine, id, starts) = engine();
        engine
            .apply(Command::SetFold { segment: starts[3] })
            .unwrap();
        let line = engine.cutting_outline(id).unwrap().unwrap();
        assert_eq!(extent(&line), (-110.0, -10.0, 110.0, 60.0));
        assert!(
            line.iter()
                .all(|q| q.x.abs() > 1.0 || q.y.abs() >= 10.0 - 1e-9),
            "no line along the fold: {line:?}"
        );
        // The right side's width is the mirrored left side's width too.
        engine
            .apply(Command::SetSegmentAllowance {
                segments: vec![starts[1]],
                width: Some(25.0),
            })
            .unwrap();
        let line = engine.cutting_outline(id).unwrap().unwrap();
        assert_eq!(extent(&line), (-125.0, -10.0, 125.0, 60.0));
        // The fold segment has no allowance.
        assert_eq!(
            engine.apply(Command::SetSegmentAllowance {
                segments: vec![starts[3]],
                width: Some(5.0),
            }),
            Err(CommandError::AllowanceOnFold)
        );
        // Only the fold segment with a width: no allowance at all.
        engine
            .apply(Command::SetAllowance {
                pieces: vec![id],
                width: 0.0,
            })
            .unwrap();
        engine
            .apply(Command::SetSegmentAllowance {
                segments: vec![starts[1]],
                width: None,
            })
            .unwrap();
        assert!(!piece(&engine).has_allowance());

        // Unfold: the mirrored right side gets the override of the real one.
        engine.apply(Command::Undo).unwrap();
        engine.apply(Command::Undo).unwrap();
        engine.apply(Command::Unfold { piece: id }).unwrap();
        let piece = piece(&engine);
        assert_eq!(piece.fold(), None);
        assert_eq!(piece.allowance().segments().count(), 2);
        assert!(piece.allowance().segments().all(|(_, w)| w == 25.0));
        let line = engine.cutting_outline(id).unwrap().unwrap();
        assert_eq!(extent(&line), (-125.0, -10.0, 125.0, 60.0));
    }

    #[test]
    fn a_crossing_outline_gives_the_error_in_the_snapshot() {
        let (mut engine, id, starts) = engine();
        // Move (100, 50) to the left of (0, 50): the outline crosses itself.
        engine
            .apply(Command::SetPointPosition {
                point: starts[2],
                position: p(-50.0, 50.0),
            })
            .unwrap();
        assert_eq!(
            snapshot(&engine).error.as_deref(),
            Some("allowance.outlineCrosses")
        );
        assert_eq!(
            engine.cutting_outline(id),
            Some(Err(AllowanceError::OutlineCrosses))
        );
        // With no allowance there is nothing to show and no error.
        engine
            .apply(Command::SetAllowance {
                pieces: vec![id],
                width: 0.0,
            })
            .unwrap();
        assert_eq!(snapshot(&engine).error, None);
    }

    #[test]
    fn a_curve_side_gets_an_offset_curve() {
        let (mut engine, id, starts) = engine();
        engine
            .apply(Command::ConvertSegment {
                segment: starts[0],
                kind: SegmentKind::Cubic,
            })
            .unwrap();
        // The top side bulges up by 30 mm.
        for (handle, x) in [(HandleEnd::Start, 30.0), (HandleEnd::End, 70.0)] {
            engine
                .apply(Command::MoveHandle {
                    segment: starts[0],
                    handle,
                    position: p(x, -40.0),
                })
                .unwrap();
        }
        let piece = piece(&engine);
        let (_, from, segment) = piece.segments().next().unwrap();
        let line = engine.cutting_outline(id).unwrap().unwrap();
        // Every point of the line above the top side is 10 mm from the curve.
        let curve = crate::geometry::Path {
            start: from,
            segments: vec![segment],
            closed: false,
        };
        let above: Vec<Point> = line.iter().copied().filter(|q| q.y < -5.0).collect();
        assert!(above.len() > 10, "{}", above.len());
        for q in above {
            let distance = curve.distance_to(q, 1e-4);
            assert!((distance - 10.0).abs() < 0.02, "{q:?} at {distance}");
        }
    }
}
