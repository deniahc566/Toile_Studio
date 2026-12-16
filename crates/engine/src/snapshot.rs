use serde::Serialize;

/// What the frontend shows: a read-only copy of the engine state after a command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// Increases by one for each command that the engine applies.
    pub revision: u64,
    /// The open project. `None` until the first `NewProject`.
    pub project: Option<ProjectSnapshot>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSnapshot {
    pub name: String,
    pub piece_count: usize,
}
