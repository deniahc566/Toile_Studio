use std::fmt;

use crate::allowance::MAX_ALLOWANCE;
use crate::id::{FabricId, InternalLineId, NotchId, PieceId, PointId, SeamId};
use crate::mesh_edge::{MAX_MESH_EDGE_LENGTH, MIN_MESH_EDGE_LENGTH};
use crate::piece::MIN_SEGMENT_LENGTH;
use crate::placement::{MAX_OFFSET_MM, MIN_OFFSET_MM};

/// Why the engine refused a command. The state does not change. The message is for the user
/// (ASD-STE100): what is wrong, then what to do.
#[derive(Debug, Clone, PartialEq)]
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
    // Seams (ticket 10, seam.rs).
    SeamNotFound(SeamId),
    /// A side of a seam is not a run of outline segments: its two points are the same, or one of
    /// them is not an outline point of its piece.
    SpanNotValid,
    /// The two sides of a seam on one piece have a segment in common.
    SidesOverlap,
    /// A seam with the same two sides exists (or, ticket 36, a seam whose mirror has them): its
    /// tag number.
    AlreadySewn(u32),
    /// A mirrored side of a seam on a piece without a fold line (ticket 36).
    NoMirroredHalf,
    // Internal lines, notches and the grainline (ticket 08, marks.rs).
    InternalLineNotFound(InternalLineId),
    /// An internal line needs 2 or more points.
    TooFewLinePoints,
    /// An internal line would be outside its piece.
    OutsidePiece,
    NotchNotFound(NotchId),
    /// A grainline angle that is not a number.
    AngleNotValid,
    /// A grainline placement that is too short or not at a valid position.
    GrainlineNotValid,
    /// A mesh edge length outside the range (ticket 11).
    MeshEdgeLengthNotValid,
    // Placement on the avatar (ticket 14, placement.rs).
    /// The avatar has no arrangement point with this key.
    PlacementPointNotFound(String),
    /// A placement offset outside the range.
    PlacementOffsetNotValid,
    /// A placement shift or rotation that is not a valid number.
    PlacementNotValid,
    // The fold line (ticket 09, fold.rs).
    /// The segment is not a straight outline segment.
    FoldNotValid,
    /// A notch on the fold segment.
    NotchOnFold,
    /// A seam side over the fold segment.
    SeamOnFold,
    /// The half of a folded piece on both sides of its fold line.
    AcrossFold,
    /// A seam allowance outside the range (ticket 07).
    AllowanceNotValid,
    /// A seam allowance for the fold segment of a folded piece, which is not an edge.
    AllowanceOnFold,
    // Fabrics (ticket 18, fabric.rs).
    FabricNotFound(FabricId),
    /// The library has no preset with this key.
    PresetNotFound(String),
    /// A color that is not `#rrggbb`.
    ColorNotValid,
    /// A physical property of a fabric out of its range.
    FabricValueNotValid(crate::fabric::FabricValue),
    /// A measurement of a fabric that is missing or not valid (ticket 26, `measure.rs`).
    MeasurementNotValid(crate::measure::MeasurementError),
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
            Self::SeamNotFound(id) => write!(f, "Seam {} is not in the project.", id.0),
            Self::SpanNotValid => write!(
                f,
                "The edge is not valid. Select a segment of an outline, or two different points of one outline."
            ),
            Self::SidesOverlap => write!(
                f,
                "The two sides of the seam overlap. Select two different edges."
            ),
            Self::AlreadySewn(number) => write!(
                f,
                "The two edges are already sewn together in seam S{number}."
            ),
            Self::NoMirroredHalf => write!(
                f,
                "The piece has no fold line, so it has no mirrored half. Select an edge of the piece."
            ),
            Self::InternalLineNotFound(id) => {
                write!(f, "Internal line {} is not in the project.", id.0)
            }
            Self::TooFewLinePoints => write!(f, "An internal line needs 2 or more points."),
            Self::OutsidePiece => write!(
                f,
                "An internal line must stay inside its piece. Keep its points inside the outline or on it."
            ),
            Self::NotchNotFound(id) => write!(f, "Notch {} is not in the project.", id.0),
            Self::AngleNotValid => write!(f, "The angle is not valid. Type a number of degrees."),
            Self::GrainlineNotValid => write!(
                f,
                "The grainline is too short or not at a valid position. Draw a longer grainline."
            ),
            Self::MeshEdgeLengthNotValid => write!(
                f,
                "The mesh edge length is not valid. Type a length from {MIN_MESH_EDGE_LENGTH} to {MAX_MESH_EDGE_LENGTH} mm."
            ),
            Self::PlacementPointNotFound(key) => write!(
                f,
                "The placement point \"{key}\" is not on the avatar. Select a placement point of the avatar."
            ),
            Self::PlacementOffsetNotValid => write!(
                f,
                "The offset is not valid. Type an offset from {MIN_OFFSET_MM} to {MAX_OFFSET_MM} mm."
            ),
            Self::PlacementNotValid => write!(
                f,
                "The position on the avatar is not valid. Type a number for the rotation and the shift."
            ),
            Self::FoldNotValid => write!(
                f,
                "A fold line must be a straight segment of an outline. Change the segment to a line first."
            ),
            Self::NotchOnFold => write!(
                f,
                "A notch cannot be on the fold line. Use another segment, or delete the notch first."
            ),
            Self::SeamOnFold => write!(
                f,
                "The fold line cannot be sewn. Select another edge, or delete the seam first."
            ),
            Self::AcrossFold => write!(f, "The piece must stay on one side of its fold line."),
            Self::AllowanceNotValid => write!(
                f,
                "The seam allowance is not valid. Type a width from 0 to {MAX_ALLOWANCE} mm."
            ),
            Self::AllowanceOnFold => write!(
                f,
                "The fold line has no seam allowance: it is not a cut edge. Select another segment."
            ),
            Self::FabricNotFound(id) => write!(f, "Fabric {} is not in the project.", id.0),
            Self::PresetNotFound(key) => write!(
                f,
                "The fabric \"{key}\" is not in the library. Select a fabric of the library."
            ),
            Self::ColorNotValid => write!(
                f,
                "The color is not valid. Type a color code such as #1f2a44."
            ),
            Self::FabricValueNotValid(value) => {
                let (min, max) = value.range();
                let unit = match value.unit() {
                    "" => String::new(),
                    unit => format!(" {unit}"),
                };
                write!(
                    f,
                    "The {} is not valid. Type a value from {min} to {max}{unit}.",
                    value.name()
                )
            }
            Self::MeasurementNotValid(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for CommandError {}
