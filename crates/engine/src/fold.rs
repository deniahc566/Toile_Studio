//! The fold line commands of a project (ticket 09): set the fold line of a piece, clear it, and
//! unfold a piece. The model and its rules are in `piece/fold.rs`.
//!
//! - [`Command::SetFold`] ("Set fold line"): a straight outline segment becomes the fold line of
//!   its piece (a piece has one; this replaces the one before). Refused for a curve or a segment
//!   of an internal line, a segment with a notch or in a seam, or a piece that is on both sides of
//!   the segment's line.
//! - [`Command::ClearFold`] ("Clear fold line"): only the drawn half stays.
//! - [`Command::Unfold`] ("Unfold"): the piece becomes a normal piece with the full outline. The
//!   real points keep their IDs; the mirrored half gets new ones. Seams stay: a side on the drawn
//!   half keeps its points, a side on the mirrored half (ticket 36) goes to the new points of the
//!   same edge, and the mirror of a seam that was sewn too (its two sides on folded pieces) becomes
//!   a seam of its own with the next free tag, so the garment is sewn as before.
//! - A seam side on the mirrored half needs the fold: [`Command::ClearFold`], or an edit that
//!   clears the fold, removes such a seam in the same step (as a seam that lost a point).
//!
//! Each is one undo step. An edit that breaks the fold segment (a curve, a point added on it, one
//! of its points deleted) clears the fold in the same step (`Project::change` calls
//! `Piece::settle_fold`).

use std::collections::{BTreeMap, BTreeSet};

use crate::command::Command;
use crate::error::CommandError;
use crate::id::{IdSource, PieceId, PointId};
use crate::piece::PieceGeometry;
use crate::project::Project;
use crate::{EdgeSpan, Engine, Seam};

impl Project {
    /// Applies one fold command. Returns the label of the undo step, or `None` if nothing changed.
    pub(crate) fn apply_fold(
        &mut self,
        command: Command,
        ids: &mut IdSource,
    ) -> Result<Option<&'static str>, CommandError> {
        match command {
            Command::SetFold { segment } => {
                let Some(index) = self
                    .pieces
                    .iter()
                    .position(|p| p.segment_index(segment).is_some())
                else {
                    // A segment of an internal line, or no segment.
                    return Err(
                        if self.pieces.iter().any(|p| p.segment(segment).is_some()) {
                            CommandError::FoldNotValid
                        } else {
                            CommandError::SegmentNotFound(segment)
                        },
                    );
                };
                let piece = &self.pieces[index];
                let at = piece.segment_index(segment).expect("an outline segment");
                if self.seams.iter().any(|seam| {
                    [&seam.a, &seam.b].iter().any(|side| {
                        side.piece == piece.id()
                            && piece
                                .span_indices(side.from, side.to)
                                .is_some_and(|indices| indices.contains(&at))
                    })
                }) {
                    return Err(CommandError::SeamOnFold);
                }
                self.change(index, |p| p.set_fold(segment))
                    .map(|changed| changed.then_some("undo.setFoldLine"))
            }
            Command::ClearFold { piece } => {
                let index = self.index_of(piece)?;
                self.change(index, |p| Ok(p.clear_fold()))
                    .map(|changed| changed.then_some("undo.clearFoldLine"))
            }
            Command::Unfold { piece } => {
                let index = self.index_of(piece)?;
                if self.pieces[index].fold().is_none() {
                    return Ok(None);
                }
                // The mirrors of this piece's seams that are sewn now: seams of their own after.
                let mirrors: Vec<Seam> = self
                    .mirror_seams()
                    .into_iter()
                    .filter(|seam| seam.a.piece == piece || seam.b.piece == piece)
                    .collect();
                // The points of the inner lines: a side on one (v2 ticket 26) keeps its order.
                let lines: BTreeSet<PointId> = self.pieces[index]
                    .internal_lines()
                    .iter()
                    .flat_map(|l| l.points().iter().copied())
                    .collect();
                let mut images = BTreeMap::new();
                self.change(index, |p| {
                    let (unfolded, map) = p.unfolded(ids);
                    *p = unfolded;
                    images = map;
                    Ok(true)
                })?;
                for seam in &mut self.seams {
                    unfold_sides(seam, piece, &images, &lines);
                }
                for mut seam in mirrors {
                    unfold_sides(&mut seam, piece, &images, &lines);
                    seam.id = ids.seam();
                    seam.number = self.next_seam_number();
                    self.seams.push(seam);
                }
                Ok(Some("undo.unfold"))
            }
            other => unreachable!("not a fold command: {other:?}"),
        }
    }

    /// Checks the folds of a project file against its seams: no seam side covers a fold segment.
    pub(crate) fn check_folds(&self) -> Result<(), String> {
        for seam in &self.seams {
            for side in [&seam.a, &seam.b] {
                let Some(piece) = self.piece(side.piece) else {
                    continue;
                };
                let (Some(at), Some(indices)) =
                    (piece.fold_index(), piece.span_indices(side.from, side.to))
                else {
                    continue;
                };
                if indices.contains(&at) {
                    return Err(format!(
                        "seam {}: a side is on the fold segment of piece {}",
                        seam.id.0,
                        piece.id().0
                    ));
                }
            }
        }
        Ok(())
    }
}

/// Moves the sides of `seam` on the mirrored half of `piece` to the same edge of the unfolded
/// piece (`images`: the new point of each outline point's image). The image of the drawn span
/// from `from` to `to` is, in the unfolded outline order, the span from the image of `to` to the
/// image of `from`: the side now runs the other way along its points, so side B's direction
/// flips with it and the same points stay sewn together.
fn unfold_sides(
    seam: &mut Seam,
    piece: PieceId,
    images: &BTreeMap<PointId, PointId>,
    lines: &BTreeSet<PointId>,
) {
    for side in [&mut seam.a, &mut seam.b] {
        if side.piece != piece || !side.mirrored {
            continue;
        }
        if lines.contains(&side.from) {
            // The image of a line runs the same way along its points (itself on the fold).
            let image = |p: PointId| images.get(&p).copied().unwrap_or(p);
            *side = EdgeSpan::new(piece, image(side.from), image(side.to));
            continue;
        }
        let (Some(&from), Some(&to)) = (images.get(&side.to), images.get(&side.from)) else {
            // Not an outline point of the piece: the seam is removed after the command.
            continue;
        };
        *side = EdgeSpan::new(piece, from, to);
        seam.reversed = !seam.reversed;
    }
}

impl Engine {
    /// The shape of a whole piece: its full outline (with the mirrored half of a folded piece),
    /// internal lines and notches, with a map back to the real segments and points. Every
    /// consumer of a piece's shape uses it (see `Piece::geometry`). `None` if the piece is not in
    /// the project.
    pub fn piece_geometry(&self, piece: PieceId) -> Option<PieceGeometry> {
        Some(self.piece(piece)?.geometry())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use crate::geometry::{Path, Point, Rect, Segment};
    use crate::{
        Command, CommandError, EdgeSpan, Engine, Piece, PieceId, PointId, SegmentKind, Snapshot,
    };

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn close(a: Point, b: Point) -> bool {
        a.distance(b) < 1e-9
    }

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6 * (1.0 + b.abs())
    }

    /// An engine with one piece through `points`, and the piece's outline point IDs.
    fn engine_with(points: &[Point]) -> (Engine, PieceId, Vec<PointId>) {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        engine
            .apply(Command::AddPiece {
                points: points.to_vec(),
                name: "Piece".into(),
            })
            .unwrap();
        let piece = engine.pieces().next().unwrap();
        let (id, ids) = (
            piece.id(),
            piece.outline().iter().map(|s| s.start).collect(),
        );
        (engine, id, ids)
    }

    /// The right half of a 200 × 100 mm rectangle: A(0, 0) B(100, 0) C(100, 100) D(0, 100). The
    /// fold is D -> A (x = 0).
    fn half_rectangle() -> (Engine, PieceId, Vec<PointId>) {
        engine_with(&[p(0.0, 0.0), p(100.0, 0.0), p(100.0, 100.0), p(0.0, 100.0)])
    }

    fn piece(engine: &Engine, id: PieceId) -> Piece {
        engine.piece(id).unwrap().clone()
    }

    fn snapshot_piece(snapshot: &Snapshot) -> crate::PieceSnapshot {
        snapshot.project.as_ref().unwrap().pieces[0].clone()
    }

    fn set_fold(engine: &mut Engine, segment: PointId) -> Snapshot {
        engine.apply(Command::SetFold { segment }).unwrap()
    }

    fn model(engine: &Engine) -> Vec<Piece> {
        engine.pieces().cloned().collect()
    }

    /// The vertices of a closed path (the start of each segment), mm.
    fn vertices(path: &Path) -> Vec<Point> {
        path.segments_from().map(|(from, _)| from).collect()
    }

    fn bounds(path: &Path) -> Rect {
        path.bounds()
    }

    #[test]
    fn a_folded_rectangle_is_twice_the_half() {
        let (mut engine, id, ids) = half_rectangle();
        let snapshot = set_fold(&mut engine, ids[3]);
        assert_eq!(snapshot.undo.as_deref(), Some("undo.setFoldLine"));
        let wire = snapshot_piece(&snapshot);
        assert_eq!(wire.fold, Some(ids[3]));
        assert_eq!((wire.width, wire.height), (200.0, 100.0));
        assert_eq!(wire.area, 20_000.0);
        assert_eq!(wire.perimeter, 600.0, "the fold segment is not an edge");
        assert_eq!(wire.point_count, 4, "the drawn half");
        assert_eq!(wire.points.len(), 4);

        let piece = piece(&engine, id);
        let geometry = piece.geometry();
        assert_eq!(geometry.outline.segments.len(), 6);
        assert_eq!(
            vertices(&geometry.outline),
            [
                p(0.0, 0.0),
                p(100.0, 0.0),
                p(100.0, 100.0),
                p(0.0, 100.0),
                p(-100.0, 100.0),
                p(-100.0, 0.0)
            ],
            "from the end of the fold, along the half, then back along the mirror"
        );
        assert!(
            geometry.outline.signed_area() > 0.0,
            "the same direction as the half"
        );
        assert_eq!(geometry.fold, Some((p(0.0, 100.0), p(0.0, 0.0))));
        // The map back to the real segments and points.
        let sources: Vec<(u64, u64, bool)> = geometry
            .segments
            .iter()
            .map(|s| (s.point.0, s.segment.0, s.mirrored))
            .collect();
        let [a, b, c, d] = [ids[0].0, ids[1].0, ids[2].0, ids[3].0];
        assert_eq!(
            sources,
            [
                (a, a, false),
                (b, b, false),
                (c, c, false),
                (d, c, true),
                (c, b, true),
                (b, a, true)
            ]
        );
        assert_eq!(piece.full_path(), geometry.outline);
        assert_eq!(
            engine.piece_geometry(id).unwrap(),
            geometry,
            "the engine function"
        );
    }

    #[test]
    fn the_image_mirror_is_positive_on_the_mirrored_half() {
        // Ticket 36. The half on the right of x = 0, folded on D -> A, then on a fold the other
        // way round (the half on the left, folded on B -> C).
        let (mut engine, id, ids) = half_rectangle();
        assert_eq!(piece(&engine, id).image_mirror(), None);
        set_fold(&mut engine, ids[3]);
        let mirror = piece(&engine, id).image_mirror().unwrap();
        assert!(mirror.side(p(-50.0, 50.0)) > 0.0 && mirror.side(p(50.0, 50.0)) < 0.0);
        assert_eq!(mirror.point(p(30.0, 10.0)), p(-30.0, 10.0));
        let (mut engine, id, ids) =
            engine_with(&[p(-100.0, 0.0), p(0.0, 0.0), p(0.0, 100.0), p(-100.0, 100.0)]);
        set_fold(&mut engine, ids[1]);
        let mirror = piece(&engine, id).image_mirror().unwrap();
        assert!(mirror.side(p(50.0, 50.0)) > 0.0 && mirror.side(p(-50.0, 50.0)) < 0.0);
    }

    #[test]
    fn a_folded_l_shape_and_a_curve() {
        // An L: the fold is the left side x = 0, from (0, 120) up to (0, 0).
        let (mut engine, id, ids) = engine_with(&[
            p(0.0, 0.0),
            p(40.0, 0.0),
            p(40.0, 80.0),
            p(90.0, 80.0),
            p(90.0, 120.0),
            p(0.0, 120.0),
        ]);
        let half = 40.0 * 80.0 + 90.0 * 40.0;
        set_fold(&mut engine, ids[5]);
        let full = piece(&engine, id).full_path();
        assert!(near(full.signed_area(), 2.0 * half));
        assert!(near(
            full.length(),
            2.0 * (40.0 + 80.0 + 50.0 + 40.0 + 90.0)
        ));
        let rect = bounds(&full);
        assert_eq!((rect.min, rect.max), (p(-90.0, 0.0), p(90.0, 120.0)));
        // A curve on the half: its mirror is a curve too, and the area doubles exactly.
        engine
            .apply(Command::ConvertSegment {
                segment: ids[1],
                kind: SegmentKind::Cubic,
            })
            .unwrap();
        engine
            .apply(Command::MoveHandle {
                segment: ids[1],
                handle: crate::HandleEnd::Start,
                position: p(70.0, 20.0),
            })
            .unwrap();
        let half_now = piece(&engine, id).path().signed_area();
        let geometry = piece(&engine, id).geometry();
        assert!(near(geometry.outline.signed_area(), 2.0 * half_now));
        let mirrored_curve = geometry
            .outline
            .segments
            .iter()
            .filter(|s| matches!(s, Segment::Cubic { .. }))
            .count();
        assert_eq!(mirrored_curve, 2);
        assert!(near(
            geometry.outline.length(),
            2.0 * (piece(&engine, id).path().length() - 120.0)
        ));
    }

    /// v2 ticket 23: the image of a fold line folds to the same side of the cloth, and the
    /// lines keep their angle when the piece is unfolded.
    #[test]
    fn a_fold_angle_is_on_the_mirrored_half_too() {
        let (mut engine, id, ids) = half_rectangle();
        engine
            .apply(Command::AddInternalLine {
                piece: id,
                points: vec![p(20.0, 30.0), p(60.0, 70.0)],
            })
            .unwrap();
        set_fold(&mut engine, ids[3]);
        let line = piece(&engine, id).internal_lines()[0].id();
        engine
            .apply(Command::SetFoldAngle {
                lines: vec![line],
                angle: 45.0,
            })
            .unwrap();
        let angles = |piece: &Piece| -> Vec<f64> {
            piece
                .geometry()
                .internal_lines
                .iter()
                .map(|l| piece.internal_line(l.line).unwrap().fold_angle())
                .collect()
        };
        assert_eq!(angles(&piece(&engine, id)), [45.0, 45.0]);
        engine.apply(Command::Unfold { piece: id }).unwrap();
        let unfolded = piece(&engine, id);
        assert_eq!(unfolded.internal_lines().len(), 2);
        assert_eq!(angles(&unfolded), [45.0, 45.0]);
    }

    #[test]
    fn notches_and_internal_lines_show_on_the_mirrored_half() {
        let (mut engine, id, ids) = half_rectangle();
        engine
            .apply(Command::AddNotch {
                segment: ids[1],
                fraction: 0.25,
            })
            .unwrap();
        engine
            .apply(Command::AddInternalLine {
                piece: id,
                points: vec![p(20.0, 30.0), p(60.0, 70.0)],
            })
            .unwrap();
        set_fold(&mut engine, ids[3]);
        let geometry = piece(&engine, id).geometry();
        // The notch at (100, 25), inward -x; its image at (-100, 25), inward +x.
        assert_eq!(geometry.notches.len(), 2);
        let (real, image) = (geometry.notches[0], geometry.notches[1]);
        assert!(!real.mirrored && image.mirrored && real.notch == image.notch);
        assert!(close(real.at, p(100.0, 25.0)) && close(real.inward, p(-1.0, 0.0)));
        assert!(close(image.at, p(-100.0, 25.0)) && close(image.inward, p(1.0, 0.0)));
        // The line and its image, in the same direction.
        assert_eq!(geometry.internal_lines.len(), 2);
        let image = &geometry.internal_lines[1];
        assert!(image.mirrored);
        assert_eq!(image.path.start, p(-20.0, 30.0));
        assert_eq!(image.path.segments, [Segment::Line { to: p(-60.0, 70.0) }]);
        // The hit tests see the images and give the real IDs.
        let notch = engine.notch_at(p(-98.0, 25.0), 1.0).unwrap();
        assert_eq!(notch.notch, real.notch);
        let line_point = piece(&engine, id).internal_lines()[0].points()[1];
        assert_eq!(
            engine.point_at(p(-60.0, 70.5), 1.0).unwrap().point,
            line_point
        );
        // A notch cannot go on the fold segment.
        assert_eq!(
            engine.apply(Command::AddNotch {
                segment: ids[3],
                fraction: 0.5
            }),
            Err(CommandError::NotchOnFold)
        );
    }

    #[test]
    fn an_edit_on_one_half_changes_the_other() {
        let (mut engine, id, ids) = half_rectangle();
        set_fold(&mut engine, ids[3]);
        // Move C (100, 100) to (120, 110): its image goes to (-120, 110).
        engine
            .apply(Command::SetPointPosition {
                point: ids[2],
                position: p(120.0, 110.0),
            })
            .unwrap();
        let full = piece(&engine, id).full_path();
        assert!(vertices(&full).contains(&p(-120.0, 110.0)));
        let rect = bounds(&full);
        assert_eq!((rect.min.x, rect.max.x), (-120.0, 120.0));
        // The image is symmetric to the half: each vertex has its mirror in the outline.
        let all = vertices(&full);
        for v in &all {
            assert!(all.iter().any(|w| close(*w, p(-v.x, v.y))), "{v:?}");
        }
        // Move a fold end: the fold line turns and the mirror follows.
        engine
            .apply(Command::SetPointPosition {
                point: ids[3],
                position: p(-10.0, 100.0),
            })
            .unwrap();
        let geometry = piece(&engine, id).geometry();
        let mirror = piece(&engine, id).mirror().unwrap();
        for (k, source) in geometry.segments.iter().enumerate() {
            let at = vertices(&geometry.outline)[k];
            let real = piece(&engine, id).point(source.point).unwrap();
            let expected = if source.mirrored {
                mirror.point(real)
            } else {
                real
            };
            assert!(close(at, expected), "vertex {k}");
        }
        // A move across the fold line is refused.
        assert_eq!(
            engine.apply(Command::SetPointPosition {
                point: ids[1],
                position: p(-50.0, 0.0)
            }),
            Err(CommandError::AcrossFold)
        );
    }

    /// A command made from the outline point IDs of a test piece.
    type MakeCommand = Box<dyn Fn(&[PointId]) -> Command>;

    #[test]
    fn a_curve_a_new_point_or_a_deleted_point_on_the_fold_clears_it() {
        let cases: Vec<MakeCommand> = vec![
            Box::new(|ids| Command::ConvertSegment {
                segment: ids[3],
                kind: SegmentKind::Cubic,
            }),
            Box::new(|ids| Command::InsertPoint {
                segment: ids[3],
                t: 0.5,
            }),
            Box::new(|ids| Command::DeletePoints {
                points: vec![ids[3]],
            }),
            Box::new(|ids| Command::DeletePoints {
                points: vec![ids[0]],
            }),
        ];
        for make in cases {
            let (mut engine, id, ids) = half_rectangle();
            engine
                .apply(Command::AddPiece {
                    points: vec![p(300.0, 0.0), p(400.0, 0.0), p(350.0, 50.0)],
                    name: "Piece".into(),
                })
                .unwrap();
            set_fold(&mut engine, ids[3]);
            let folded = model(&engine);
            let command = make(&ids);
            let snapshot = engine.apply(command.clone()).unwrap();
            assert_eq!(piece(&engine, id).fold(), None, "{command:?}");
            assert_eq!(snapshot_piece(&snapshot).fold, None);
            // One undo step: the edit and the cleared fold.
            engine.apply(Command::Undo).unwrap();
            assert_eq!(model(&engine), folded, "{command:?}");
        }
        // Other edits keep the fold: a point added on another segment, a moved fold end.
        let (mut engine, id, ids) = half_rectangle();
        set_fold(&mut engine, ids[3]);
        engine
            .apply(Command::InsertPoint {
                segment: ids[0],
                t: 0.5,
            })
            .unwrap();
        engine
            .apply(Command::MovePoints {
                points: vec![ids[0]],
                delta: p(0.0, -10.0),
            })
            .unwrap();
        assert_eq!(piece(&engine, id).fold(), Some(ids[3]));
    }

    #[test]
    fn set_fold_refusals() {
        let (mut engine, id, ids) = half_rectangle();
        let before = engine.snapshot();
        assert_eq!(
            engine.apply(Command::SetFold {
                segment: PointId(999)
            }),
            Err(CommandError::SegmentNotFound(PointId(999)))
        );
        // A curve.
        engine
            .apply(Command::ConvertSegment {
                segment: ids[1],
                kind: SegmentKind::Cubic,
            })
            .unwrap();
        assert_eq!(
            engine.apply(Command::SetFold { segment: ids[1] }),
            Err(CommandError::FoldNotValid)
        );
        engine.apply(Command::Undo).unwrap();
        assert_eq!(engine.snapshot().project, before.project);
        // A segment of an internal line.
        engine
            .apply(Command::AddInternalLine {
                piece: id,
                points: vec![p(20.0, 30.0), p(60.0, 70.0)],
            })
            .unwrap();
        let line_start = piece(&engine, id).internal_lines()[0].points()[0];
        assert_eq!(
            engine.apply(Command::SetFold {
                segment: line_start
            }),
            Err(CommandError::FoldNotValid)
        );
        // A notch on it.
        engine
            .apply(Command::AddNotch {
                segment: ids[1],
                fraction: 0.5,
            })
            .unwrap();
        assert_eq!(
            engine.apply(Command::SetFold { segment: ids[1] }),
            Err(CommandError::NotchOnFold)
        );
        // In a seam; and a seam cannot be added on a fold.
        engine
            .apply(Command::AddPiece {
                points: vec![p(300.0, 0.0), p(400.0, 0.0), p(400.0, 100.0)],
                name: "Piece".into(),
            })
            .unwrap();
        let other = engine.pieces().nth(1).unwrap();
        let (other_id, other_ids): (PieceId, Vec<PointId>) = (
            other.id(),
            other.outline().iter().map(|s| s.start).collect(),
        );
        engine
            .apply(Command::AddSeam {
                a: EdgeSpan::new(id, ids[0], ids[1]),
                b: EdgeSpan::new(other_id, other_ids[0], other_ids[1]),
            })
            .unwrap();
        assert_eq!(
            engine.apply(Command::SetFold { segment: ids[0] }),
            Err(CommandError::SeamOnFold)
        );
        set_fold(&mut engine, ids[3]);
        assert_eq!(
            engine.apply(Command::AddSeam {
                a: EdgeSpan::new(id, ids[2], ids[0]),
                b: EdgeSpan::new(other_id, other_ids[1], other_ids[2]),
            }),
            Err(CommandError::SeamOnFold)
        );
        // A seam that ends at a fold point is valid.
        engine
            .apply(Command::AddSeam {
                a: EdgeSpan::new(id, ids[2], ids[3]),
                b: EdgeSpan::new(other_id, other_ids[1], other_ids[2]),
            })
            .unwrap();
        // The same fold again: no step.
        let revision = engine.revision();
        set_fold(&mut engine, ids[3]);
        assert_eq!(engine.revision(), revision);
        // A piece on both sides of the segment's line.
        let (mut engine, _, ids) = engine_with(&[
            p(0.0, 0.0),
            p(100.0, 0.0),
            p(100.0, 100.0),
            p(50.0, 100.0),
            p(50.0, 50.0),
            p(0.0, 50.0),
        ]);
        assert_eq!(
            engine.apply(Command::SetFold { segment: ids[3] }),
            Err(CommandError::AcrossFold)
        );
    }

    #[test]
    fn a_new_fold_replaces_the_old_one_and_clear_fold() {
        let (mut engine, id, ids) = half_rectangle();
        set_fold(&mut engine, ids[3]);
        set_fold(&mut engine, ids[0]);
        assert_eq!(piece(&engine, id).fold(), Some(ids[0]));
        let full = piece(&engine, id).full_path();
        assert_eq!(bounds(&full).min, p(0.0, -100.0), "mirrored on y = 0");
        let snapshot = engine.apply(Command::ClearFold { piece: id }).unwrap();
        assert_eq!(snapshot.undo.as_deref(), Some("undo.clearFoldLine"));
        assert_eq!(snapshot_piece(&snapshot).area, 10_000.0);
        let revision = engine.revision();
        engine.apply(Command::ClearFold { piece: id }).unwrap();
        engine.apply(Command::Unfold { piece: id }).unwrap();
        assert_eq!(engine.revision(), revision, "nothing to clear or unfold");
        assert_eq!(
            engine.apply(Command::ClearFold { piece: PieceId(77) }),
            Err(CommandError::PieceNotFound(PieceId(77)))
        );
    }

    #[test]
    fn unfold_makes_a_normal_piece_with_new_ids_and_the_same_full_outline() {
        let (mut engine, id, ids) =
            engine_with(&[p(0.0, 0.0), p(80.0, 10.0), p(100.0, 100.0), p(0.0, 120.0)]);
        engine
            .apply(Command::ConvertSegment {
                segment: ids[1],
                kind: SegmentKind::Cubic,
            })
            .unwrap();
        engine
            .apply(Command::MoveHandle {
                segment: ids[1],
                handle: crate::HandleEnd::End,
                position: p(110.0, 70.0),
            })
            .unwrap();
        engine
            .apply(Command::AddNotch {
                segment: ids[2],
                fraction: 0.25,
            })
            .unwrap();
        engine
            .apply(Command::AddInternalLine {
                piece: id,
                points: vec![p(20.0, 30.0), p(60.0, 70.0)],
            })
            .unwrap();
        set_fold(&mut engine, ids[3]);
        let folded = piece(&engine, id);
        let geometry = folded.geometry();
        let before_ids: BTreeSet<u64> = folded.ids().collect();
        let snapshot = engine.apply(Command::Unfold { piece: id }).unwrap();
        assert_eq!(snapshot.undo.as_deref(), Some("undo.unfold"));
        let unfolded = piece(&engine, id);
        assert_eq!(unfolded.fold(), None);
        assert_eq!(unfolded.id(), id);
        assert_eq!(unfolded.outline().len(), 6);
        // The same shape: area, length, bounds, and the same vertices.
        let path = unfolded.path();
        assert!(near(path.signed_area(), geometry.outline.signed_area()));
        assert!(near(path.length(), geometry.outline.length()));
        assert_eq!(path.bounds(), geometry.outline.bounds());
        let mut a = vertices(&path);
        let b = vertices(&geometry.outline);
        a.sort_by(|u, v| u.x.total_cmp(&v.x).then(u.y.total_cmp(&v.y)));
        let mut b = b;
        b.sort_by(|u, v| u.x.total_cmp(&v.x).then(u.y.total_cmp(&v.y)));
        assert!(a.iter().zip(&b).all(|(u, v)| close(*u, *v)));
        // The real IDs stay; the mirrored half has new ones.
        let after_ids: BTreeSet<u64> = unfolded.ids().collect();
        assert!(before_ids.is_subset(&after_ids));
        let new: Vec<u64> = after_ids.difference(&before_ids).copied().collect();
        assert_eq!(
            new.len(),
            2 + 1 + 1 + 2,
            "2 points, a notch, a line and its 2 points"
        );
        assert!(new.iter().all(|&n| n > *before_ids.iter().max().unwrap()));
        // Notches and lines: the real ones and their images.
        assert_eq!(unfolded.notches().len(), 2);
        let frames: Vec<Point> = unfolded
            .notches()
            .iter()
            .map(|n| unfolded.notch_frame(n).unwrap().0)
            .collect();
        assert!(close(frames[0], geometry.notches[0].at));
        assert!(close(frames[1], geometry.notches[1].at));
        assert_eq!(unfolded.internal_lines().len(), 2);
        assert_eq!(
            unfolded.line_path(&unfolded.internal_lines()[1]),
            geometry.internal_lines[1].path
        );
        // The snapshot has the same sizes as before.
        let wire = snapshot_piece(&snapshot);
        assert!(near(wire.area, geometry.outline.signed_area()));
        assert_eq!(wire.point_count, 6);
        // Undo and redo.
        engine.apply(Command::Undo).unwrap();
        assert_eq!(piece(&engine, id), folded);
        engine.apply(Command::Redo).unwrap();
        assert_eq!(piece(&engine, id), unfolded);
    }

    #[test]
    fn undo_and_redo_of_the_fold_commands() {
        let (mut engine, id, ids) = half_rectangle();
        let states = [model(&engine)];
        set_fold(&mut engine, ids[3]);
        let folded = model(&engine);
        engine
            .apply(Command::SetPointPosition {
                point: ids[2],
                position: p(110.0, 100.0),
            })
            .unwrap();
        let moved = model(&engine);
        engine.apply(Command::Unfold { piece: id }).unwrap();
        let unfolded = model(&engine);
        for expected in [&moved, &folded, &states[0]] {
            engine.apply(Command::Undo).unwrap();
            assert_eq!(&model(&engine), expected);
        }
        for expected in [&folded, &moved, &unfolded] {
            engine.apply(Command::Redo).unwrap();
            assert_eq!(&model(&engine), expected);
        }
    }

    #[test]
    fn hit_tests_on_the_mirrored_half_give_the_real_ids() {
        let (mut engine, id, ids) = half_rectangle();
        set_fold(&mut engine, ids[3]);
        // B (100, 0) and its image (-100, 0).
        let hit = engine.point_at(p(-99.0, 1.0), 2.0).unwrap();
        assert_eq!((hit.piece, hit.point), (id, ids[1]));
        // The image of B -> C (x = -100): the same segment and parameter.
        let hit = engine.segment_at(p(-101.0, 25.0), 2.0).unwrap();
        assert_eq!(hit.segment, ids[1]);
        assert!(near(hit.t, 0.25));
        // The fold segment is still a segment of the half (it can be selected).
        let hit = engine.segment_at(p(0.5, 50.0), 2.0).unwrap();
        assert_eq!(hit.segment, ids[3]);
        // Inside the mirrored half: the piece.
        assert_eq!(engine.piece_at(p(-50.0, 50.0), 1.0), Some(id));
        // The outline at the image of A -> B; not at the fold.
        let hit = engine.outline_at(p(-30.0, -1.0), 2.0).unwrap();
        assert_eq!(hit.segment, ids[0]);
        assert!(near(hit.fraction, 0.3));
        assert_eq!(engine.outline_at(p(0.5, 50.0), 2.0), None);
        // A marquee over the mirrored half selects the real points once.
        let mut rect = Rect::at(p(-110.0, -10.0));
        rect.include(p(-50.0, 110.0));
        assert_eq!(engine.points_in(rect), [ids[1], ids[2]]);
        // A curve handle on the mirrored half.
        engine
            .apply(Command::ConvertSegment {
                segment: ids[1],
                kind: SegmentKind::Cubic,
            })
            .unwrap();
        let hit = engine
            .handle_at(p(-100.0, 100.0 / 3.0), 1.0, &[ids[1]])
            .unwrap();
        assert_eq!((hit.segment, hit.handle), (ids[1], crate::HandleEnd::Start));
    }

    #[test]
    fn wire_format_of_the_fold_commands() {
        use serde_json::json;
        for (command, wire) in [
            (
                Command::SetFold {
                    segment: PointId(4),
                },
                json!({ "type": "setFold", "segment": 4 }),
            ),
            (
                Command::ClearFold { piece: PieceId(1) },
                json!({ "type": "clearFold", "piece": 1 }),
            ),
            (
                Command::Unfold { piece: PieceId(1) },
                json!({ "type": "unfold", "piece": 1 }),
            ),
        ] {
            assert_eq!(serde_json::to_value(&command).unwrap(), wire);
            assert_eq!(serde_json::from_value::<Command>(wire).unwrap(), command);
        }
        let (mut engine, _, ids) = half_rectangle();
        let before = serde_json::to_value(engine.snapshot()).unwrap();
        assert_eq!(before["project"]["pieces"][0]["fold"], json!(null));
        set_fold(&mut engine, ids[3]);
        let after = serde_json::to_value(engine.snapshot()).unwrap();
        assert_eq!(after["project"]["pieces"][0]["fold"], json!(ids[3].0));
    }

    /// A version 6 file (ticket 09): the piece is folded on the segment from point 5 (D -> A).
    /// Keep this test (the fixture test of the version; see `document.rs`).
    const VERSION_6: &str = r#"{
  "format": "toile",
  "version": 6,
  "nextId": 6,
  "project": {
    "name": "Bodice",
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
        "meshEdgeLength": 20.0,
        "fold": 5
      }
    ]
  }
}"#;

    #[test]
    fn the_version_6_file_opens_with_its_fold() {
        let mut engine = Engine::new();
        let snapshot = engine.load(VERSION_6.as_bytes()).unwrap();
        let wire = snapshot_piece(&snapshot);
        assert_eq!(wire.fold, Some(PointId(5)));
        assert_eq!(wire.area, 20_000.0);
        // A save and load keep it; the file has the fold.
        let bytes = engine.save().unwrap();
        let file: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(file["version"], serde_json::json!(crate::FILE_VERSION));
        assert_eq!(file["project"]["pieces"][0]["fold"], serde_json::json!(5));
        let mut copy = Engine::new();
        copy.load(&bytes).unwrap();
        assert_eq!(model(&copy), model(&engine));
        // An unfolded piece has no `fold` in the file.
        engine
            .apply(Command::ClearFold { piece: PieceId(1) })
            .unwrap();
        let file: serde_json::Value = serde_json::from_slice(&engine.save().unwrap()).unwrap();
        assert!(file["project"]["pieces"][0].get("fold").is_none());
    }

    #[test]
    fn older_files_open_with_no_fold() {
        let old = VERSION_6
            .replace("\"version\": 6", "\"version\": 5")
            .replace(",\n        \"fold\": 5", "");
        assert!(!old.contains("fold"));
        let mut engine = Engine::new();
        engine.load(old.as_bytes()).unwrap();
        assert_eq!(engine.piece(PieceId(1)).unwrap().fold(), None);
    }

    #[test]
    fn a_bad_fold_in_a_file_is_damaged() {
        use crate::LoadError;
        let bad = |fold: &str| VERSION_6.replace("\"fold\": 5", &format!("\"fold\": {fold}"));
        let curve = VERSION_6.replace(
            "{ \"start\": 5, \"curve\": { \"type\": \"line\" } }",
            "{ \"start\": 5, \"curve\": { \"type\": \"cubic\", \"ctrl1\": { \"x\": 0.0, \"y\": -30.0 }, \"ctrl2\": { \"x\": 0.0, \"y\": 30.0 } } }",
        );
        let across = VERSION_6.replace(
            "\"3\": { \"x\": 100.0, \"y\": 0.0 }",
            "\"3\": { \"x\": -100.0, \"y\": 0.0 }",
        );
        for text in [bad("99"), bad("\"5\""), bad("-1"), curve, across] {
            assert_ne!(text, VERSION_6);
            assert!(
                matches!(
                    Engine::new().load(text.as_bytes()),
                    Err(LoadError::Damaged(_))
                ),
                "{text}"
            );
        }
        // A seam on the fold segment.
        let mut engine = Engine::new();
        engine.load(VERSION_6.as_bytes()).unwrap();
        engine
            .apply(Command::ClearFold { piece: PieceId(1) })
            .unwrap();
        engine
            .apply(Command::AddPiece {
                points: vec![p(300.0, 0.0), p(400.0, 0.0), p(400.0, 100.0)],
                name: "Piece".into(),
            })
            .unwrap();
        let other = engine.pieces().nth(1).unwrap();
        let (other_id, other_ids): (PieceId, Vec<PointId>) = (
            other.id(),
            other.outline().iter().map(|s| s.start).collect(),
        );
        engine
            .apply(Command::AddSeam {
                a: EdgeSpan::new(PieceId(1), PointId(5), PointId(2)),
                b: EdgeSpan::new(other_id, other_ids[0], other_ids[1]),
            })
            .unwrap();
        let mut file: serde_json::Value = serde_json::from_slice(&engine.save().unwrap()).unwrap();
        file["project"]["pieces"][0]["fold"] = serde_json::json!(5);
        let text = serde_json::to_vec(&file).unwrap();
        assert!(matches!(
            Engine::new().load(&text),
            Err(LoadError::Damaged(_))
        ));
    }
}
