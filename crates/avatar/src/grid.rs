//! A signed distance sampled on a regular grid, with a coarse pass first: the mannequin's surface
//! nets (`mannequin.rs`) and the solver's collision field (`toile_sim::Body`) both use it.

use glam::DVec3;

/// How far apart, in grid cells, the nodes of the coarse pass are.
pub const COARSE: usize = 3;

/// The node count along x, y and z of a grid from `min` with step `cell` that covers `max`.
pub fn grid_size(min: DVec3, max: DVec3, cell: f64) -> [usize; 3] {
    let n = ((max - min) / cell).ceil().as_uvec3() + 1;
    [n.x as usize, n.y as usize, n.z as usize]
}

/// Samples `distance` at the nodes of a grid of `size` nodes from `min` with step `cell` and gives
/// each value to `emit`, x fastest, then y, then z. A coarse pass every [`COARSE`] nodes comes
/// first: a node whose coarse cell has every corner farther than `band` from the surface gets the
/// trilinear interpolation of those corners (of their sign, and far from the surface); the other
/// nodes get the exact distance.
pub fn sample_grid(
    distance: impl Fn(DVec3) -> f64,
    min: DVec3,
    cell: f64,
    [nx, ny, nz]: [usize; 3],
    band: f64,
    mut emit: impl FnMut(f64),
) {
    let at = |i: usize, j: usize, k: usize| min + DVec3::new(i as f64, j as f64, k as f64) * cell;
    // The coarse nodes cover the fine grid (the last ones may lie past it).
    let [cx, cy, cz] = [nx, ny, nz].map(|n| (n - 1).div_ceil(COARSE) + 1);
    let mut coarse = vec![0.0f64; cx * cy * cz];
    for k in 0..cz {
        for j in 0..cy {
            for i in 0..cx {
                coarse[(k * cy + j) * cx + i] = distance(at(i * COARSE, j * COARSE, k * COARSE));
            }
        }
    }
    let coarse_at = |i: usize, j: usize, k: usize| coarse[(k * cy + j) * cx + i];
    for k in 0..nz {
        for j in 0..ny {
            for i in 0..nx {
                let (ci, cj, ck) = (
                    (i / COARSE).min(cx - 2),
                    (j / COARSE).min(cy - 2),
                    (k / COARSE).min(cz - 2),
                );
                let corners = [0, 1, 2, 3, 4, 5, 6, 7]
                    .map(|c| coarse_at(ci + (c & 1), cj + ((c >> 1) & 1), ck + (c >> 2)));
                let far = corners.iter().all(|d| d.abs() > band);
                emit(if far {
                    let t = DVec3::new(
                        (i - ci * COARSE) as f64,
                        (j - cj * COARSE) as f64,
                        (k - ck * COARSE) as f64,
                    ) / COARSE as f64;
                    let x = |a: usize, b: usize| corners[a] + (corners[b] - corners[a]) * t.x;
                    let (x00, x10, x01, x11) = (x(0, 1), x(2, 3), x(4, 5), x(6, 7));
                    let y0 = x00 + (x10 - x00) * t.y;
                    let y1 = x01 + (x11 - x01) * t.y;
                    y0 + (y1 - y0) * t.z
                } else {
                    distance(at(i, j, k))
                });
            }
        }
    }
}
