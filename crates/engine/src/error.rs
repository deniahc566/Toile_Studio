use std::fmt;

use crate::id::{PieceId, PointId};
use crate::mesh_edge::{MAX_MESH_EDGE_LENGTH, MIN_MESH_EDGE_LENGTH};
use crate::piece::MIN_SEGMENT_LENGTH;

/// Why the engine refused a command. The state does not change. The message is for the user
/// (ASD-STE100): what is wrong, then what to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandError {
    NoProject,
    TooFewPoints,
    PointNotValid,
    ZeroLengthSegment,
    NoArea,
    PieceNotFound(PieceId),
    EmptyName,
    NameTooLong,
    PointNotFound(PointId),
    SegmentNotFound(PointId),
    /// The command needs a curve (a cubic segment), and the segment is a straight line.
    NotACurve,
    /// A position on a segment (the parameter t) is not between its two points.
    PositionNotValid,
    LengthNotValid,
    /// Deleting the points would leave fewer than 3 points in a piece.
    TooFewPointsLeft,
    /// A mesh edge length outside the range (ticket 11).
    MeshEdgeLengthNotValid,
}

/// The longest piece name, in characters.
pub const MAX_NAME_LENGTH: usize = 200;

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoProject => write!(f, "No project is open. Start a new project."),
            Self::TooFewPoints => write!(f, "A piece needs 3 or more points."),
            Self::PointNotValid => write!(f, "A point of the outline is not a valid position."),
            Self::ZeroLengthSegment => write!(
                f,
                "Two points that follow each other are at the same position. Move one of them."
            ),
            Self::NoArea => write!(
                f,
                "The outline has no area. Put the points around an area, not on one line."
            ),
            Self::PieceNotFound(id) => write!(f, "Piece {} is not in the project.", id.0),
            Self::EmptyName => write!(f, "The name is empty. Type a name."),
            Self::NameTooLong => write!(
                f,
                "The name is too long. Use {MAX_NAME_LENGTH} characters or fewer."
            ),
            Self::PointNotFound(id) => write!(f, "Point {} is not in the project.", id.0),
            Self::SegmentNotFound(id) => {
                write!(f, "No segment starts at point {} in the project.", id.0)
            }
            Self::NotACurve => write!(
                f,
                "The segment is a straight line. Change it to a curve first."
            ),
            Self::PositionNotValid => write!(
                f,
                "The position is not on the segment. Use a position between its two points."
            ),
            Self::LengthNotValid => write!(
                f,
                "The length is not valid. Type a length of {MIN_SEGMENT_LENGTH} mm or more."
            ),
            Self::TooFewPointsLeft => write!(
                f,
                "A piece needs 3 or more points. Delete fewer points, or delete the piece."
            ),
            Self::MeshEdgeLengthNotValid => write!(
                f,
                "The mesh edge length is not valid. Type a length from {MIN_MESH_EDGE_LENGTH} to {MAX_MESH_EDGE_LENGTH} mm."
            ),
        }
    }
}

impl std::error::Error for CommandError {}
