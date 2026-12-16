//! Where a piece is pinned, and a first position without the avatar.
//!
//! In the app a piece starts where the arrangement (ticket 14) put it
//! ([`crate::ClothPiece::placed`]) and is pinned at its [`top_corners`]: the body (ticket 15)
//! holds the cloth up only where it is not too steep, so a lone piece needs them until seams
//! hold it (ticket 16; the setup takes any list of pins).
//! [`initial_positions`] (a piece hanging flat in front of the avatar) is the first position of
//! ticket 13 before the arrangement; only the native tests of the solver use it now, as a known
//! start away from the body.

use glam::Vec3;
use toile_mesher::Mesh;

/// The top of a piece in its first position, metres above the floor.
pub const START_TOP: f32 = 1.6;
/// The plane of the pieces' vertical edges in their first position: in front of the avatar (it
/// faces +z).
pub const START_Z: f32 = 0.3;
/// The radius of the first curve of a piece, in piece widths (2: its middle is about 1/16 of its
/// width nearer the viewer than its edges).
pub const START_BEND: f64 = 2.0;

/// The first 3D position of each mesh vertex, metres: the piece in front of the avatar, seen from
/// the front as in the 2D view, its highest point at [`START_TOP`]. A pattern point (x, y) mm (y
/// down) goes to x / 1000 across and top − (y − y_min) / 1000 up, so pieces side by side in 2D are
/// side by side in 3D (the pattern origin is in front of the avatar). The piece is wrapped without
/// stretch on a vertical cylinder of radius [`START_BEND`] × its width: its vertical edges are in
/// the plane z = [`START_Z`] and its middle a little nearer the viewer, so it can drape (a flat
/// sheet that hangs in its own plane can only stretch). The triangles stay counterclockwise seen
/// from +z, so their normals point to the viewer (the right side of the fabric).
pub fn initial_positions(mesh: &Mesh) -> Vec<Vec3> {
    let (mut left, mut right, mut top) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY);
    for p in &mesh.positions {
        left = left.min(p.x);
        right = right.max(p.x);
        top = top.min(p.y);
    }
    let middle = 0.5 * (left + right) * 1.0e-3;
    let radius = (START_BEND * (right - left).max(1.0) * 1.0e-3) as f32;
    let edge_angle = ((right - left) * 1.0e-3 * 0.5) as f32 / radius;
    mesh.positions
        .iter()
        .map(|p| {
            let angle = ((p.x * 1.0e-3 - middle) as f32) / radius;
            Vec3::new(
                middle as f32 + radius * angle.sin(),
                START_TOP - ((p.y - top) * 1.0e-3) as f32,
                START_Z + radius * (angle.cos() - edge_angle.cos()),
            )
        })
        .collect()
}

/// The two pins of a hanging piece: the two outline corners (vertices where an outline segment
/// starts) that are highest in 3D; when corners are equally high (within 0.1 mm), the two that
/// are farthest apart. Indices into the mesh. Fewer than two if the outline has fewer corners.
pub fn top_corners(mesh: &Mesh, positions: &[Vec3]) -> Vec<u32> {
    const TIE: f32 = 1.0e-4;
    let mut corners: Vec<u32> = mesh.segment_starts.clone();
    corners.sort_unstable();
    corners.dedup();
    corners.retain(|&v| (v as usize) < positions.len());
    let height = |v: u32| positions[v as usize].y;
    let Some(&first) = corners.iter().max_by(|&&a, &&b| {
        // Highest; among equal heights, the leftmost (smallest x), so a flat top gives its ends.
        height(a)
            .total_cmp(&height(b))
            .then(positions[b as usize].x.total_cmp(&positions[a as usize].x))
    }) else {
        return Vec::new();
    };
    let top = height(first);
    let rest = corners.iter().copied().filter(|&v| v != first);
    // The next highest corner; among corners about as high, the farthest from the first.
    let second = rest.max_by(|&a, &b| {
        let level = |v: u32| ((height(v) - top) / TIE).round();
        let apart = |v: u32| positions[v as usize].distance(positions[first as usize]);
        level(a)
            .total_cmp(&level(b))
            .then(apart(a).total_cmp(&apart(b)))
    });
    let mut pins = vec![first];
    pins.extend(second);
    pins
}
