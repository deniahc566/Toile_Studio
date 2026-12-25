//! A pattern piece: a name, points with stable IDs, and a closed outline of segments between
//! those points.

mod allowance;
mod copy;
mod cut;
mod darts;
mod drafted;
mod edit;
mod fold;
mod grade;
mod grain;
mod join;
mod lines;
mod motion;
mod notches;
mod pleats;
mod round;
mod runs;
mod spread;

pub use allowance::Allowance;
pub use cut::FoldedCut;
#[cfg(test)]
pub(crate) use cut::path_samples;
pub(crate) use cut::{
    VERTEX_SNAP, crossing, distance_to_polyline, last_crossing, polygon_crosses_itself, rename,
};
pub use darts::{DART_ANGLE, DART_LENGTH, DART_WIDTH, Dart, DartShape, DartSize};
pub use fold::{FullDart, FullLine, FullNotch, FullPleat, FullSegment, Mirror, PieceGeometry};
pub use grain::{AUTOMATIC_LENGTH, GrainPlacement, Grainline, MIN_GRAIN_LENGTH, normalize_angle};
pub use join::JOIN_TOLERANCE;
pub(crate) use join::{fit, places};
pub(crate) use lines::SegmentAt;
pub use lines::{InternalLine, ON_OUTLINE_TOLERANCE};
pub(crate) use motion::Motion;
pub use notches::{NOTCH_DEPTH, Notch};
pub(crate) use pleats::knife_starts;
pub use pleats::{
    PLEAT_DEPTH, PLEAT_LENGTH, Pleat, PleatKind, PleatLine, PleatLineKind, PleatShape, PleatSize,
};
pub use runs::{EDGE_MARGIN, EdgeLine, Run};
pub(crate) use spread::{Opened, Renames};

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::{CommandError, MAX_NAME_LENGTH};
use crate::geometry::{Path, Point, Segment};
use crate::id::{IdSource, PieceId, PointId};

/// Two points that follow each other on an outline are at least this far apart, in mm.
pub const MIN_SEGMENT_LENGTH: f64 = 0.01;
/// The smallest area of a piece, in mm².
pub const MIN_AREA: f64 = 0.01;
/// The largest coordinate of a point, in mm (100 m from the origin).
pub const MAX_COORDINATE: f64 = 100_000.0;

/// One pattern piece. Its fields change only through commands.
///
/// The project file (`document.rs`) saves every field with serde. A new field needs
/// `#[serde(default)]` so older files load; see the rules in `document.rs`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Piece {
    id: PieceId,
    name: String,
    /// All the points of the piece. The outline and the internal lines refer to them by ID; a
    /// point is in one of them only.
    points: BTreeMap<PointId, Point>,
    /// The closed outline. It goes clockwise on the screen (y is down) when the piece is made.
    outline: Vec<OutlineSegment>,
    /// Open paths of points inside the outline (ticket 08, `lines.rs`).
    #[serde(default)]
    internal_lines: Vec<InternalLine>,
    /// Marks on the outline (ticket 08, `notches.rs`).
    #[serde(default)]
    notches: Vec<Notch>,
    /// The warp direction of the fabric (ticket 08, `grain.rs`).
    #[serde(default)]
    grainline: Grainline,
    /// The target edge length of the triangle mesh, mm (ticket 11, `mesh_edge.rs`). Files of
    /// versions 1 to 3 do not have it.
    #[serde(default = "crate::mesh_edge::default_mesh_edge_length")]
    mesh_edge_length: f64,
    /// Where the piece is on the avatar (ticket 14, `placement.rs`); `None`: not placed. Files of
    /// versions 1 to 4 do not have it.
    #[serde(default)]
    placement: Option<crate::placement::Placement>,
    /// The fold line (ticket 09, `piece/fold.rs`): an outline segment by its start point, or none.
    /// Files of versions 1 to 5 do not have it; a piece without a fold line does not write it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fold: Option<PointId>,
    /// The seam allowance (ticket 07, `allowance.rs`). Files of versions 1 to 6 do not have it:
    /// 10 mm.
    #[serde(default)]
    allowance: Allowance,
    /// The fabric of the piece (ticket 18, `fabric.rs`): a fabric of the project, or none (the
    /// default fabric). Files of versions 1 to 7 do not have it; a piece without a fabric does
    /// not write it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fabric: Option<crate::id::FabricId>,
    /// The darts (ticket 47, `piece/darts.rs`): runs of outline points. Files of versions 1 to 11
    /// do not have them; a piece without darts does not write them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    darts: Vec<Dart>,
    /// The pleats (ticket 47, `piece/pleats.rs`): runs of outline points. Files of versions 1 to
    /// 11 do not have them; a piece without pleats does not write them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pleats: Vec<Pleat>,
    /// The layer of the piece (ticket 46, `layer.rs`): 0 to 9. Files of versions 1 to 12 do not
    /// have it; a piece on layer 0 does not write it.
    #[serde(default, skip_serializing_if = "crate::layer::is_bottom")]
    layer: u32,
    /// The print of the piece (v2 ticket 11, `print.rs`): a print of the project, or none. Files
    /// of versions 1 to 13 do not have it; a piece without a print does not write it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    print: Option<crate::id::PrintId>,
    /// The names of the pieces that this one was traced from (v2 ticket 30, `trace.rs`): it does
    /// not follow them. Files of versions 1 to 20 do not have it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    traced_from: Vec<String>,
    /// The interfacing comes from the template, and the 3D view does not drape it: the pattern
    /// and the tech pack list it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) interfacing_not_draped: bool,
    /// The piece is the lining of the one it names in `traced_from` (v2 ticket 27).
    #[serde(default, skip_serializing_if = "crate::seam::is_false")]
    lining: bool,
    /// The interfacing of the whole piece and of strips along its edges (v2 ticket 27,
    /// `interfacing.rs`). Files of versions 1 to 23 do not have them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) interfacing: Option<crate::interfacing::Weight>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) interfaced_edges: Vec<crate::interfacing::Strip>,
    /// For each size of the garment's size table (v2 ticket 33, `grade.rs`): how far a point is
    /// from its base place, mm. Files of versions 1 to 21 do not have them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    steps: BTreeMap<PointId, Vec<Point>>,
    /// For each size, the correction of the two handles of the curve that starts at a point.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    bends: BTreeMap<PointId, Vec<Point>>,
}

/// One segment of a closed outline: from the point `start` to the start point of the next
/// segment (after the last segment, the first). A segment is known by its start point, so a seam
/// or a notch can refer to it as long as the point exists.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutlineSegment {
    pub start: PointId,
    pub curve: Curve,
}

/// The shape of a segment between its two points: the kinds of [`Segment`], without the end
/// point, which is a point of the piece. File format: `{ "type": "line" }`,
/// `{ "type": "cubic", "ctrl1": { "x": 1, "y": 2 }, "ctrl2": … }`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Curve {
    /// A straight line.
    Line,
    /// A cubic Bézier curve. The control points are offsets in mm: `ctrl1` from the start point
    /// and `ctrl2` from the end point, so a handle moves with its point (ticket 05).
    Cubic { ctrl1: Point, ctrl2: Point },
}

impl Curve {
    /// The curve from its other end: the handles change places (each stays with its point).
    pub(crate) fn reversed(self) -> Curve {
        match self {
            Curve::Line => Curve::Line,
            Curve::Cubic { ctrl1, ctrl2 } => Curve::Cubic {
                ctrl1: ctrl2,
                ctrl2: ctrl1,
            },
        }
    }
}

impl Piece {
    /// A piece with a straight outline through `points`, in this order. The outline is closed:
    /// do not repeat the first point at the end. If the points go counterclockwise on the
    /// screen, the outline keeps the first point and takes the others in the opposite order.
    pub(crate) fn polygon(
        id: PieceId,
        name: String,
        points: &[Point],
        ids: &mut IdSource,
    ) -> Result<Piece, CommandError> {
        check_polygon(points)?;
        let mut ordered = points.to_vec();
        if polygon_area(points) < 0.0 {
            ordered[1..].reverse();
        }
        let mut piece = Piece {
            id,
            name,
            points: BTreeMap::new(),
            outline: Vec::with_capacity(ordered.len()),
            internal_lines: Vec::new(),
            notches: Vec::new(),
            grainline: Grainline::default(),
            mesh_edge_length: crate::mesh_edge::DEFAULT_MESH_EDGE_LENGTH,
            placement: None,
            fold: None,
            allowance: Allowance::default(),
            fabric: None,
            darts: Vec::new(),
            pleats: Vec::new(),
            layer: 0,
            print: None,
            traced_from: Vec::new(),
            interfacing_not_draped: false,
            lining: false,
            interfacing: None,
            interfaced_edges: Vec::new(),
            steps: BTreeMap::new(),
            bends: BTreeMap::new(),
        };
        for point in ordered {
            let point_id = ids.point();
            piece.points.insert(point_id, point);
            piece.outline.push(OutlineSegment {
                start: point_id,
                curve: Curve::Line,
            });
        }
        Ok(piece)
    }

    /// A piece with this closed outline (each segment with its start point), clockwise.
    pub(crate) fn from_outline(
        id: PieceId,
        name: String,
        outline: &[(Point, Segment)],
        ids: &mut IdSource,
    ) -> Piece {
        let mut piece = Piece {
            id,
            name,
            points: BTreeMap::new(),
            outline: Vec::with_capacity(outline.len()),
            internal_lines: Vec::new(),
            notches: Vec::new(),
            grainline: Grainline::default(),
            mesh_edge_length: crate::mesh_edge::DEFAULT_MESH_EDGE_LENGTH,
            placement: None,
            fold: None,
            allowance: Allowance::default(),
            fabric: None,
            darts: Vec::new(),
            pleats: Vec::new(),
            layer: 0,
            print: None,
            traced_from: Vec::new(),
            interfacing_not_draped: false,
            lining: false,
            interfacing: None,
            interfaced_edges: Vec::new(),
            steps: BTreeMap::new(),
            bends: BTreeMap::new(),
        };
        for &(from, segment) in outline {
            let start = ids.point();
            piece.points.insert(start, from);
            piece.outline.push(OutlineSegment {
                start,
                curve: edit::curve_of(from, segment),
            });
        }
        piece
    }

    pub fn traced_from(&self) -> &[String] {
        &self.traced_from
    }

    /// True for the lining of another piece (v2 ticket 27), which `traced_from` names.
    pub fn is_lining(&self) -> bool {
        self.lining
    }

    pub(crate) fn set_lining_of(&mut self, source: String) {
        self.traced_from = vec![source];
        self.lining = true;
    }

    pub(crate) fn set_traced_from(&mut self, names: Vec<String>) {
        self.traced_from = names;
    }

    /// The allowance width of `source` (not the widths of its single edges).
    pub(crate) fn set_allowance_of(&mut self, source: &Piece) {
        self.allowance = Allowance::default();
        self.set_allowance_width(source.allowance.width());
    }

    pub fn id(&self) -> PieceId {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// The position of one point of the piece, in mm.
    pub fn point(&self, id: PointId) -> Option<Point> {
        self.points.get(&id).copied()
    }

    pub fn outline(&self) -> &[OutlineSegment] {
        &self.outline
    }

    /// The outline as a closed path, in mm, starting at the start point of the first segment.
    pub fn path(&self) -> Path {
        let position = |id: PointId| self.points[&id];
        let count = self.outline.len();
        let Some(first) = self.outline.first() else {
            return Path::closed(Point::default(), Vec::new());
        };
        let segments = (0..count)
            .map(|i| {
                let from = position(self.outline[i].start);
                let to = position(self.outline[(i + 1) % count].start);
                match self.outline[i].curve {
                    Curve::Line => Segment::Line { to },
                    Curve::Cubic { ctrl1, ctrl2 } => Segment::Cubic {
                        ctrl1: Point::new(from.x + ctrl1.x, from.y + ctrl1.y),
                        ctrl2: Point::new(to.x + ctrl2.x, to.y + ctrl2.y),
                        to,
                    },
                }
            })
            .collect();
        Path::closed(position(first.start), segments)
    }

    pub(crate) fn set_name(&mut self, name: String) {
        self.name = name;
    }

    /// The target edge length of the piece's triangle mesh, in mm.
    pub fn mesh_edge_length(&self) -> f64 {
        self.mesh_edge_length
    }

    pub(crate) fn set_mesh_edge_length(&mut self, length: f64) {
        self.mesh_edge_length = length;
    }

    /// Where the piece is on the avatar, or `None` if it is not placed (ticket 14).
    pub fn placement(&self) -> Option<&crate::placement::Placement> {
        self.placement.as_ref()
    }

    pub(crate) fn set_placement(&mut self, placement: Option<crate::placement::Placement>) {
        self.placement = placement;
    }

    /// The fabric of the piece (ticket 18), or `None`: the default fabric.
    pub fn fabric(&self) -> Option<crate::id::FabricId> {
        self.fabric
    }

    pub(crate) fn set_fabric(&mut self, fabric: Option<crate::id::FabricId>) {
        self.fabric = fabric;
    }

    /// The print of the piece (v2 ticket 11), or `None`.
    pub fn print(&self) -> Option<crate::id::PrintId> {
        self.print
    }

    pub(crate) fn set_print(&mut self, print: Option<crate::id::PrintId>) {
        self.print = print;
    }

    /// The layer of the piece (ticket 46): where it overlaps a piece of a lower layer in the
    /// cloth, it stays outside it.
    pub fn layer(&self) -> u32 {
        self.layer
    }

    pub(crate) fn set_layer(&mut self, layer: u32) {
        self.layer = layer;
    }
}

/// Loading a project file (`document.rs`).
impl Piece {
    /// Checks a piece read from a file, which can be damaged or edited by hand: the engine and
    /// the renderer expect what the commands keep. Removes spaces at the two ends of the name.
    /// The error says what is wrong, for the developer console.
    pub(crate) fn check_loaded(&mut self) -> Result<(), String> {
        let id = self.id.0;
        self.name = clean_name(&self.name).map_err(|e| format!("piece {id}: name: {e}"))?;
        let in_range = |p: Point, max: f64| p.is_finite() && p.x.abs() <= max && p.y.abs() <= max;
        if let Some((point, _)) = self
            .points
            .iter()
            .find(|(_, p)| !in_range(**p, MAX_COORDINATE))
        {
            return Err(format!(
                "piece {id}: point {} is not a valid position",
                point.0
            ));
        }
        if self.outline.len() < 3 {
            return Err(format!("piece {id}: the outline has fewer than 3 points"));
        }
        if !crate::mesh_edge::is_valid_mesh_edge_length(self.mesh_edge_length) {
            return Err(format!("piece {id}: the mesh edge length is not valid"));
        }
        crate::layer::check_loaded(self.layer).map_err(|e| format!("piece {id}: {e}"))?;
        crate::interfacing::check_loaded(&self.interfaced_edges)
            .map_err(|e| format!("piece {id}: {e}"))?;
        if let Some(placement) = &mut self.placement {
            crate::placement::check_loaded(placement).map_err(|e| format!("piece {id}: {e}"))?;
        }
        let mut seen = std::collections::BTreeSet::new();
        for segment in &self.outline {
            let start = segment.start.0;
            if !self.points.contains_key(&segment.start) {
                return Err(format!(
                    "piece {id}: the outline uses point {start}, which is not in the piece"
                ));
            }
            if !seen.insert(segment.start) {
                return Err(format!("piece {id}: the outline uses point {start} twice"));
            }
            if let Curve::Cubic { ctrl1, ctrl2 } = segment.curve
                && !(in_range(ctrl1, 2.0 * MAX_COORDINATE) && in_range(ctrl2, 2.0 * MAX_COORDINATE))
            {
                return Err(format!(
                    "piece {id}: the curve after point {start} is not valid"
                ));
            }
        }
        self.check_loaded_steps()
            .map_err(|error| format!("piece {id}: {error}"))?;
        self.check_loaded_allowance()
            .map_err(|error| format!("piece {id}: {error}"))?;
        self.check_loaded_marks()
            .and_then(|()| self.check_loaded_fold())
            .and_then(|()| self.check_loaded_runs())
            .map_err(|error| format!("piece {id}: {error}"))
    }

    /// The ID of the piece and the IDs of its points, internal lines, notches, darts and pleats.
    pub(crate) fn ids(&self) -> impl Iterator<Item = u64> + '_ {
        std::iter::once(self.id.0)
            .chain(self.points.keys().map(|p| p.0))
            .chain(self.internal_lines.iter().map(|l| l.id().0))
            .chain(self.notches.iter().map(|n| n.id().0))
            .chain(self.run_ids())
    }
}

/// The closing rules of a new straight outline: 3 or more points, valid positions, no two points
/// that follow each other (the last and the first too) at the same position, and an area.
/// The outline can cross itself; later tickets show a warning for that (meshing needs a simple
/// outline).
fn check_polygon(points: &[Point]) -> Result<(), CommandError> {
    if points.len() < 3 {
        return Err(CommandError::TooFewPoints);
    }
    if !points
        .iter()
        .all(|p| p.is_finite() && p.x.abs() <= MAX_COORDINATE && p.y.abs() <= MAX_COORDINATE)
    {
        return Err(CommandError::PointNotValid);
    }
    let n = points.len();
    if (0..n).any(|i| points[i].distance(points[(i + 1) % n]) < MIN_SEGMENT_LENGTH) {
        return Err(CommandError::ZeroLengthSegment);
    }
    if polygon_area(points).abs() < MIN_AREA {
        return Err(CommandError::NoArea);
    }
    Ok(())
}

/// The signed area of a closed polygon (shoelace), positive if clockwise on the screen.
fn polygon_area(points: &[Point]) -> f64 {
    let n = points.len();
    0.5 * (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a.x * b.y - b.x * a.y
        })
        .sum::<f64>()
}

/// A piece name as the project keeps it: without spaces at the two ends, not empty, and not
/// longer than [`MAX_NAME_LENGTH`] characters.
pub(crate) fn clean_name(name: &str) -> Result<String, CommandError> {
    let name = name.trim();
    if name.is_empty() {
        Err(CommandError::EmptyName)
    } else if name.chars().count() > MAX_NAME_LENGTH {
        Err(CommandError::NameTooLong)
    } else {
        Ok(name.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn polygon(points: &[Point]) -> Result<Piece, CommandError> {
        Piece::polygon(PieceId(1), "A".into(), points, &mut IdSource::default())
    }

    #[test]
    fn a_polygon_gets_a_point_id_and_a_line_for_each_point() {
        let piece = polygon(&[p(0.0, 0.0), p(100.0, 0.0), p(100.0, 50.0), p(0.0, 50.0)]).unwrap();
        assert_eq!(piece.outline().len(), 4);
        assert!(piece.outline().iter().all(|s| s.curve == Curve::Line));
        let ids: Vec<u64> = piece.outline().iter().map(|s| s.start.0).collect();
        assert_eq!(ids, [1, 2, 3, 4]);
        assert_eq!(piece.point(PointId(3)), Some(p(100.0, 50.0)));
        let path = piece.path();
        assert!(path.closed);
        assert_eq!(path.start, p(0.0, 0.0));
        assert_eq!(
            path.segments.len(),
            4,
            "the last segment goes back to the start"
        );
        assert_eq!(path.signed_area(), 5000.0);
        assert_eq!(path.length(), 300.0);
    }

    #[test]
    fn a_counterclockwise_polygon_is_made_clockwise_from_the_same_first_point() {
        let piece = polygon(&[p(0.0, 0.0), p(0.0, 50.0), p(100.0, 50.0), p(100.0, 0.0)]).unwrap();
        let path = piece.path();
        assert_eq!(path.start, p(0.0, 0.0));
        assert_eq!(path.segments[0].end(), p(100.0, 0.0));
        assert_eq!(path.signed_area(), 5000.0);
    }

    #[test]
    fn the_closing_rules() {
        let triangle = [p(0.0, 0.0), p(10.0, 0.0), p(0.0, 10.0)];
        assert!(polygon(&triangle).is_ok());
        assert_eq!(polygon(&triangle[..2]), Err(CommandError::TooFewPoints));
        assert_eq!(polygon(&[]), Err(CommandError::TooFewPoints));
        // The same point twice in a row, also the last and the first.
        assert_eq!(
            polygon(&[p(0.0, 0.0), p(10.0, 0.0), p(10.0, 0.0), p(0.0, 10.0)]),
            Err(CommandError::ZeroLengthSegment)
        );
        assert_eq!(
            polygon(&[p(0.0, 0.0), p(10.0, 0.0), p(0.0, 10.0), p(0.0, 0.0)]),
            Err(CommandError::ZeroLengthSegment)
        );
        // Points on one line.
        assert_eq!(
            polygon(&[p(0.0, 0.0), p(10.0, 10.0), p(20.0, 20.0)]),
            Err(CommandError::NoArea)
        );
        for bad in [f64::NAN, f64::INFINITY, 1e9] {
            assert_eq!(
                polygon(&[p(0.0, 0.0), p(bad, 0.0), p(0.0, 10.0)]),
                Err(CommandError::PointNotValid)
            );
        }
    }

    #[test]
    fn a_cubic_segment_uses_offsets_from_its_points() {
        let mut piece = polygon(&[p(0.0, 0.0), p(100.0, 0.0), p(100.0, 100.0)]).unwrap();
        piece.outline[2].curve = Curve::Cubic {
            ctrl1: p(-50.0, 0.0),
            ctrl2: p(0.0, 50.0),
        };
        let path = piece.path();
        assert_eq!(
            path.segments[2],
            Segment::Cubic {
                ctrl1: p(50.0, 100.0),
                ctrl2: p(0.0, 50.0),
                to: p(0.0, 0.0)
            }
        );
        assert!(path.signed_area() > 5000.0, "the curve bulges out");
    }

    #[test]
    fn names_are_trimmed_and_not_empty() {
        assert_eq!(clean_name("  Front  "), Ok("Front".to_owned()));
        assert_eq!(clean_name(" \t"), Err(CommandError::EmptyName));
        assert_eq!(clean_name(&"é".repeat(200)), Ok("é".repeat(200)));
        assert_eq!(clean_name(&"x".repeat(201)), Err(CommandError::NameTooLong));
    }
}
