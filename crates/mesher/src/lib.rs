//! Toile mesher: a pattern piece becomes a triangle mesh for the cloth simulation.
//!
//! Pure Rust, no web or GPU code: the same code runs natively (tests) and in the mesh worker
//! (wasm). [`mesh`] turns a [`MeshInput`] (closed outline, internal lines, edge length) into a
//! [`Mesh`]; [`MeshCache`] keeps the meshes of a project next to the engine, out of the undo
//! history and out of the file (meshes are derived data).
//!
//! The method (see [`triangulate`](crate::triangulate)): points along each outline segment at
//! about the edge length (corners exact, counts can be forced per segment), a jittered hexagonal
//! lattice inside, a constrained Delaunay triangulation (spade) with the outline and the internal
//! lines as constraint edges, then Delaunay refinement of the band near the outline.
//!
//! Seams (ticket 16): [`mesh_inputs`] gives the two sides of each seam the same number of edges,
//! so the simulation sews them vertex to vertex ([`side_vertices`]; a side may be on the mirrored
//! half of a folded piece, ticket 36);
//! [`mesh_inputs_keeping`] keeps a seam's count while the pattern is edited (ticket 19), so an
//! edit re-meshes only the edited piece.

mod cache;
mod check;
mod input;
mod mesh;
mod sample;
mod seams;
mod triangulate;

use std::fmt;
use toile_engine::geometry::{Point, distance_to_segment};

pub use cache::{MeshCache, MeshJob, MeshState, PieceMeshStatus};
pub use input::MeshInput;
pub use mesh::{Mesh, Quality, angles};
pub use sample::{MAX_SEGMENT_EDGES, auto_edge_count, sample_segment};
pub use seams::{
    KEEP_RATIO, SeamCounts, edge_segments, mesh_inputs, mesh_inputs_keeping, mesh_inputs_scaled,
    seam_edge_counts, seam_edge_counts_keeping, side_runs, side_vertices,
};
pub use triangulate::{ANGLE_LIMIT, MAX_VERTICES};

use sample::sample_path;
use triangulate::{Polygons, triangulate};

/// Why a piece has no mesh. [`MeshError::key`] is the message for the user: a key of the app's
/// catalogs (ticket 39); [`fmt::Display`] is for logs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MeshError {
    /// The edge length is not a positive number.
    EdgeLengthNotValid,
    /// The outline has no area (fewer than three points, or all on one line).
    NoArea,
    /// The outline crosses or touches itself.
    OutlineCrosses,
    /// An internal line goes outside the outline, or crosses another internal line.
    InternalLineCrosses,
    /// The mesh would have more than [`MAX_VERTICES`] vertices.
    TooLarge,
    /// The input is damaged (a value that is not a number, a cut buffer): a bug, not a user error.
    Input(String),
}

/// The keys of the messages of [`MeshError`] (the app's catalogs have their texts).
pub const MESSAGE_KEYS: &[&str] = &[
    "mesh.edgeLengthNotValid",
    "mesh.noArea",
    "mesh.outlineCrosses",
    "mesh.internalLineCrosses",
    "mesh.tooLarge",
    "mesh.failed",
];

impl MeshError {
    /// The key of the message for the user (ticket 39). A damaged input says only that the piece
    /// has no mesh; its detail is for logs.
    pub fn key(&self) -> &'static str {
        match self {
            Self::EdgeLengthNotValid => "mesh.edgeLengthNotValid",
            Self::NoArea => "mesh.noArea",
            Self::OutlineCrosses => "mesh.outlineCrosses",
            Self::InternalLineCrosses => "mesh.internalLineCrosses",
            Self::TooLarge => "mesh.tooLarge",
            Self::Input(_) => "mesh.failed",
        }
    }
}

/// For logs (English).
impl fmt::Display for MeshError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EdgeLengthNotValid => f.write_str("The mesh edge length is not valid."),
            Self::NoArea => f.write_str("The piece has no area. Move its points apart."),
            Self::OutlineCrosses => f.write_str(
                "The outline crosses itself. Move the points so that the outline does not cross.",
            ),
            Self::InternalLineCrosses => f.write_str(
                "An internal line goes outside the piece or crosses another line. Move its points.",
            ),
            Self::TooLarge => f.write_str(
                "The piece is too large for this mesh edge length. Use a larger mesh edge length.",
            ),
            Self::Input(detail) => write!(f, "The piece could not be meshed ({detail})."),
        }
    }
}

impl std::error::Error for MeshError {}

/// The mesh of one piece. Never panics on bad geometry: a crossing outline, a piece with no
/// area or a piece too large for the edge length gives an error.
pub fn mesh(input: &MeshInput) -> Result<Mesh, MeshError> {
    let h = input.edge_length;
    if !(h.is_finite() && h > 0.0) {
        return Err(MeshError::EdgeLengthNotValid);
    }
    if input.outline.len() < 2 {
        return Err(MeshError::NoArea);
    }
    let mut boundary = Vec::new();
    let mut segment_starts = Vec::with_capacity(input.outline.len());
    for (k, (from, segment)) in input.outline.iter().enumerate() {
        if !from.is_finite() || !segment.end().is_finite() {
            return Err(MeshError::Input("an outline point is not a number".into()));
        }
        segment_starts.push(boundary.len() as u32);
        let length = segment.length(*from);
        if !length.is_finite() {
            return Err(MeshError::Input(
                "an outline segment is not a number".into(),
            ));
        }
        if length == 0.0 {
            // Two outline points at the same place: the outline touches itself.
            return Err(MeshError::OutlineCrosses);
        }
        let count = match input.segment_edges.get(k).copied().flatten() {
            Some(count) => count.clamp(1, MAX_SEGMENT_EDGES),
            None => auto_edge_count(*from, segment, h),
        };
        if boundary.len() + count as usize > MAX_VERTICES {
            return Err(MeshError::TooLarge);
        }
        let samples = sample_segment(*from, segment, count);
        boundary.extend_from_slice(&samples[..samples.len() - 1]);
    }
    pin(&mut boundary, &mut segment_starts, &input.pins);
    let mut constraints = Vec::with_capacity(input.internal_lines.len());
    for (l, path) in input.internal_lines.iter().enumerate() {
        let length = path.length();
        if !length.is_finite() {
            return Err(MeshError::Input("an internal line is not a number".into()));
        }
        if length / h > MAX_VERTICES as f64 {
            return Err(MeshError::TooLarge);
        }
        let edges = input.line_edges.get(l).map_or(&[][..], Vec::as_slice);
        constraints.push(sample_path(path, h, edges));
    }
    triangulate(Polygons {
        boundary: &boundary,
        segment_starts,
        constraints: &constraints,
        folds: &pressed_folds(input),
        h,
    })
}

/// The straight lines that end on a pin: the pressed fold lines of pleats (v2 ticket 24), as
/// their two ends. The mesh stands in columns between them.
fn pressed_folds(input: &MeshInput) -> Vec<[Point; 2]> {
    input
        .internal_lines
        .iter()
        .filter_map(|path| {
            let end = path.segments.last()?.end();
            let pinned = input.pins.iter().any(|pin| pin.distance(end) < 0.5);
            (pinned && path.segments.len() == 1).then_some([path.start, end])
        })
        .collect()
}

/// A pin with a vertex of the outline this near (mm) has its vertex.
const PIN_SNAP: f64 = 1.0;

/// Puts a vertex of the outline on each pin that has none. The nearest vertex moves there,
/// unless it is a corner of the outline (a start of a segment) or holds another pin: then a new
/// vertex goes into the nearest edge, so that the outline keeps its order.
fn pin(boundary: &mut Vec<Point>, segment_starts: &mut [u32], pins: &[Point]) {
    let mut fixed: Vec<bool> = vec![false; boundary.len()];
    for &start in segment_starts.iter() {
        fixed[start as usize] = true;
    }
    for &pin in pins {
        let Some(nearest) = (0..boundary.len()).min_by(|&a, &b| {
            boundary[a]
                .distance(pin)
                .total_cmp(&boundary[b].distance(pin))
        }) else {
            return;
        };
        if boundary[nearest].distance(pin) <= PIN_SNAP {
            continue;
        }
        if !fixed[nearest] {
            boundary[nearest] = pin;
            fixed[nearest] = true;
            continue;
        }
        let n = boundary.len();
        let far = |i: usize| distance_to_segment(pin, boundary[i], boundary[(i + 1) % n]);
        if let Some(edge) = (0..n).min_by(|&a, &b| far(a).total_cmp(&far(b))) {
            boundary.insert(edge + 1, pin);
            fixed.insert(edge + 1, true);
            for start in segment_starts.iter_mut() {
                if *start as usize > edge {
                    *start += 1;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use toile_engine::geometry::Segment;

    /// v2 ticket 24: the outline has a vertex where a pressed fold line ends, and the mesh input
    /// keeps its pins on the way to the worker.
    #[test]
    fn a_pin_is_a_vertex_of_the_outline() {
        let corners = [(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)];
        let outline = (0..4)
            .map(|i| {
                let [from, to] = [corners[i], corners[(i + 1) % 4]].map(|(x, y)| Point::new(x, y));
                (from, Segment::Line { to })
            })
            .collect();
        let mut input = MeshInput::new(outline, 20.0);
        let pin_at = Point::new(33.0, 100.0);
        input.pins.push(pin_at);
        let read = MeshInput::from_numbers(&input.to_numbers()).unwrap();
        assert_eq!(read, input);
        let mesh = mesh(&read).unwrap();
        assert!(mesh.positions.iter().any(|p| p.distance(pin_at) < 1.0e-9));
    }

    /// v2 ticket 24: a pin on a corner of the outline, or two pins close together on a coarse
    /// mesh, leave the outline simple with a vertex on each pin.
    #[test]
    fn pins_never_double_a_vertex_or_cross_the_outline() {
        let corners = [(0.0, 0.0), (200.0, 0.0), (200.0, 100.0), (0.0, 100.0)];
        let outline: Vec<(Point, Segment)> = (0..4)
            .map(|i| {
                let [from, to] = [corners[i], corners[(i + 1) % 4]].map(|(x, y)| Point::new(x, y));
                (from, Segment::Line { to })
            })
            .collect();
        for (h, pins) in [
            // On the start of a segment.
            (20.0, vec![Point::new(200.0, 100.0)]),
            // Two, 20 mm apart, where the vertices are 50 mm apart: the first takes the vertex
            // of 100, the second is nearer to it than to any other.
            (
                50.0,
                vec![Point::new(90.0, 100.0), Point::new(108.0, 100.0)],
            ),
            (
                50.0,
                vec![Point::new(110.0, 100.0), Point::new(92.0, 100.0)],
            ),
        ] {
            let mut input = MeshInput::new(outline.clone(), h);
            input.pins.clone_from(&pins);
            let mesh = mesh(&input).unwrap_or_else(|e| panic!("{pins:?}: {e:?}"));
            for pin in &pins {
                let on = mesh.positions.iter().filter(|p| p.distance(*pin) < 1.0);
                assert_eq!(on.count(), 1, "{pins:?}");
            }
            // The bottom edge goes one way, with no vertex two times.
            let bottom: Vec<f64> = mesh
                .segment_vertices(2)
                .into_iter()
                .map(|v| mesh.positions[v as usize].x)
                .collect();
            assert!(
                bottom.windows(2).all(|w| w[1] < w[0]),
                "{pins:?}: {bottom:?}"
            );
        }
    }

    /// v2 ticket 24: the columns follow the edge length: fine for a fine mesh (no edge longer
    /// than asked), and no slivers in a coarse one.
    #[test]
    fn the_columns_follow_the_edge_length() {
        let corners = [(0.0, 0.0), (200.0, 0.0), (200.0, 300.0), (0.0, 300.0)];
        let outline: Vec<(Point, Segment)> = (0..4)
            .map(|i| {
                let [from, to] = [corners[i], corners[(i + 1) % 4]].map(|(x, y)| Point::new(x, y));
                (from, Segment::Line { to })
            })
            .collect();
        for h in [5.0, 10.0, 20.0, 40.0] {
            let mut input = MeshInput::new(outline.clone(), h);
            // Two pleat folds of 20 mm.
            for x in [60.0, 80.0, 100.0, 140.0, 160.0, 180.0] {
                let [from, to] = [Point::new(x, 0.0), Point::new(x, 300.0)];
                input.internal_lines.push(toile_engine::geometry::Path {
                    start: from,
                    segments: vec![Segment::Line { to }],
                    closed: false,
                });
                input.pins.push(to);
            }
            let mesh = mesh(&input).unwrap();
            let longest = mesh
                .each_edge()
                .map(|[a, b]| mesh.positions[a as usize].distance(mesh.positions[b as usize]))
                .fold(0.0, f64::max);
            let smallest = mesh.quality().min_angle;
            println!("h {h}: longest {longest:.1}, smallest angle {smallest:.1}");
            assert!(longest <= 1.6 * h, "h {h}: {longest}");
            assert!(smallest >= 18.0, "h {h}: {smallest}");
        }
    }

    /// v2 ticket 24: between two pressed fold lines (lines that end on a pin) the vertices stand
    /// in columns that run with them, about half the edge length apart (10 mm for the app's 20),
    /// so that the folds have no teeth.
    #[test]
    fn pressed_fold_lines_are_meshed_in_columns() {
        let corners = [(0.0, 0.0), (200.0, 0.0), (200.0, 300.0), (0.0, 300.0)];
        let outline = (0..4)
            .map(|i| {
                let [from, to] = [corners[i], corners[(i + 1) % 4]].map(|(x, y)| Point::new(x, y));
                (from, Segment::Line { to })
            })
            .collect();
        let mut input = MeshInput::new(outline, 20.0);
        // Two lines that lean 6 mm, 30 mm apart.
        for x in [80.0, 110.0] {
            let [from, to] = [Point::new(x, 0.0), Point::new(x + 6.0, 300.0)];
            input.internal_lines.push(toile_engine::geometry::Path {
                start: from,
                segments: vec![Segment::Line { to }],
                closed: false,
            });
            input.pins.push(to);
        }
        let mesh = mesh(&input).unwrap();
        let mut columns = [0usize; 2];
        for p in &mesh.positions {
            // How far right of the first line, at this height.
            let across = p.x - (80.0 + p.y * 0.02);
            if across > 1.0 && across < 29.0 && p.y > 1.0 && p.y < 299.0 {
                let k = (across / 10.0).round();
                assert!((across - 10.0 * k).abs() < 1.0e-6, "{across} mm at {}", p.y);
                columns[k as usize - 1] += 1;
            }
        }
        // A vertex about every edge length down each of the two columns.
        assert!(
            columns.iter().all(|&n| (13..=17).contains(&n)),
            "{columns:?}"
        );
    }

    #[test]
    fn the_key_of_each_error_is_in_the_list() {
        let errors = [
            MeshError::EdgeLengthNotValid,
            MeshError::NoArea,
            MeshError::OutlineCrosses,
            MeshError::InternalLineCrosses,
            MeshError::TooLarge,
            MeshError::Input(String::new()),
        ];
        for error in &errors {
            assert!(MESSAGE_KEYS.contains(&error.key()), "{}", error.key());
        }
    }
}
