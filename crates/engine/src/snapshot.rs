use serde::Serialize;

use crate::id::PieceId;

/// What the frontend shows: a read-only copy of the engine state after a command.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// Increases by one for each command that changes the state.
    pub revision: u64,
    /// The open project. `None` until the first `NewProject`.
    pub project: Option<ProjectSnapshot>,
    /// What `Undo` reverts ("Add piece"), or `None` if there is nothing to undo.
    pub undo: Option<String>,
    /// What `Redo` does again, or `None` if there is nothing to redo.
    pub redo: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSnapshot {
    pub name: String,
    pub piece_count: usize,
    /// In drawing order: the last piece is on top.
    pub pieces: Vec<PieceSnapshot>,
}

/// One piece as the pieces list and the inspector show it. Lengths in mm, area in mm².
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PieceSnapshot {
    pub id: PieceId,
    pub name: String,
    /// The number of outline points.
    pub point_count: usize,
    /// The size of the bounding box.
    pub width: f64,
    pub height: f64,
    pub area: f64,
    /// The length of the outline.
    pub perimeter: f64,
}
