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
mod project;
mod snapshot;

pub use command::Command;
pub use snapshot::{ProjectSnapshot, Snapshot};

use project::Project;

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
        let project = snapshot.project.expect("a project after NewProject");
        assert_eq!(project.piece_count, 0);
        assert_eq!(project.name, project::DEFAULT_NAME);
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
