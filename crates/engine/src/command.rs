use serde::{Deserialize, Serialize};

use crate::geometry::Point;
use crate::id::PieceId;

/// A request from the frontend to change the engine state.
///
/// Wire format (JSON or a JS object): `{ "type": "<camelCase variant>", ...fields }`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Command {
    /// Close the open project, if there is one, and open an empty project. This also clears
    /// the undo history.
    NewProject,
    /// Give the open project a new name. Spaces at the two ends are removed; the name cannot be
    /// empty. (To open a project file, see `Engine::load`: it is not a command.)
    RenameProject { name: String },
    /// Add a piece with a straight closed outline through `points` (mm), in this order. Do not
    /// repeat the first point at the end. The engine names it "Piece 1", "Piece 2" …
    AddPiece { points: Vec<Point> },
    /// Give a piece a new name. Spaces at the two ends are removed; the name cannot be empty.
    RenamePiece { piece: PieceId, name: String },
    /// Delete pieces (one undo step for all of them).
    DeletePieces { pieces: Vec<PieceId> },
    /// Go back one change. Does nothing if there is nothing to undo.
    Undo,
    /// Do again the change that the last undo reverted. Does nothing if there is nothing to redo.
    Redo,
}
