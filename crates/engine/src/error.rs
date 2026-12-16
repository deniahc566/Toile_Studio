use std::fmt;

use crate::id::PieceId;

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
        }
    }
}

impl std::error::Error for CommandError {}
