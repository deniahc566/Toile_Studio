//! The mesh edge length of a piece (ticket 11): the target length of the edges of its triangle
//! mesh, in mm. It is saved with the piece and changed with [`Command::SetMeshEdgeLength`](crate::Command::SetMeshEdgeLength)
//! (one undo step). The mesh itself is not in the project: `toile-mesher` makes it from the piece
//! outline and this length, and the app keeps it in a cache (derived data, not saved, not in
//! undo).
//!
//! A smaller length gives more triangles: more drape detail, a slower simulation. The value is
//! what CLO calls "particle distance"; Toile says "mesh edge length".

use std::sync::Arc;

use crate::error::CommandError;
use crate::id::PieceId;
use crate::project::Project;

/// The mesh edge length of a new piece, and of a piece from a file without one, in mm.
pub const DEFAULT_MESH_EDGE_LENGTH: f64 = 20.0;
/// The smallest mesh edge length, in mm.
pub const MIN_MESH_EDGE_LENGTH: f64 = 5.0;
/// The largest mesh edge length, in mm.
pub const MAX_MESH_EDGE_LENGTH: f64 = 100.0;

/// The serde default of `Piece::mesh_edge_length` (files of version 1 have no value).
pub(crate) fn default_mesh_edge_length() -> f64 {
    DEFAULT_MESH_EDGE_LENGTH
}

/// True if `length` is a mesh edge length that a piece can have.
pub(crate) fn is_valid_mesh_edge_length(length: f64) -> bool {
    length.is_finite() && (MIN_MESH_EDGE_LENGTH..=MAX_MESH_EDGE_LENGTH).contains(&length)
}

impl Project {
    /// [`Command::SetMeshEdgeLength`](crate::Command::SetMeshEdgeLength): one undo step for all the pieces. `None` if no piece
    /// changed.
    pub(crate) fn set_mesh_edge_length(
        &mut self,
        pieces: &[PieceId],
        length: f64,
    ) -> Result<Option<&'static str>, CommandError> {
        if !is_valid_mesh_edge_length(length) {
            return Err(CommandError::MeshEdgeLengthNotValid);
        }
        let mut indices = Vec::with_capacity(pieces.len());
        for &id in pieces {
            let index = self
                .pieces
                .iter()
                .position(|p| p.id() == id)
                .ok_or(CommandError::PieceNotFound(id))?;
            indices.push(index);
        }
        let mut changed = false;
        for index in indices {
            if self.pieces[index].mesh_edge_length() != length {
                Arc::make_mut(&mut self.pieces[index]).set_mesh_edge_length(length);
                changed = true;
            }
        }
        Ok(changed.then_some("undo.changeMeshEdgeLength"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Command;
    use crate::geometry::Point;
    use crate::{Engine, Piece};

    fn engine_with_two_pieces() -> (Engine, PieceId, PieceId) {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        for x in [0.0, 200.0] {
            engine
                .apply(Command::AddPiece {
                    points: vec![
                        Point::new(x, 0.0),
                        Point::new(x + 100.0, 0.0),
                        Point::new(x + 100.0, 50.0),
                    ],
                    name: "Piece".into(),
                })
                .unwrap();
        }
        let ids: Vec<PieceId> = engine.pieces().map(Piece::id).collect();
        (engine, ids[0], ids[1])
    }

    fn lengths(engine: &Engine) -> Vec<f64> {
        engine.pieces().map(Piece::mesh_edge_length).collect()
    }

    #[test]
    fn a_new_piece_has_the_default_length() {
        let (engine, _, _) = engine_with_two_pieces();
        assert_eq!(lengths(&engine), [20.0, 20.0]);
        let snapshot = engine.snapshot();
        assert_eq!(snapshot.project.unwrap().pieces[0].mesh_edge_length, 20.0);
    }

    #[test]
    fn set_mesh_edge_length_is_one_undo_step_for_all_pieces() {
        let (mut engine, a, b) = engine_with_two_pieces();
        let snapshot = engine
            .apply(Command::SetMeshEdgeLength {
                pieces: vec![a, b],
                length: 12.5,
            })
            .unwrap();
        assert_eq!(snapshot.undo.as_deref(), Some("undo.changeMeshEdgeLength"));
        assert_eq!(lengths(&engine), [12.5, 12.5]);
        let pieces = &snapshot.project.unwrap().pieces;
        assert_eq!(pieces[1].mesh_edge_length, 12.5);

        engine.apply(Command::Undo).unwrap();
        assert_eq!(lengths(&engine), [20.0, 20.0]);
        engine.apply(Command::Redo).unwrap();
        assert_eq!(lengths(&engine), [12.5, 12.5]);

        // Only one piece, then the same value again: no step.
        engine
            .apply(Command::SetMeshEdgeLength {
                pieces: vec![b],
                length: 40.0,
            })
            .unwrap();
        assert_eq!(lengths(&engine), [12.5, 40.0]);
        let revision = engine.revision();
        let same = engine
            .apply(Command::SetMeshEdgeLength {
                pieces: vec![b],
                length: 40.0,
            })
            .unwrap();
        assert_eq!(same.revision, revision, "no change, no new revision");
    }

    #[test]
    fn the_length_must_be_in_range_and_the_pieces_must_exist() {
        let (mut engine, a, _) = engine_with_two_pieces();
        let before = engine.snapshot();
        for length in [4.99, 100.01, 0.0, -20.0, f64::NAN, f64::INFINITY] {
            assert_eq!(
                engine.apply(Command::SetMeshEdgeLength {
                    pieces: vec![a],
                    length
                }),
                Err(CommandError::MeshEdgeLengthNotValid),
                "{length}"
            );
        }
        assert_eq!(
            engine.apply(Command::SetMeshEdgeLength {
                pieces: vec![a, PieceId(99)],
                length: 10.0
            }),
            Err(CommandError::PieceNotFound(PieceId(99)))
        );
        assert_eq!(
            engine.snapshot(),
            before,
            "a refused command changes nothing"
        );
        for length in [MIN_MESH_EDGE_LENGTH, MAX_MESH_EDGE_LENGTH] {
            engine
                .apply(Command::SetMeshEdgeLength {
                    pieces: vec![a],
                    length,
                })
                .unwrap();
        }
        assert_eq!(
            CommandError::MeshEdgeLengthNotValid.to_string(),
            "error.meshEdgeLengthNotValid { max: 100, min: 5 }"
        );
    }

    #[test]
    fn a_gesture_edit_keeps_the_length() {
        let (mut engine, a, _) = engine_with_two_pieces();
        engine
            .apply(Command::SetMeshEdgeLength {
                pieces: vec![a],
                length: 8.0,
            })
            .unwrap();
        let first = engine.piece(a).unwrap().outline()[0].start;
        engine
            .apply(Command::MovePoints {
                points: vec![first],
                delta: Point::new(-5.0, 0.0),
            })
            .unwrap();
        assert_eq!(engine.piece(a).unwrap().mesh_edge_length(), 8.0);
    }
}
