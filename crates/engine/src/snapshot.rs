use serde::Serialize;

use crate::edit::SegmentKind;
use crate::geometry::Point;
use crate::id::{PieceId, PointId};
pub use crate::marks::{GrainlineSnapshot, InternalLineSnapshot, NotchSnapshot};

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
    /// In the order they were made (ticket 10).
    pub seams: Vec<crate::seam::SeamSnapshot>,
    /// The fabrics of the project, in the order they were added (ticket 18).
    pub fabrics: Vec<crate::fabric::FabricSnapshot>,
    /// The mannequin's measurements, cm (ticket 44).
    pub mannequin: toile_avatar::Measurements,
    /// Whether the cloth collides with itself and its other pieces (ticket 46).
    pub cloth_collision: bool,
    /// The designs, in the order they were made (v2 ticket 01).
    pub designs: Vec<crate::design::DesignSnapshot>,
    /// The designs worn together, from inside to outside: two, or none (v2 ticket 34).
    pub outfit: Vec<crate::id::DesignId>,
    /// The bodies the project keeps ("Save as my body", v2 ticket 02), in the order saved.
    pub bodies: Vec<crate::body::SavedBody>,
    /// The uploaded images, in the order they were added (v2 ticket 11), and their size
    /// together, bytes (at most [`MAX_PROJECT_IMAGE_BYTES`](crate::MAX_PROJECT_IMAGE_BYTES)).
    pub images: Vec<crate::print::ImageSnapshot>,
    pub image_bytes: usize,
    /// The prints and the logos, in the order they were added (v2 ticket 11).
    pub prints: Vec<crate::print::PrintSnapshot>,
    pub logos: Vec<crate::print::LogoSnapshot>,
    /// The colorways, in the order they were added (v2 ticket 11); none, or one is active.
    pub colorways: Vec<crate::colorway::ColorwaySnapshot>,
    /// The trims, in the order they were made (v2 ticket 17).
    pub trims: Vec<crate::trim::TrimSnapshot>,
    /// The size table of the garment on screen (v2 ticket 33).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grading: Option<crate::grade::GradingSnapshot>,
}

/// One piece as the pieces list and the inspector show it. Lengths in mm, area in mm².
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PieceSnapshot {
    pub id: PieceId,
    pub name: String,
    /// The number of outline points.
    pub point_count: usize,
    /// The size of the bounding box (of the full piece, also for a folded piece).
    pub width: f64,
    pub height: f64,
    pub area: f64,
    /// The length of the outline.
    pub perimeter: f64,
    /// The outline points, in outline order.
    pub points: Vec<PointSnapshot>,
    /// The outline segments, in outline order: segment i goes from point i to point i + 1 (the
    /// last one to the first point).
    pub segments: Vec<SegmentSnapshot>,
    /// Internal lines, notches and the grainline (ticket 08).
    pub internal_lines: Vec<InternalLineSnapshot>,
    pub notches: Vec<NotchSnapshot>,
    pub grainline: GrainlineSnapshot,
    /// The target edge length of the piece's triangle mesh, mm (ticket 11).
    pub mesh_edge_length: f64,
    /// The longest mesh edge length with which the piece drapes as it should, mm: the limit of
    /// its fabric (its project fabric, else the default; [`FabricProperties::mesh_edge_limit`]).
    ///
    /// [`FabricProperties::mesh_edge_limit`]: crate::FabricProperties::mesh_edge_limit
    pub mesh_edge_limit: f64,
    /// Where the piece is on the avatar (ticket 14), or `None`: not in the 3D view.
    pub placement: Option<crate::placement::Placement>,
    /// The fold line (ticket 09): an outline segment by its start point, or `None`. The sizes
    /// above are of the full piece (both halves); `points` and `segments` are the drawn half.
    pub fold: Option<PointId>,
    /// The seam allowance (ticket 07): the widths, and why there is no cutting line.
    pub allowance: crate::allowance::AllowanceSnapshot,
    /// The elastics of its edges and lines (v2 ticket 37).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub elastics: Vec<crate::elastic::ElasticSnapshot>,
    /// The fabric of the piece (ticket 18), or `None`: the default fabric.
    pub fabric: Option<crate::id::FabricId>,
    /// Its layer (ticket 46): 0 to 9, 0 by default.
    pub layer: u32,
    /// The interfacing of the whole piece and of strips along its edges (v2 ticket 27).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interfacing: Option<crate::interfacing::Weight>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub interfaced_edges: Vec<crate::interfacing::Strip>,
    /// The interfacing is the template's and the 3D view does not show it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub interfacing_not_draped: bool,
    /// The piece is the lining of the one it names in `traced_from`.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub lining: bool,
    /// The darts and the pleats (ticket 47), in the order they were added.
    pub darts: Vec<crate::darts::DartSnapshot>,
    pub pleats: Vec<crate::darts::PleatSnapshot>,
    /// The print of the piece (v2 ticket 11), or `None`.
    pub print: Option<crate::id::PrintId>,
    /// The pieces that this one was traced from (v2 ticket 30).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub traced_from: Vec<String>,
}

/// One point of a piece. Wire format: `{ "id": 7, "x": 10.0, "y": 20.0 }` (mm).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PointSnapshot {
    pub id: PointId,
    pub x: f64,
    pub y: f64,
}

/// One outline segment. Its ID is the ID of its start point.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SegmentSnapshot {
    pub start: PointId,
    pub end: PointId,
    pub kind: SegmentKind,
    /// The handles (control points) of a curve, in mm; `None` for a line. `ctrl1` belongs to the
    /// start point, `ctrl2` to the end point.
    pub ctrl1: Option<Point>,
    pub ctrl2: Option<Point>,
    /// The arc length, mm.
    pub length: f64,
}
