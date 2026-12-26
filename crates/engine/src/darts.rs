//! The dart and pleat commands of a project (ticket 47), their snapshots, and the seams that sew
//! them in 3D. The models and their rules are in `piece/darts.rs` and `piece/pleats.rs`.
//!
//! - [`Command::AddDart`] ("Add dart"): a dart on a straight outline segment, at a position along
//!   it, with a width, a length and an angle.
//! - [`Command::SetDart`] ("Move dart" when only the position changes, else "Change dart"): new
//!   numbers for a dart; its three points go there, on its edge line. The Select tool's drag of a
//!   dart along its edge sends it in a gesture.
//! - [`Command::AddPleat`], [`Command::SetPleat`]: the same for pleats (a knife or a box pleat, a
//!   depth, the length of its fold lines, its direction).
//! - [`Command::DeleteDartsAndPleats`] ("Delete dart", "Delete pleats", "Delete darts and
//!   pleats" …): the darts close, the edges are one segment again.
//!
//! Each is one undo step. In 3D ([`Engine::sewn_seams`]) each dart and pleat is sewn as seams of
//! its piece with itself; the simulation sews them as the seams of the project (ticket 16, 31),
//! and the mesher gives their two sides the same number of edges. They are not in the seams list
//! and have no tag. Nothing derived from them is saved.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Weak};

use serde::{Deserialize, Serialize};

use crate::Engine;
use crate::command::Command;
use crate::error::CommandError;
use crate::id::{DartId, IdSource, PieceId, PleatId, PointId};
use crate::marks::{group, plural};
use crate::piece::{
    DART_ANGLE, DART_LENGTH, DART_WIDTH, DartSize, FullDart, FullPleat, PLEAT_DEPTH, PLEAT_LENGTH,
    Piece, PleatKind, PleatSize,
};
use crate::project::Project;

/// A number of a dart or a pleat (the error of a value out of its range).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DartValue {
    Width,
    Length,
    Angle,
    Depth,
    FoldLength,
}

impl DartValue {
    /// The key of its name in the catalogs (ticket 39).
    pub fn key(self) -> &'static str {
        match self {
            Self::Width => "dartValue.width",
            Self::Length => "dartValue.length",
            Self::Angle => "dartValue.angle",
            Self::Depth => "dartValue.depth",
            Self::FoldLength => "dartValue.foldLength",
        }
    }

    /// `value` if it is a number in its range, else the error that says so.
    pub fn check(self, value: f64) -> Result<(), CommandError> {
        let ([min, max], _) = self.range();
        if value.is_finite() && (min..=max).contains(&value) {
            Ok(())
        } else {
            Err(CommandError::DartValueNotValid(self))
        }
    }

    /// Its range, and its unit as the message writes it after the number (" mm", "°").
    pub fn range(self) -> ([f64; 2], &'static str) {
        match self {
            Self::Width => (DART_WIDTH, " mm"),
            Self::Length => (DART_LENGTH, " mm"),
            Self::Angle => (DART_ANGLE, "°"),
            Self::Depth => (PLEAT_DEPTH, " mm"),
            Self::FoldLength => (PLEAT_LENGTH, " mm"),
        }
    }
}

/// The keys of [`DartValue::key`] (the app's catalogs have them).
pub(crate) const VALUE_KEYS: &[&str] = &[
    "dartValue.width",
    "dartValue.length",
    "dartValue.angle",
    "dartValue.depth",
    "dartValue.foldLength",
];

/// One dart as the inspector shows it. Lengths in mm, the angle in degrees.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DartSnapshot {
    pub id: DartId,
    pub piece: PieceId,
    /// The length of its edge line, mm.
    pub edge_length: f64,
    pub position: f64,
    pub width: f64,
    pub length: f64,
    pub angle: f64,
}

/// One pleat as the inspector shows it. Lengths in mm.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PleatSnapshot {
    pub id: PleatId,
    pub piece: PieceId,
    pub kind: PleatKind,
    pub reverse: bool,
    /// Its outline points on the edge, in outline order.
    pub points: Vec<PointId>,
    pub edge_length: f64,
    pub position: f64,
    pub depth: f64,
    /// The length of its fold lines as they are given (inside the piece they can be shorter).
    pub length: f64,
    /// Its fold lines go to the hem, whatever `length` says (v2 ticket 24).
    pub pressed: bool,
}

pub(crate) fn dart_snapshots(piece: &Piece) -> Vec<DartSnapshot> {
    piece
        .dart_shapes()
        .map(|(dart, shape)| DartSnapshot {
            id: dart.id(),
            piece: piece.id(),
            edge_length: shape.edge.length,
            position: shape.size.position,
            width: shape.size.width,
            length: shape.size.length,
            angle: shape.size.angle,
        })
        .collect()
}

pub(crate) fn pleat_snapshots(piece: &Piece) -> Vec<PleatSnapshot> {
    piece
        .pleat_sizes()
        .map(|(pleat, edge, size)| PleatSnapshot {
            id: pleat.id(),
            piece: piece.id(),
            kind: pleat.kind(),
            reverse: pleat.reverse(),
            points: pleat.points().to_vec(),
            edge_length: edge.length,
            position: size.position,
            depth: size.depth,
            length: pleat.length(),
            pressed: pleat.pressed(),
        })
        .collect()
}

/// The darts and pleats of a piece on the full piece ([`Piece::dart_images`],
/// [`Piece::pleat_images`]), as the canvas draws them and [`Engine::run_at`] hits them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RunImages {
    pub darts: Vec<FullDart>,
    pub pleats: Vec<FullPleat>,
}

/// The dart and pleat images of each piece, with the piece they are for.
type RunImageCache = HashMap<PieceId, (Weak<Piece>, Arc<RunImages>)>;

thread_local! {
    /// The dart and pleat images of each piece (as the cutting lines of `allowance.rs`): a command
    /// that does not change a piece keeps its `Arc`, so a drag makes those of one piece again, and
    /// a pointer move over the canvas none.
    static RUN_IMAGES: RefCell<RunImageCache> = RefCell::default();
}

/// The dart and pleat images of `piece`, from the cache if the piece did not change.
pub(crate) fn cached_run_images(piece: &Arc<Piece>) -> Arc<RunImages> {
    RUN_IMAGES.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some((cached, images)) = cache.get(&piece.id())
            && cached.upgrade().is_some_and(|p| Arc::ptr_eq(&p, piece))
        {
            return images.clone();
        }
        let images = Arc::new(RunImages {
            darts: piece.dart_images(),
            pleats: piece.pleat_images(),
        });
        if cache.len() >= 256 {
            cache.retain(|_, (cached, _)| cached.strong_count() > 0);
        }
        cache.insert(piece.id(), (Arc::downgrade(piece), images.clone()));
        images
    })
}

impl Engine {
    /// The darts and pleats of a piece on the full piece, kept until the piece changes, or `None`
    /// if the piece is not in the project.
    pub fn run_images(&self, piece: PieceId) -> Option<Arc<RunImages>> {
        let project = self.project.as_ref()?;
        let piece = project.pieces.iter().find(|p| p.id() == piece)?;
        Some(cached_run_images(piece))
    }
}

impl Project {
    /// Applies one dart or pleat command. Returns the label of the undo step, or `None` if
    /// nothing changed.
    pub(crate) fn apply_darts(
        &mut self,
        command: Command,
        ids: &mut IdSource,
    ) -> Result<Option<&'static str>, CommandError> {
        match command {
            Command::AddDart {
                segment,
                position,
                width,
                length,
                angle,
            } => {
                let index = self.piece_of_outline_segment(segment)?;
                let id = ids.dart();
                let size = DartSize {
                    position,
                    width,
                    length,
                    angle,
                };
                self.change(index, |p| p.add_dart(id, segment, size, ids).map(|()| true))?;
                Ok(Some("undo.addDart"))
            }
            Command::SetDart {
                dart,
                position,
                width,
                length,
                angle,
            } => {
                let index = self
                    .pieces
                    .iter()
                    .position(|p| p.dart(dart).is_some())
                    .ok_or(CommandError::DartNotFound(dart))?;
                let shape = self.pieces[index]
                    .dart(dart)
                    .and_then(|d| self.pieces[index].dart_shape(d))
                    .ok_or(CommandError::DartNotFound(dart))?;
                let before = shape.size;
                let size = DartSize {
                    position,
                    width,
                    length,
                    angle,
                };
                let moved = same(size.width, before.width)
                    && same(size.length, before.length)
                    && same(size.angle, before.angle);
                self.change(index, |p| p.set_dart(dart, &shape.edge, size))
                    .map(|changed| {
                        changed.then_some(if moved {
                            "undo.moveDart"
                        } else {
                            "undo.changeDart"
                        })
                    })
            }
            Command::AddPleat {
                segment,
                position,
                kind,
                depth,
                length,
                reverse,
            } => {
                let index = self.piece_of_outline_segment(segment)?;
                let id = ids.pleat();
                let size = PleatSize {
                    kind,
                    position,
                    depth,
                    length,
                    reverse,
                };
                self.change(index, |p| {
                    p.add_pleat(id, segment, size, ids).map(|()| true)
                })?;
                Ok(Some("undo.addPleat"))
            }
            Command::SetPleat {
                pleat,
                position,
                kind,
                depth,
                length,
                reverse,
            } => {
                let index = self
                    .pieces
                    .iter()
                    .position(|p| p.pleat(pleat).is_some())
                    .ok_or(CommandError::PleatNotFound(pleat))?;
                let (_, before) = self.pieces[index]
                    .pleat(pleat)
                    .and_then(|p| self.pieces[index].pleat_size(p))
                    .ok_or(CommandError::PleatNotFound(pleat))?;
                let size = PleatSize {
                    kind,
                    position,
                    depth,
                    length,
                    reverse,
                };
                let moved = (size.kind, size.reverse) == (before.kind, before.reverse)
                    && same(size.depth, before.depth)
                    && same(size.length, before.length);
                self.change(index, |p| p.set_pleat(pleat, size, ids))
                    .map(|changed| {
                        changed.then_some(if moved {
                            "undo.movePleat"
                        } else {
                            "undo.changePleat"
                        })
                    })
            }
            Command::DeleteDartsAndPleats { darts, pleats } => {
                let dart_groups = group(&darts, |id| {
                    self.position(|p| p.dart(id).is_some())
                        .ok_or(CommandError::DartNotFound(id))
                })?;
                let pleat_groups = group(&pleats, |id| {
                    self.position(|p| p.pleat(id).is_some())
                        .ok_or(CommandError::PleatNotFound(id))
                })?;
                let (no_darts, no_pleats) = (BTreeSet::new(), BTreeSet::new());
                let pieces: BTreeSet<usize> = dart_groups
                    .keys()
                    .chain(pleat_groups.keys())
                    .copied()
                    .collect();
                let mut changed = false;
                for index in pieces {
                    let darts = dart_groups.get(&index).unwrap_or(&no_darts);
                    let pleats = pleat_groups.get(&index).unwrap_or(&no_pleats);
                    changed |= self.change(index, |p| p.delete_runs(darts, pleats))?;
                }
                Ok(
                    changed.then_some(match (darts.is_empty(), pleats.is_empty()) {
                        (false, false) => "undo.deleteDartsAndPleats",
                        (false, true) => {
                            plural(&dart_groups, "undo.deleteDart", "undo.deleteDarts")
                        }
                        _ => plural(&pleat_groups, "undo.deletePleat", "undo.deletePleats"),
                    }),
                )
            }
            other => unreachable!("not a dart or pleat command: {other:?}"),
        }
    }

    /// The index of the piece whose outline has the segment.
    fn piece_of_outline_segment(&self, segment: PointId) -> Result<usize, CommandError> {
        if let Some(index) = self
            .pieces
            .iter()
            .position(|p| p.segment_index(segment).is_some())
        {
            return Ok(index);
        }
        // A segment of an internal line is not an edge.
        Err(
            if self.pieces.iter().any(|p| p.segment(segment).is_some()) {
                CommandError::NotStraight
            } else {
                CommandError::SegmentNotFound(segment)
            },
        )
    }
}

/// The same number but for rounding (a value that the inspector read from a snapshot).
fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::SegmentKind;
    use crate::geometry::Point;
    use crate::piece::{Curve, Dart, PleatLine, PleatLineKind};
    use crate::{EdgeSpan, Engine, Snapshot};
    use serde_json::json;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn close(a: Point, b: Point) -> bool {
        a.distance(b) < 1e-9
    }

    /// A 300 × 200 mm rectangle: A(0, 0) B(300, 0) C(300, 200) D(0, 200), clockwise on the
    /// screen. The hem C → D runs from right to left; into the piece is up.
    fn engine() -> (Engine, PieceId, [PointId; 4]) {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        engine
            .apply(Command::AddPiece {
                points: vec![p(0.0, 0.0), p(300.0, 0.0), p(300.0, 200.0), p(0.0, 200.0)],
                name: "Piece".into(),
            })
            .unwrap();
        let piece = engine.pieces().next().unwrap();
        let ids: Vec<PointId> = piece.outline().iter().map(|s| s.start).collect();
        let id = piece.id();
        (engine, id, [ids[0], ids[1], ids[2], ids[3]])
    }

    fn add_dart(segment: PointId, position: f64, width: f64, length: f64) -> Command {
        Command::AddDart {
            segment,
            position,
            width,
            length,
            angle: 0.0,
        }
    }

    /// The seams of the darts and pleats (`Engine::sewn_seams`).
    fn run_seams(engine: &Engine) -> Vec<crate::SewnSeam> {
        engine
            .sewn_seams()
            .into_iter()
            .filter(crate::SewnSeam::is_run)
            .collect()
    }

    fn piece(engine: &Engine, id: PieceId) -> Piece {
        engine.piece(id).unwrap().clone()
    }

    /// The first dart of the piece: its points (the snapshot has its numbers).
    fn first_dart(engine: &Engine, id: PieceId) -> Dart {
        engine.piece(id).unwrap().darts()[0]
    }

    /// The lines of the first pleat of the piece: the kind and where each starts and ends.
    fn pleat_lines(engine: &Engine, id: PieceId) -> Vec<PleatLine> {
        let piece = engine.piece(id).unwrap();
        piece.pleat_shape(&piece.pleats()[0]).unwrap().lines
    }

    fn darts(snapshot: &Snapshot) -> &[DartSnapshot] {
        &snapshot.project.as_ref().unwrap().pieces[0].darts
    }

    fn pleats(snapshot: &Snapshot) -> &[PleatSnapshot] {
        &snapshot.project.as_ref().unwrap().pieces[0].pleats
    }

    /// Applies the command, checks its label, then undo (the project before) and redo (after).
    fn apply_and_check_undo(engine: &mut Engine, command: Command, label: &str) -> Snapshot {
        let before = engine.snapshot().project;
        let after = engine.apply(command).unwrap();
        assert_eq!(after.undo.as_deref(), Some(label));
        assert_ne!(after.project, before, "{label} changed the project");
        let undone = engine.apply(Command::Undo).unwrap();
        assert_eq!(undone.project, before, "undo of {label}");
        let redone = engine.apply(Command::Redo).unwrap();
        assert_eq!(redone.project, after.project, "redo of {label}");
        redone
    }

    #[test]
    fn a_dart_cuts_its_legs_into_the_outline() {
        let (mut engine, id, [a, b, c, d]) = engine();
        let snapshot =
            apply_and_check_undo(&mut engine, add_dart(c, 150.0, 20.0, 80.0), "undo.addDart");
        let [dart] = darts(&snapshot) else {
            panic!("one dart")
        };
        let shape = piece(&engine, id)
            .dart_shape(&first_dart(&engine, id))
            .unwrap();
        assert_eq!((shape.edge.from, shape.edge.to), (c, d));
        assert_eq!(dart.edge_length, 300.0);
        assert!((dart.position - 150.0).abs() < 1e-9);
        assert!((dart.width - 20.0).abs() < 1e-9);
        assert!((dart.length - 80.0).abs() < 1e-9);
        assert!(dart.angle.abs() < 1e-9);
        let piece = piece(&engine, id);
        let dart = piece.darts()[0];
        // C, start, apex, end, D: the legs are lines.
        let outline: Vec<PointId> = piece.outline().iter().map(|s| s.start).collect();
        assert_eq!(outline, [a, b, c, dart.start(), dart.apex(), dart.end(), d]);
        assert!(piece.outline().iter().all(|s| s.curve == Curve::Line));
        assert!(close(piece.point(dart.start()).unwrap(), p(160.0, 200.0)));
        assert!(close(piece.point(dart.end()).unwrap(), p(140.0, 200.0)));
        assert!(close(piece.point(dart.apex()).unwrap(), p(150.0, 120.0)));
        // The area: less the triangle of the dart (20 × 80 / 2).
        assert!(
            (snapshot.project.as_ref().unwrap().pieces[0].area - (60_000.0 - 800.0)).abs() < 1e-6
        );
        // Its legs are taken in, and sewn to each other: start → apex with end → apex.
        let taken = piece.taken_in();
        assert!(taken.contains(dart.start()) && taken.contains(dart.apex()));
        let hem = piece.sewn_edge(&EdgeSpan::new(id, c, d)).unwrap();
        assert_eq!(hem.runs.len(), 2, "the hem on each side of the dart");
        assert!((hem.length - 280.0).abs() < 1e-9);
        let seams = run_seams(&engine);
        assert_eq!(seams.len(), 1);
        assert_eq!(seams[0].a, EdgeSpan::new(id, dart.start(), dart.apex()));
        assert_eq!(seams[0].b, EdgeSpan::new(id, dart.apex(), dart.end()));
        assert!(!seams[0].reversed);
        assert_eq!(seams[0].b_start(), dart.end(), "start is sewn to end");
        assert!(engine.seams().is_empty(), "not a seam of the project");
    }

    #[test]
    fn a_dart_is_moved_resized_and_deleted_in_one_step_each() {
        let (mut engine, id, [_, _, c, d]) = engine();
        engine.apply(add_dart(c, 150.0, 20.0, 80.0)).unwrap();
        let dart = darts(&engine.snapshot())[0].id;
        let set = |position, width, length, angle| Command::SetDart {
            dart,
            position,
            width,
            length,
            angle,
        };
        let snapshot =
            apply_and_check_undo(&mut engine, set(100.0, 20.0, 80.0, 0.0), "undo.moveDart");
        assert!((darts(&snapshot)[0].position - 100.0).abs() < 1e-9);
        let snapshot = apply_and_check_undo(
            &mut engine,
            set(100.0, 30.0, 120.0, 20.0),
            "undo.changeDart",
        );
        let now = &darts(&snapshot)[0];
        assert!((now.width - 30.0).abs() < 1e-9 && (now.length - 120.0).abs() < 1e-9);
        assert!((now.angle - 20.0).abs() < 1e-9);
        // A positive angle turns the apex toward the edge's end (D, on the left).
        let apex = piece(&engine, id)
            .point(first_dart(&engine, id).apex())
            .unwrap();
        assert!(apex.x < 300.0 - 100.0);
        // The same numbers: no step.
        let revision = engine.revision();
        engine
            .apply(set(now.position, now.width, now.length, now.angle))
            .unwrap();
        assert_eq!(engine.revision(), revision);
        // Refused: off the edge, outside the piece, out of range. Nothing changes.
        let before = engine.snapshot();
        for (command, error) in [
            (set(5.0, 30.0, 80.0, 0.0), CommandError::NotOnSegment),
            (set(150.0, 30.0, 250.0, 0.0), CommandError::DartOutside),
            (
                set(150.0, 0.5, 80.0, 0.0),
                CommandError::DartValueNotValid(DartValue::Width),
            ),
            (
                set(150.0, 20.0, 2.0, 0.0),
                CommandError::DartValueNotValid(DartValue::Length),
            ),
            (
                set(150.0, 20.0, 80.0, 80.0),
                CommandError::DartValueNotValid(DartValue::Angle),
            ),
            (set(f64::NAN, 20.0, 80.0, 0.0), CommandError::NotOnSegment),
        ] {
            assert_eq!(engine.apply(command), Err(error));
        }
        assert_eq!(engine.snapshot(), before);
        // Deleted: the hem is one line again.
        let snapshot = apply_and_check_undo(
            &mut engine,
            Command::DeleteDartsAndPleats {
                darts: vec![dart],
                pleats: vec![],
            },
            "undo.deleteDart",
        );
        assert!(darts(&snapshot).is_empty());
        let piece = piece(&engine, id);
        assert_eq!(piece.outline().len(), 4);
        assert_eq!(piece.segment_end(c), Some(d));
        assert_eq!(
            engine.apply(Command::DeleteDartsAndPleats {
                darts: vec![dart],
                pleats: vec![],
            }),
            Err(CommandError::DartNotFound(dart))
        );
    }

    #[test]
    fn where_a_dart_cannot_go() {
        let (mut engine, id, [a, b, c, _]) = engine();
        engine
            .apply(Command::ConvertSegment {
                segment: a,
                kind: SegmentKind::Cubic,
            })
            .unwrap();
        let before = engine.snapshot();
        for (command, error) in [
            (add_dart(a, 150.0, 20.0, 80.0), CommandError::NotStraight),
            (add_dart(b, 10.0, 30.0, 80.0), CommandError::NotOnSegment),
            (add_dart(b, 100.0, 20.0, 400.0), CommandError::DartOutside),
            (
                add_dart(PointId(99), 100.0, 20.0, 80.0),
                CommandError::SegmentNotFound(PointId(99)),
            ),
        ] {
            assert_eq!(engine.apply(command), Err(error));
        }
        assert_eq!(engine.snapshot(), before);
        // Not on the legs of another dart.
        engine.apply(add_dart(c, 150.0, 20.0, 80.0)).unwrap();
        let dart = first_dart(&engine, id);
        assert_eq!(
            engine.apply(add_dart(dart.start(), 40.0, 10.0, 20.0)),
            Err(CommandError::OnDartOrPleat)
        );
        // A second dart on the edge beside it: its edge is from C to the first dart.
        engine.apply(add_dart(c, 70.0, 20.0, 80.0)).unwrap();
        let piece = piece(&engine, id);
        let second = piece.dart_shape(&piece.darts()[1]).unwrap();
        assert_eq!((second.edge.from, second.edge.to), (c, dart.start()));
        // Not on the fold segment; and the fold not on a leg.
        let (mut folded, _, [fa, fb, _, _]) = self::engine();
        folded.apply(Command::SetFold { segment: fb }).unwrap();
        assert_eq!(
            folded.apply(add_dart(fb, 100.0, 20.0, 80.0)),
            Err(CommandError::OnFoldSegment)
        );
        // On the full piece, the apex stays on the drawn half (the fold line is at x = 300).
        let toward_fold = |angle| Command::AddDart {
            segment: fa,
            position: 250.0,
            width: 20.0,
            length: 100.0,
            angle,
        };
        assert_eq!(
            folded.apply(toward_fold(60.0)),
            Err(CommandError::DartOutside)
        );
        folded.apply(toward_fold(20.0)).unwrap();
        let moved = folded.pieces().next().unwrap().darts()[0].id();
        assert_eq!(
            folded.apply(Command::SetDart {
                dart: moved,
                position: 250.0,
                width: 20.0,
                length: 100.0,
                angle: 60.0,
            }),
            Err(CommandError::DartOutside)
        );
        assert_eq!(
            engine.apply(Command::SetFold {
                segment: dart.apex()
            }),
            Err(CommandError::FoldNotValid)
        );
        let _ = id;
    }

    #[test]
    fn a_dart_follows_its_points_and_goes_when_they_are_out_of_order() {
        let (mut engine, id, [_, _, c, _]) = engine();
        engine.apply(add_dart(c, 150.0, 20.0, 80.0)).unwrap();
        let dart = first_dart(&engine, id);
        // The apex dragged: the dart's numbers follow.
        let snapshot = engine
            .apply(Command::SetPointPosition {
                point: dart.apex(),
                position: p(150.0, 100.0),
            })
            .unwrap();
        assert!((darts(&snapshot)[0].length - 100.0).abs() < 1e-9);
        // The whole piece moved: the same numbers.
        let all: Vec<PointId> = piece(&engine, id)
            .outline()
            .iter()
            .map(|s| s.start)
            .collect();
        let snapshot = engine
            .apply(Command::MovePoints {
                points: all,
                delta: p(40.0, -10.0),
            })
            .unwrap();
        assert!((darts(&snapshot)[0].length - 100.0).abs() < 1e-9);
        assert!((darts(&snapshot)[0].position - 150.0).abs() < 1e-9);
        // A point added on a leg: the dart goes, its points stay.
        let snapshot = engine
            .apply(Command::InsertPoint {
                segment: dart.start(),
                t: 0.5,
            })
            .unwrap();
        assert!(darts(&snapshot).is_empty());
        assert_eq!(piece(&engine, id).outline().len(), 8);
        assert!(run_seams(&engine).is_empty());
        // Undo: the dart is back.
        let snapshot = engine.apply(Command::Undo).unwrap();
        assert_eq!(darts(&snapshot).len(), 1);
        // Its apex deleted: the dart goes.
        let snapshot = engine
            .apply(Command::DeletePoints {
                points: vec![dart.apex()],
            })
            .unwrap();
        assert!(darts(&snapshot).is_empty());
    }

    #[test]
    fn notches_in_the_opening_go_to_its_ends() {
        let (mut engine, id, [_, _, c, d]) = engine();
        // At 145 mm (in the opening) and at 50 mm from C.
        for fraction in [145.0 / 300.0, 50.0 / 300.0] {
            engine
                .apply(Command::AddNotch {
                    segment: c,
                    fraction,
                })
                .unwrap();
        }
        engine.apply(add_dart(c, 150.0, 20.0, 80.0)).unwrap();
        let dart = first_dart(&engine, id);
        let piece = piece(&engine, id);
        let at = |i: usize| piece.notch_frame(&piece.notches()[i]).unwrap().0;
        assert!(close(at(0), p(160.0, 200.0)), "{:?}", at(0));
        assert!(close(at(1), p(250.0, 200.0)), "{:?}", at(1));
        assert!(
            piece
                .notches()
                .iter()
                .all(|n| n.segment() != dart.start() && n.segment() != dart.apex())
        );
        let _ = d;
    }

    #[test]
    fn a_seam_over_a_dart_skips_its_legs() {
        let (mut engine, id, [a, b, c, d]) = engine();
        engine
            .apply(Command::AddPiece {
                points: vec![
                    p(400.0, 0.0),
                    p(700.0, 0.0),
                    p(700.0, 200.0),
                    p(400.0, 200.0),
                ],
                name: "Piece".into(),
            })
            .unwrap();
        let other = engine.pieces().nth(1).unwrap();
        let (other_id, o) = (other.id(), other.outline()[0].start);
        let o2 = other.outline()[1].start;
        engine.apply(add_dart(c, 150.0, 20.0, 80.0)).unwrap();
        let dart = engine.piece(id).unwrap().darts()[0];
        // The hem with the dart sewn to the top of the other piece: allowed.
        engine
            .apply(Command::AddSeam {
                a: EdgeSpan::new(id, c, d),
                b: EdgeSpan::new(other_id, o, o2),
            })
            .unwrap();
        // The seam's length: the hem without the legs (280 mm).
        let seam = &engine.snapshot().project.unwrap().seams[0];
        assert!((seam.a.length - 280.0).abs() < 1e-9, "{}", seam.a.length);
        // A leg alone is sewn by its dart.
        assert_eq!(
            engine.apply(Command::AddSeam {
                a: EdgeSpan::new(id, dart.start(), dart.apex()),
                b: EdgeSpan::new(other_id, o2, other_id_point(&engine, other_id, 2)),
            }),
            Err(CommandError::SeamOnDart)
        );
        let _ = (a, b);
    }

    fn other_id_point(engine: &Engine, piece: PieceId, k: usize) -> PointId {
        engine.piece(piece).unwrap().outline()[k].start
    }

    #[test]
    fn knife_and_box_pleats_on_an_edge() {
        let (mut engine, id, [a, b, _, _]) = engine();
        // A knife pleat at the top (A → B, left to right), 20 mm deep, its middle at 100 mm.
        let snapshot = apply_and_check_undo(
            &mut engine,
            Command::AddPleat {
                segment: a,
                position: 100.0,
                kind: PleatKind::Knife,
                depth: 20.0,
                length: 120.0,
                reverse: false,
            },
            "undo.addPleat",
        );
        let [pleat] = pleats(&snapshot) else {
            panic!("one pleat")
        };
        assert_eq!(pleat.points.len(), 4);
        assert!((pleat.position - 100.0).abs() < 1e-9 && (pleat.depth - 20.0).abs() < 1e-9);
        let piece = piece(&engine, id);
        let xs: Vec<f64> = pleat
            .points
            .iter()
            .map(|&q| piece.point(q).unwrap().x)
            .collect();
        assert_eq!(xs, [70.0, 90.0, 110.0, 130.0]);
        // Q F M P: the fold line at F, the inner fold at M, the placement line at P, all down.
        let lines = pleat_lines(&engine, id);
        let kinds: Vec<(PleatLineKind, f64)> = lines.iter().map(|l| (l.kind, l.from.x)).collect();
        assert_eq!(
            kinds,
            [
                (PleatLineKind::Fold, 90.0),
                (PleatLineKind::Inner, 110.0),
                (PleatLineKind::Placement, 130.0)
            ]
        );
        assert!(lines.iter().all(|l| close(l.to, p(l.from.x, 120.0))));
        // The two layers are taken in; the top is sewn folded: F → M with P → M, Q → F with M → F.
        let [q, f, m, pp] = [
            pleat.points[0],
            pleat.points[1],
            pleat.points[2],
            pleat.points[3],
        ];
        let taken = piece.taken_in();
        assert!(
            taken.contains(f) && taken.contains(m) && !taken.contains(q) && !taken.contains(pp)
        );
        let seams = run_seams(&engine);
        let sides: Vec<(EdgeSpan, EdgeSpan)> = seams.iter().map(|s| (s.a, s.b)).collect();
        let span = |x, y| EdgeSpan::new(id, x, y);
        assert_eq!(sides, [(span(f, m), span(m, pp)), (span(q, f), span(f, m))]);
        assert_eq!(seams[0].b_start(), pp, "F is sewn to P");
        assert_eq!(seams[1].b_start(), m, "Q is sewn to M");
        // Reversed: P M F Q, the fold toward A.
        let pleat_id = pleat.id;
        let snapshot = apply_and_check_undo(
            &mut engine,
            Command::SetPleat {
                pleat: pleat_id,
                position: 100.0,
                kind: PleatKind::Knife,
                depth: 20.0,
                length: 120.0,
                reverse: true,
            },
            "undo.changePleat",
        );
        assert_eq!(pleats(&snapshot)[0].id, pleat_id);
        let lines: Vec<(PleatLineKind, f64)> = pleat_lines(&engine, id)
            .iter()
            .map(|l| (l.kind, l.from.x))
            .collect();
        assert_eq!(lines[0], (PleatLineKind::Fold, 110.0));
        assert_eq!(lines[2], (PleatLineKind::Placement, 70.0));
        // A box pleat: seven points, new ones, the same ID; fold lines but at its middle.
        let snapshot = apply_and_check_undo(
            &mut engine,
            Command::SetPleat {
                pleat: pleat_id,
                position: 150.0,
                kind: PleatKind::Box,
                depth: 15.0,
                length: 300.0,
                reverse: false,
            },
            "undo.changePleat",
        );
        let pleat = &pleats(&snapshot)[0];
        assert_eq!(
            (pleat.id, pleat.kind, pleat.points.len()),
            (pleat_id, PleatKind::Box, 7)
        );
        let piece = self::piece(&engine, id);
        let xs: Vec<f64> = pleat
            .points
            .iter()
            .map(|&q| piece.point(q).unwrap().x)
            .collect();
        assert_eq!(xs, [105.0, 120.0, 135.0, 150.0, 165.0, 180.0, 195.0]);
        let lines = pleat_lines(&engine, id);
        let mut at: Vec<f64> = lines.iter().map(|l| l.from.x).collect();
        at.sort_by(f64::total_cmp);
        assert_eq!(at, [105.0, 120.0, 135.0, 165.0, 180.0, 195.0]);
        // The lines stop before the hem: 300 mm asked, 200 − 2 there.
        assert!(lines.iter().all(|l| (l.to.y - 198.0).abs() < 1e-9));
        assert_eq!(pleat.length, 300.0);
        assert_eq!(run_seams(&engine).len(), 4);
        // Moved along the edge: "Move pleat". Deleted: the top is one line again.
        apply_and_check_undo(
            &mut engine,
            Command::SetPleat {
                pleat: pleat_id,
                position: 160.0,
                kind: PleatKind::Box,
                depth: 15.0,
                length: 300.0,
                reverse: false,
            },
            "undo.movePleat",
        );
        assert_eq!(
            engine.apply(Command::SetPleat {
                pleat: pleat_id,
                position: 20.0,
                kind: PleatKind::Box,
                depth: 15.0,
                length: 300.0,
                reverse: false,
            }),
            Err(CommandError::NotOnSegment)
        );
        apply_and_check_undo(
            &mut engine,
            Command::DeleteDartsAndPleats {
                darts: vec![],
                pleats: vec![pleat_id],
            },
            "undo.deletePleat",
        );
        let piece = self::piece(&engine, id);
        assert_eq!(piece.outline().len(), 4);
        assert_eq!(piece.segment_end(a), Some(b));
    }

    #[test]
    fn a_dart_and_a_pleat_are_deleted_in_one_step() {
        let (mut engine, id, [a, _, c, _]) = engine();
        engine.apply(add_dart(c, 150.0, 20.0, 80.0)).unwrap();
        engine
            .apply(Command::AddPleat {
                segment: a,
                position: 100.0,
                kind: PleatKind::Knife,
                depth: 20.0,
                length: 120.0,
                reverse: false,
            })
            .unwrap();
        let piece = piece(&engine, id);
        let (dart, pleat) = (piece.darts()[0].id(), piece.pleats()[0].id());
        let snapshot = apply_and_check_undo(
            &mut engine,
            Command::DeleteDartsAndPleats {
                darts: vec![dart],
                pleats: vec![pleat],
            },
            "undo.deleteDartsAndPleats",
        );
        assert!(darts(&snapshot).is_empty() && pleats(&snapshot).is_empty());
        assert_eq!(self::piece(&engine, id).outline().len(), 4);
        assert_eq!(
            engine.apply(Command::DeleteDartsAndPleats {
                darts: vec![],
                pleats: vec![pleat],
            }),
            Err(CommandError::PleatNotFound(pleat))
        );
    }

    #[test]
    fn unfold_gives_the_mirrored_half_its_darts_and_pleats() {
        let (mut engine, id, [a, b, c, _]) = engine();
        engine.apply(Command::SetFold { segment: b }).unwrap();
        engine.apply(add_dart(c, 150.0, 20.0, 80.0)).unwrap();
        engine
            .apply(Command::AddPleat {
                segment: a,
                position: 150.0,
                kind: PleatKind::Knife,
                depth: 20.0,
                length: 100.0,
                reverse: false,
            })
            .unwrap();
        // Folded: the seams of the darts and pleats, and their mirrors.
        assert_eq!(run_seams(&engine).len(), 6);
        assert!(run_seams(&engine)[1].a.mirrored);
        engine.apply(Command::Unfold { piece: id }).unwrap();
        let piece = piece(&engine, id);
        assert_eq!((piece.darts().len(), piece.pleats().len()), (2, 2));
        // The image of the knife pleat folds the other way.
        assert!(!piece.pleats()[0].reverse() && piece.pleats()[1].reverse());
        let shapes: Vec<_> = piece.dart_shapes().map(|(_, s)| s.size).collect();
        assert_eq!(shapes.len(), 2);
        assert!((shapes[1].width - 20.0).abs() < 1e-9 && (shapes[1].length - 80.0).abs() < 1e-9);
        assert_eq!(run_seams(&engine).len(), 6);
        // The mirrored dart's apex is the image of the first one's across x = 300.
        let apexes: Vec<Point> = piece
            .darts()
            .iter()
            .map(|d| piece.point(d.apex()).unwrap())
            .collect();
        assert!(
            close(apexes[1], p(600.0 - apexes[0].x, apexes[0].y)),
            "{apexes:?}"
        );
    }

    #[test]
    fn darts_and_pleats_are_hit_at_their_lines_and_their_images() {
        let (mut engine, id, [a, b, c, _]) = engine();
        engine.apply(add_dart(c, 150.0, 20.0, 80.0)).unwrap();
        engine
            .apply(Command::AddPleat {
                segment: a,
                position: 100.0,
                kind: PleatKind::Knife,
                depth: 20.0,
                length: 120.0,
                reverse: false,
            })
            .unwrap();
        let piece = piece(&engine, id);
        let dart = crate::Run::Dart(piece.darts()[0].id());
        let pleat = crate::Run::Pleat(piece.pleats()[0].id());
        let hit = |engine: &Engine, x: f64, y: f64| engine.run_at(p(x, y), 3.0).map(|h| h.run);
        // The dart's centre line goes from (150, 200) up to (150, 120).
        assert_eq!(hit(&engine, 152.0, 160.0), Some(dart));
        assert_eq!(hit(&engine, 160.0, 160.0), None);
        // The pleat's fold line at x = 90, from the top down 120 mm.
        assert_eq!(hit(&engine, 91.0, 60.0), Some(pleat));
        assert_eq!(engine.run_at(p(f64::NAN, 60.0), 3.0), None);
        // Folded along B -> C (x = 300): the images are in the geometry and give the real ones.
        engine.apply(Command::SetFold { segment: b }).unwrap();
        assert_eq!(hit(&engine, 452.0, 160.0), Some(dart));
        assert_eq!(hit(&engine, 509.0, 60.0), Some(pleat));
        let geometry = engine.piece(id).unwrap().geometry();
        let mirrored = |flags: Vec<bool>| flags == [false, true];
        assert!(mirrored(
            geometry.darts.iter().map(|d| d.mirrored).collect()
        ));
        assert!(mirrored(
            geometry.pleats.iter().map(|q| q.mirrored).collect()
        ));
        assert!(close(geometry.darts[1].apex, p(450.0, 120.0)));
    }

    #[test]
    fn the_images_of_a_piece_are_kept_until_it_changes() {
        let (mut engine, id, [_, _, c, _]) = engine();
        engine.apply(add_dart(c, 150.0, 20.0, 80.0)).unwrap();
        let first = engine.run_images(id).unwrap();
        assert!(Arc::ptr_eq(&first, &engine.run_images(id).unwrap()));
        let dart = first.darts[0].dart;
        engine
            .apply(Command::SetDart {
                dart,
                position: 100.0,
                width: 20.0,
                length: 80.0,
                angle: 0.0,
            })
            .unwrap();
        let moved = engine.run_images(id).unwrap();
        assert!(!Arc::ptr_eq(&first, &moved));
        assert!(close(moved.darts[0].apex, p(200.0, 120.0)));
    }

    /// A version 12 file: a piece with a dart on its hem and a knife pleat on its top.
    const VERSION_12: &str = r#"{
  "format": "toile",
  "version": 12,
  "nextId": 16,
  "project": {
    "name": "Dart and pleat",
    "pieces": [
      {
        "id": 1,
        "name": "Skirt",
        "points": {
          "2": { "x": 0.0, "y": 0.0 },
          "3": { "x": 300.0, "y": 0.0 },
          "4": { "x": 300.0, "y": 200.0 },
          "5": { "x": 0.0, "y": 200.0 },
          "6": { "x": 160.0, "y": 200.0 },
          "7": { "x": 150.0, "y": 120.0 },
          "8": { "x": 140.0, "y": 200.0 },
          "10": { "x": 70.0, "y": 0.0 },
          "11": { "x": 90.0, "y": 0.0 },
          "12": { "x": 110.0, "y": 0.0 },
          "13": { "x": 130.0, "y": 0.0 }
        },
        "outline": [
          { "start": 2, "curve": { "type": "line" } },
          { "start": 10, "curve": { "type": "line" } },
          { "start": 11, "curve": { "type": "line" } },
          { "start": 12, "curve": { "type": "line" } },
          { "start": 13, "curve": { "type": "line" } },
          { "start": 3, "curve": { "type": "line" } },
          { "start": 4, "curve": { "type": "line" } },
          { "start": 6, "curve": { "type": "line" } },
          { "start": 7, "curve": { "type": "line" } },
          { "start": 8, "curve": { "type": "line" } },
          { "start": 5, "curve": { "type": "line" } }
        ],
        "darts": [{ "id": 9, "start": 6, "apex": 7, "end": 8 }],
        "pleats": [{ "id": 14, "kind": "knife", "points": [10, 11, 12, 13], "length": 120.0 }]
      }
    ]
  }
}"#;

    #[test]
    fn the_version_12_file_opens_with_its_dart_and_pleat() {
        let mut engine = Engine::new();
        let snapshot = engine.load(VERSION_12.as_bytes()).unwrap();
        let dart = &darts(&snapshot)[0];
        let apex = engine.pieces().next().unwrap().darts()[0].apex();
        assert_eq!((dart.id, apex), (DartId(9), PointId(7)));
        assert!((dart.width - 20.0).abs() < 1e-9 && (dart.length - 80.0).abs() < 1e-9);
        let pleat = &pleats(&snapshot)[0];
        assert_eq!((pleat.kind, pleat.reverse), (PleatKind::Knife, false));
        assert!((pleat.depth - 20.0).abs() < 1e-9 && (pleat.position - 100.0).abs() < 1e-9);
        assert_eq!(run_seams(&engine).len(), 3);
        // Saved again: the same darts and pleats; "reverse" only when true.
        let file: serde_json::Value = serde_json::from_slice(&engine.save().unwrap()).unwrap();
        assert_eq!(file["version"], json!(crate::FILE_VERSION));
        let piece = &file["project"]["pieces"][0];
        assert_eq!(
            piece["darts"],
            json!([{ "id": 9, "start": 6, "apex": 7, "end": 8 }])
        );
        assert_eq!(
            piece["pleats"],
            json!([{ "id": 14, "kind": "knife", "points": [10, 11, 12, 13], "length": 120.0 }])
        );
        // New IDs start after the file's.
        engine
            .apply(add_dart(PointId(3), 100.0, 20.0, 60.0))
            .unwrap();
        assert!(engine.pieces().next().unwrap().darts()[1].id().0 >= 16);
        // Damaged: points out of order, a point in two, the wrong count, a bad length, an ID twice,
        // an unknown kind, a fold on a leg.
        for (from, to) in [
            (
                r#""start": 6, "apex": 7, "end": 8"#,
                r#""start": 7, "apex": 6, "end": 8"#,
            ),
            (
                r#""start": 6, "apex": 7, "end": 8"#,
                r#""start": 10, "apex": 11, "end": 12"#,
            ),
            (r#""points": [10, 11, 12, 13]"#, r#""points": [10, 11, 12]"#),
            (r#""kind": "knife""#, r#""kind": "box""#),
            (r#""length": 120.0"#, r#""length": -1.0"#),
            (r#""id": 14"#, r#""id": 9"#),
            (r#""kind": "knife""#, r#""kind": "accordion""#),
            // A fold line on a leg.
            (r#""darts": [{"#, r#""fold": 6, "darts": [{"#),
        ] {
            let text = VERSION_12.replace(from, to);
            assert_ne!(text, VERSION_12);
            assert!(
                matches!(
                    Engine::new().load(text.as_bytes()),
                    Err(crate::LoadError::Damaged(_))
                ),
                "{to}"
            );
        }
    }

    /// A version 25 file (v2 ticket 24): a pleat that is pressed. Keep this test (add a
    /// migration step instead of changing it).
    #[test]
    fn a_pressed_pleat_goes_through_a_save_and_load() {
        let pressed = VERSION_12
            .replace(r#""version": 12"#, r#""version": 25"#)
            .replace(r#""length": 120.0"#, r#""length": 120.0, "pressed": true"#);
        let mut engine = Engine::new();
        engine.load(pressed.as_bytes()).unwrap();
        assert!(engine.pieces().next().unwrap().pleats()[0].pressed());
        let file: serde_json::Value = serde_json::from_slice(&engine.save().unwrap()).unwrap();
        assert_eq!(file["version"], json!(crate::document::FILE_VERSION));
        assert_eq!(
            file["project"]["pieces"][0]["pleats"][0]["pressed"],
            json!(true)
        );
        // An older file: its pleats are not pressed, and the field is not written.
        engine.load(VERSION_12.as_bytes()).unwrap();
        assert!(!engine.pieces().next().unwrap().pleats()[0].pressed());
        let file: serde_json::Value = serde_json::from_slice(&engine.save().unwrap()).unwrap();
        assert_eq!(
            file["project"]["pieces"][0]["pleats"][0].get("pressed"),
            None
        );
    }

    #[test]
    fn an_older_file_opens_without_darts_and_pleats() {
        // A version 11 file: the piece without "darts" and "pleats" (its points stay).
        let old = VERSION_12
            .replace(r#""version": 12"#, r#""version": 11"#)
            .replace(
                ",\n        \"darts\": [{ \"id\": 9, \"start\": 6, \"apex\": 7, \"end\": 8 }],\n        \"pleats\": [{ \"id\": 14, \"kind\": \"knife\", \"points\": [10, 11, 12, 13], \"length\": 120.0 }]",
                "",
            );
        assert!(!old.contains("\"darts\"") && !old.contains("\"pleats\""));
        let mut engine = Engine::new();
        let snapshot = engine.load(old.as_bytes()).unwrap();
        assert!(darts(&snapshot).is_empty() && pleats(&snapshot).is_empty());
        assert_eq!(snapshot.project.unwrap().pieces[0].point_count, 11);
        let file: serde_json::Value = serde_json::from_slice(&engine.save().unwrap()).unwrap();
        assert_eq!(file["version"], json!(crate::FILE_VERSION));
        assert!(file["project"]["pieces"][0].get("darts").is_none());
    }
}
