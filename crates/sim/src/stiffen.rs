//! Interfacing in the cloth (v2 ticket 27): what a piece's interfacing adds to each triangle of
//! its mesh. The whole piece, or the triangles within a strip's width of its edge; a triangle
//! that the strip's inner side crosses gets the share of its area that is in the strip, so the
//! strip is as wide as asked whatever the mesh.

use glam::DVec2;
use toile_engine::{Added, Piece, Weight};
use toile_mesher::Mesh;

/// The parts that each side of a triangle is cut into to find its share in a strip.
const CUTS: usize = 4;
/// The flatness of a strip's edge, mm.
const FLATTEN: f64 = 0.5;

/// The distance from `p` to a strip's edge; a strip stops square at its two ends, as the
/// pattern draws it: a point beyond an end is not in it.
fn distance(p: DVec2, line: &[DVec2]) -> f64 {
    let last = line.len().saturating_sub(2);
    line.windows(2)
        .enumerate()
        .filter_map(|(i, w)| {
            let along = w[1] - w[0];
            let t = (p - w[0]).dot(along) / along.length_squared().max(1.0e-12);
            let beyond = (i == 0 && t < 0.0) || (i == last && t > 1.0);
            (!beyond).then(|| p.distance(w[0] + along * t.clamp(0.0, 1.0)))
        })
        .fold(f64::MAX, f64::min)
}

/// What the interfacing of `piece` adds to each triangle of `mesh`, its mesh; empty if the piece
/// has none.
pub fn interfacing(piece: &Piece, mesh: &Mesh) -> Vec<Added> {
    let whole = piece.interfacing().filter(|_| piece.interfacing_draped());
    let strips: Vec<(Vec<DVec2>, f64, Weight)> = piece
        .draped_strip_lines(FLATTEN)
        .into_iter()
        .map(|(line, width, weight)| {
            let line = line.iter().map(|p| DVec2::new(p.x, p.y)).collect();
            (line, width, weight)
        })
        .collect();
    if whole.is_none() && strips.is_empty() {
        return Vec::new();
    }
    let at = |p: DVec2| -> Option<Weight> {
        strips
            .iter()
            .filter(|(line, width, _)| distance(p, line) <= *width)
            .map(|s| s.2)
            .chain(whole)
            .max()
    };
    // The centres of the CUTS² equal triangles of a triangle, as shares of its sides.
    let mut samples = Vec::with_capacity(CUTS * CUTS);
    for i in 0..CUTS {
        for j in 0..CUTS - i {
            samples.push((3 * i + 1, 3 * j + 1));
            if i + j + 1 < CUTS {
                samples.push((3 * i + 2, 3 * j + 2));
            }
        }
    }
    let part = 1.0 / samples.len() as f64;
    mesh.triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| {
                let p = mesh.positions[i as usize];
                DVec2::new(p.x, p.y)
            });
            // Counted by weight first, so a triangle all in one gets its numbers exactly.
            let mut counts = [0usize; 3];
            for &(u, v) in &samples {
                let (u, v) = (u as f64, v as f64);
                let n = (3 * CUTS) as f64;
                if let Some(weight) = at(a + (b - a) * (u / n) + (c - a) * (v / n)) {
                    counts[weight as usize] += 1;
                }
            }
            Weight::ALL.iter().fold(Added::NONE, |sum, &weight| {
                let count = counts[weight as usize];
                let share = if count == samples.len() {
                    1.0
                } else {
                    count as f64 * part
                };
                let add = weight.added();
                Added {
                    bend: sum.bend + share * add.bend,
                    density: sum.density + share * add.density,
                    stretch: sum.stretch + share * add.stretch,
                    shear: sum.shear + share * add.shear,
                }
            })
        })
        .collect()
}
