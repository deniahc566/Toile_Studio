//! Gestures: many edits, one undo step.
//!
//! A drag changes the project live: each pointer move is a command, and the frontend draws the
//! new geometry (the inspector, the 3D cloth in ticket 19). But the whole drag is one undo step.
//! So the frontend sends `BeginGesture`, then the edits, then `CommitGesture`:
//!
//! - `BeginGesture` keeps a copy of the project (cheap: the pieces are shared `Arc`s).
//! - An edit in a gesture changes the project and the revision as usual, but the history records
//!   nothing.
//! - `CommitGesture` records one undo step: the project before the gesture, with the label of the
//!   first edit that changed something ("Move point"). If the project is the same as before
//!   (a drag back to the start), there is no step.
//! - `CancelGesture` (Esc) puts back the copy. No step.
//! - `Undo` and `Redo` commit an open gesture first; `NewProject` drops it; `BeginGesture`
//!   commits the one before.
//!
//! IDs that the gesture used (an added point) are not given again after a cancel: the ID counter
//! is outside the project.

use std::sync::Arc;

use crate::Engine;
use crate::error::CommandError;
use crate::history::ChangedDesigns;
use crate::project::Project;

#[derive(Debug)]
pub(crate) struct Gesture {
    /// The project at `BeginGesture`.
    base: Project,
    /// The size gaps of the pattern at `BeginGesture`: the snapshots of the gesture show them
    /// (v2 ticket 33).
    pub(crate) gaps: Vec<crate::SizeGap>,
    /// The label of the first edit in the gesture that changed the project.
    label: Option<&'static str>,
}

impl Engine {
    /// Starts a gesture (after committing an open one). True if the state changed.
    pub(crate) fn begin_gesture(&mut self) -> Result<bool, CommandError> {
        let base = self.project.clone().ok_or(CommandError::NoProject)?;
        let committed = self.commit_gesture();
        let gaps = (base.grading_snapshot(None)).map_or_else(Vec::new, |g| g.gaps);
        self.gesture = Some(Gesture {
            base,
            gaps,
            label: None,
        });
        Ok(committed)
    }

    /// Ends the open gesture with one undo step for its edits. True if it recorded a step.
    pub(crate) fn commit_gesture(&mut self) -> bool {
        let (Some(gesture), Some(project)) = (self.gesture.take(), &mut self.project) else {
            return false;
        };
        if same(project, &gesture.base) {
            // No step: a design that the drag took off its template is on it again (v2 ticket 15).
            let mut back = false;
            for design in &mut project.designs {
                if let Some(old) = gesture.base.designs.iter().find(|d| d.id == design.id) {
                    back |= design.detached != old.detached;
                    design.detached = old.detached;
                    design.grading.clone_from(&old.grading);
                }
            }
            // The sizes that it took with it go too (v2 ticket 33).
            if back {
                project.pieces.clone_from(&gesture.base.pieces);
                self.resize();
            }
            return back;
        }
        let designs = ChangedDesigns::between(&gesture.base, project);
        self.history
            .record(gesture.label.unwrap_or("undo.edit"), gesture.base, designs);
        true
    }

    /// Ends the open gesture and puts back the project as it was at its start. True if the
    /// project changed.
    pub(crate) fn cancel_gesture(&mut self) -> bool {
        let (Some(gesture), Some(project)) = (self.gesture.take(), &mut self.project) else {
            return false;
        };
        if same(project, &gesture.base) && project.designs == gesture.base.designs {
            return false;
        }
        *project = gesture.base;
        self.resize();
        true
    }

    /// Records an edit that changed the project: an undo step, or in a gesture only its label.
    pub(crate) fn record(&mut self, label: &'static str, before: Project) {
        match &mut self.gesture {
            Some(gesture) => {
                gesture.label.get_or_insert(label);
            }
            None => {
                let after = self.project.as_ref().expect("a project that changed");
                let designs = ChangedDesigns::between(&before, after);
                self.history.record(label, before, designs);
            }
        }
    }
}

/// True if two projects have the same content. Unchanged pieces are the same `Arc`.
fn same(a: &Project, b: &Project) -> bool {
    // True if the edits took the design of the piece off its template.
    let detached = |piece| {
        (a.designs.iter())
            .filter(|d| d.pieces.iter().any(|p| p.piece == piece))
            .any(|d| (b.designs.iter()).any(|old| old.id == d.id && old.detached != d.detached))
    };
    a.name == b.name
        && a.seams == b.seams
        && a.fabrics == b.fabrics
        && a.pieces.len() == b.pieces.len()
        && a.pieces.iter().zip(&b.pieces).all(|(x, y)| {
            // The sizes that a drag took from a template do not count.
            Arc::ptr_eq(x, y) || x == y || detached(x.id()) && x.same_but_new_sizes(y)
        })
        && a.same_decorations(b)
}

#[cfg(test)]
mod tests {
    use crate::geometry::Point;
    use crate::{Command, Engine, Piece, PointId};

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn engine() -> (Engine, PointId) {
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
        let b = engine.pieces().next().unwrap().outline()[1].start;
        (engine, b)
    }

    fn position(engine: &Engine, id: PointId) -> Point {
        engine.pieces().find_map(|piece| piece.point(id)).unwrap()
    }

    fn model(engine: &Engine) -> Vec<Piece> {
        engine.pieces().cloned().collect()
    }

    fn step(points: Vec<PointId>, dx: f64) -> Command {
        Command::MovePoints {
            points,
            delta: p(dx, 0.0),
        }
    }

    #[test]
    fn a_drag_is_live_and_one_undo_step() {
        let (mut engine, b) = engine();
        let before = model(&engine);
        let revision = engine.revision();
        let begun = engine.apply(Command::BeginGesture).unwrap();
        assert_eq!(begun.revision, revision, "begin changes nothing");
        for i in 1..=5 {
            let snapshot = engine.apply(step(vec![b], 2.0)).unwrap();
            // Live: the snapshot and the pieces follow each move.
            assert_eq!(position(&engine, b), p(100.0 + 2.0 * i as f64, 0.0));
            assert_eq!(snapshot.revision, revision + i);
            assert_eq!(
                snapshot.undo.as_deref(),
                Some("undo.addPiece"),
                "no step yet"
            );
        }
        let committed = engine.apply(Command::CommitGesture).unwrap();
        assert_eq!(committed.undo.as_deref(), Some("undo.movePoint"));
        assert_eq!(committed.revision, revision + 6);
        let after = model(&engine);
        engine.apply(Command::Undo).unwrap();
        assert_eq!(model(&engine), before, "one undo goes back before the drag");
        assert_eq!(engine.snapshot().undo.as_deref(), Some("undo.addPiece"));
        engine.apply(Command::Redo).unwrap();
        assert_eq!(model(&engine), after);
    }

    #[test]
    fn cancel_puts_back_the_project() {
        let (mut engine, b) = engine();
        let before = model(&engine);
        engine.apply(Command::BeginGesture).unwrap();
        engine.apply(step(vec![b], 7.0)).unwrap();
        engine
            .apply(Command::InsertPoint { segment: b, t: 0.5 })
            .unwrap();
        let inserted = engine.pieces().next().unwrap().outline()[2].start;
        let revision = engine.revision();
        let cancelled = engine.apply(Command::CancelGesture).unwrap();
        assert_eq!(model(&engine), before);
        assert_eq!(cancelled.revision, revision + 1);
        assert_eq!(cancelled.undo.as_deref(), Some("undo.addPiece"));
        assert_eq!(cancelled.redo, None);
        // The point ID of the cancelled insert is not given again.
        engine
            .apply(Command::InsertPoint { segment: b, t: 0.5 })
            .unwrap();
        assert!(engine.pieces().next().unwrap().outline()[2].start.0 > inserted.0);
        // Nothing open: commit and cancel do nothing.
        let snapshot = engine.snapshot();
        assert_eq!(engine.apply(Command::CommitGesture).unwrap(), snapshot);
        assert_eq!(engine.apply(Command::CancelGesture).unwrap(), snapshot);
    }

    #[test]
    fn a_gesture_back_to_the_start_or_without_edits_makes_no_step() {
        let (mut engine, b) = engine();
        engine.apply(Command::BeginGesture).unwrap();
        engine.apply(step(vec![b], 5.0)).unwrap();
        engine.apply(step(vec![b], -5.0)).unwrap();
        let revision = engine.revision();
        let snapshot = engine.apply(Command::CommitGesture).unwrap();
        assert_eq!(snapshot.undo.as_deref(), Some("undo.addPiece"));
        assert_eq!(snapshot.revision, revision);
        engine.apply(Command::BeginGesture).unwrap();
        engine.apply(Command::CommitGesture).unwrap();
        assert_eq!(engine.history.len(), (1, 0));
    }

    #[test]
    fn a_refused_edit_in_a_gesture_keeps_the_gesture() {
        let (mut engine, b) = engine();
        engine.apply(Command::BeginGesture).unwrap();
        engine.apply(step(vec![b], 10.0)).unwrap();
        // B onto A: refused, B stays at the last good position.
        assert!(
            engine
                .apply(Command::SetPointPosition {
                    point: b,
                    position: p(0.0, 0.0)
                })
                .is_err()
        );
        assert_eq!(position(&engine, b), p(110.0, 0.0));
        engine.apply(step(vec![b], 10.0)).unwrap();
        engine.apply(Command::CommitGesture).unwrap();
        assert_eq!(position(&engine, b), p(120.0, 0.0));
        engine.apply(Command::Undo).unwrap();
        assert_eq!(position(&engine, b), p(100.0, 0.0));
    }

    #[test]
    fn undo_commits_an_open_gesture_and_new_project_drops_it() {
        let (mut engine, b) = engine();
        engine.apply(Command::BeginGesture).unwrap();
        engine.apply(step(vec![b], 10.0)).unwrap();
        let undone = engine.apply(Command::Undo).unwrap();
        assert_eq!(position(&engine, b), p(100.0, 0.0));
        assert_eq!(undone.redo.as_deref(), Some("undo.movePoint"));
        // The gesture is closed: the next move is its own step.
        engine.apply(step(vec![b], 1.0)).unwrap();
        assert_eq!(engine.history.len(), (2, 0));
        // A second BeginGesture commits the first.
        engine.apply(Command::BeginGesture).unwrap();
        engine.apply(step(vec![b], 1.0)).unwrap();
        engine.apply(Command::BeginGesture).unwrap();
        assert_eq!(engine.history.len(), (3, 0));
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        assert!(engine.gesture.is_none());
        let mut empty = Engine::new();
        assert_eq!(
            empty.apply(Command::BeginGesture),
            Err(crate::CommandError::NoProject)
        );
    }

    #[test]
    fn a_gesture_that_only_changes_the_fabrics_is_a_step_and_can_cancel() {
        let (mut engine, _) = engine();
        engine.apply(Command::BeginGesture).unwrap();
        engine
            .apply(Command::AddFabric {
                preset: "denim".to_owned(),
                name: "Denim".into(),
                pieces: vec![],
            })
            .unwrap();
        engine.apply(Command::CancelGesture).unwrap();
        assert!(engine.project.as_ref().unwrap().fabrics.is_empty());
        assert_eq!(engine.history.len(), (1, 0));
        engine.apply(Command::BeginGesture).unwrap();
        engine
            .apply(Command::AddFabric {
                preset: "denim".to_owned(),
                name: "Denim".into(),
                pieces: vec![],
            })
            .unwrap();
        engine.apply(Command::CommitGesture).unwrap();
        assert_eq!(engine.history.len(), (2, 0));
        engine.apply(Command::Undo).unwrap();
        assert!(engine.project.as_ref().unwrap().fabrics.is_empty());
    }
}
