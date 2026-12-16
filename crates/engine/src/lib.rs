//! The Toile engine: the one API for every frontend.
//!
//! A frontend sends a [`Command`] to [`Engine::apply`] and draws its interface from the
//! [`Snapshot`] that comes back. Every change to the project goes through a command, so
//! undo, redo and autosave can work on commands later.
//!
//! This crate is pure Rust: no web, GPU or file system code. `toile-web` is the bridge to
//! JavaScript. The serde shape of `Command` and `Snapshot` is the wire format; the tests at
//! the end of this file pin it.

mod command;
pub mod geometry;
mod project;
mod sample;
mod snapshot;

pub use command::Command;
pub use snapshot::{ProjectSnapshot, Snapshot};

use geometry::Path;
use project::Project;
use std::sync::LazyLock;

/// The sample piece of ticket 02. Ticket 03 removes it.
static SAMPLE_OUTLINE: LazyLock<Path> = LazyLock::new(sample::bodice_front);

/// The state of one Toile session: the open project, if there is one.
#[derive(Debug, Default)]
pub struct Engine {
    project: Option<Project>,
    revision: u64,
}

impl Engine {
    /// An engine with no open project.
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies one command and returns the snapshot after it.
    pub fn apply(&mut self, command: Command) -> Snapshot {
        match command {
            Command::NewProject => self.project = Some(Project::new()),
        }
        self.revision += 1;
        self.snapshot()
    }

    /// The current state, as the frontend shows it.
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            revision: self.revision,
            project: self.project.as_ref().map(Project::snapshot),
        }
    }

    /// Increases by one for each command. A view that caches drawing data compares it.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The closed outlines of the pieces, in millimetres, for the 2D pattern view.
    ///
    /// For now this is one sample piece, with or without a project (ticket 02). Ticket 03
    /// gives the outlines of the project's pieces here instead.
    pub fn piece_outlines(&self) -> impl Iterator<Item = &Path> {
        std::iter::once(&*SAMPLE_OUTLINE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use project::Piece;
    use serde_json::json;

    #[test]
    fn a_new_engine_has_no_project() {
        let engine = Engine::new();
        assert_eq!(
            engine.snapshot(),
            Snapshot {
                revision: 0,
                project: None
            }
        );
    }

    #[test]
    fn new_project_gives_an_empty_project() {
        let mut engine = Engine::new();
        let snapshot = engine.apply(Command::NewProject);
        assert_eq!(snapshot.revision, 1);
        assert_eq!(engine.revision(), 1);
        let project = snapshot.project.expect("a project after NewProject");
        assert_eq!(project.piece_count, 0);
        assert_eq!(project.name, project::DEFAULT_NAME);
    }

    #[test]
    fn the_pattern_view_gets_one_closed_sample_outline() {
        let engine = Engine::new();
        let outlines: Vec<&Path> = engine.piece_outlines().collect();
        assert_eq!(outlines.len(), 1);
        assert!(outlines[0].closed);
        let bounds = outlines[0].bounds();
        assert!(
            bounds.width() > 100.0 && bounds.height() > 100.0,
            "{bounds:?}"
        );
    }

    #[test]
    fn apply_returns_the_same_snapshot_as_snapshot() {
        let mut engine = Engine::new();
        let returned = engine.apply(Command::NewProject);
        assert_eq!(returned, engine.snapshot());
    }

    #[test]
    fn new_project_replaces_the_open_project() {
        let mut engine = Engine::new();
        engine.apply(Command::NewProject);
        engine
            .project
            .as_mut()
            .unwrap()
            .pieces
            .push(Piece::default());
        assert_eq!(engine.snapshot().project.unwrap().piece_count, 1);

        let snapshot = engine.apply(Command::NewProject);
        assert_eq!(snapshot.revision, 2);
        assert_eq!(snapshot.project.unwrap().piece_count, 0);
    }

    // The wire format. If one of these tests fails, also change the TypeScript types in
    // crates/web/src/lib.rs.

    #[test]
    fn command_wire_format() {
        let command: Command = serde_json::from_value(json!({ "type": "newProject" })).unwrap();
        assert_eq!(command, Command::NewProject);
        assert_eq!(
            serde_json::to_value(Command::NewProject).unwrap(),
            json!({ "type": "newProject" })
        );
        assert!(serde_json::from_value::<Command>(json!({ "type": "makeCoffee" })).is_err());
    }

    #[test]
    fn snapshot_wire_format() {
        let mut engine = Engine::new();
        assert_eq!(
            serde_json::to_value(engine.snapshot()).unwrap(),
            json!({ "revision": 0, "project": null })
        );
        engine.apply(Command::NewProject);
        assert_eq!(
            serde_json::to_value(engine.snapshot()).unwrap(),
            json!({ "revision": 1, "project": { "name": "Untitled", "pieceCount": 0 } })
        );
    }
}
