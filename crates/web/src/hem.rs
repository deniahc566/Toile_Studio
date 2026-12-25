//! What a final picture adds to a drape (v2 ticket 32): an edge that is not sewn (a hem, a neck,
//! an armhole) gets the thickness of its turned fabric, a rounded lip with a narrow return inside;
//! at a sewn edge the two pieces turn down into the seam. Nothing of this moves the cloth.

use std::collections::{HashMap, HashSet};

use glam::Vec3;

use crate::drape_stills::{Draped, Drawn};

/// The thickness of a turned edge, m.
const THICK: f32 = 0.0026;
/// How far the turned part reaches back inside, m.
const RETURN: f32 = 0.009;
/// The width of a seam's line on each of its sides, m.
const SEAM: f32 = 0.0017;
/// How much the normal at a sewn edge leans into the seam.
const INTO_SEAM: f32 = 1.6;
/// How far the seam's strip lies above the cloth, m.
const RAISED: f32 = 0.0002;

/// Adds the edges' thickness and the seams' lines to `drawn`, made from `piece`.
pub(crate) fn thicken(piece: &Draped, drawn: &mut Drawn, middle: Vec3) {
    // The drawing has the fold lines' vertices twice: an edge of the mesh is between places.
    let at = |v: u32| piece.indices[v as usize] as usize;
    let edges: HashSet<(usize, usize)> = (0..piece.indices.len())
        .map(|i| {
            let next = i - i % 3 + (i + 1) % 3;
            (at(i as u32), at(next as u32))
        })
        .collect();
    // The edges of one triangle only, with the drawn vertices at their ends.
    let mut border: Vec<(u32, u32)> = Vec::new();
    for (t, corners) in piece.indices.chunks_exact(3).enumerate() {
        for k in 0..3 {
            let (a, b) = (corners[k] as usize, corners[(k + 1) % 3] as usize);
            if !edges.contains(&(b, a)) {
                border.push((drawn.indices[t * 3 + k], drawn.indices[t * 3 + (k + 1) % 3]));
            }
        }
    }
    // The reversed layers of pressed pleats (v2 ticket 24) lie under others: their lip and
    // seam line would stick out through the layer on top. They are those whose right side
    // faces the middle of the garment.
    if drawn.surface.pressed {
        border.retain(|&(a, b)| {
            let [p, q] = [a, b].map(|v| Vec3::from(drawn.positions[v as usize]));
            let [n, m] = [a, b].map(|v| Vec3::from(drawn.normals[v as usize]));
            let out = (p + q) / 2.0 - middle;
            Vec3::new(out.x, 0.0, out.z).dot(n + m) >= 0.0
        });
    }
    // Which drawn vertex stands for which mesh vertex.
    let mesh_of: HashMap<u32, usize> = drawn
        .indices
        .iter()
        .enumerate()
        .map(|(i, &v)| (v, at(i as u32)))
        .collect();
    let vec = |p: [f32; 3]| Vec3::from(p);
    // Out of the piece in its plane, at each vertex of its border.
    let mut out: HashMap<u32, Vec3> = HashMap::new();
    for &(a, b) in &border {
        let along = vec(drawn.positions[b as usize]) - vec(drawn.positions[a as usize]);
        for v in [a, b] {
            let n = vec(drawn.normals[v as usize]);
            *out.entry(v).or_default() += along.cross(n).normalize_or_zero();
        }
    }
    for o in out.values_mut() {
        *o = o.normalize_or_zero();
    }
    let sewn = |v: u32| piece.sewn[mesh_of[&v]];
    // The vertices of a border vertex's row in the lip and in a seam's strip, made once: the
    // first is at this place in `drawn`, the others follow it.
    let mut rows: HashMap<(u32, bool), u32> = HashMap::new();
    for &(a, b) in &border {
        let seam = sewn(a) && sewn(b);
        let [from, to] = [a, b].map(|v| {
            *rows.entry((v, seam)).or_insert_with(|| {
                let p = vec(drawn.positions[v as usize]);
                let n = vec(drawn.normals[v as usize]);
                let o = out[&v];
                let uv = drawn.uvs[v as usize];
                let first = drawn.positions.len() as u32;
                // (place, normal) of each vertex of the row, from the edge inward.
                let lip = [
                    (p, n + o * 0.35),
                    (p + o * (0.55 * THICK) - n * (0.45 * THICK), o + n * 0.2),
                    (p + o * (0.1 * THICK) - n * THICK, o * 0.4 - n),
                    (p - o * RETURN - n * THICK, -n),
                ];
                // A narrow strip just above the cloth whose normal turns into the seam at the
                // edge: a fine line of light and shade on each side, as wide as the strip.
                let strip = [
                    (p + n * RAISED, n + o * INTO_SEAM),
                    (p - o * SEAM + n * RAISED, n),
                ];
                for &(place, normal) in if seam { &strip[..] } else { &lip[..] } {
                    drawn.positions.push(place.to_array());
                    drawn.normals.push(normal.normalize_or_zero().to_array());
                    drawn.uvs.push(uv);
                }
                first
            })
        });
        // The strips between the two rows: the lip turns under, the seam lies on top.
        for k in 0..if seam { 1 } else { 3 } {
            let (near, far) = if seam { (k + 1, k) } else { (k, k + 1) };
            drawn.indices.extend([to + k, from + near, from + far]);
            drawn.indices.extend(if seam {
                [to + k, to + near, from + near]
            } else {
                [to + k, from + far, to + far]
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use toile_engine::PieceId;
    use toile_render::Surface;

    use super::*;

    /// A square of two triangles in the plane z = 0, seen from +z.
    fn square(sewn: [bool; 4]) -> (Draped, Drawn) {
        let positions = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ];
        let indices = vec![0, 1, 2, 0, 2, 3];
        let mut piece = Draped::empty(PieceId(1));
        piece.positions.clone_from(&positions);
        piece.indices.clone_from(&indices);
        piece.sewn = sewn.to_vec();
        let drawn = Drawn {
            positions,
            indices,
            normals: vec![[0.0, 0.0, 1.0]; 4],
            uvs: vec![[0.0; 4]; 4],
            surface: Surface::default(),
        };
        (piece, drawn)
    }

    #[test]
    fn a_free_edge_gets_a_lip_outward_and_behind() {
        let (piece, mut drawn) = square([false; 4]);
        thicken(&piece, &mut drawn, Vec3::ZERO);
        // Four vertices of the border, four rows each; four edges, three strips each.
        assert_eq!(drawn.positions.len(), 4 + 16);
        assert_eq!(drawn.indices.len(), 6 + 4 * 3 * 6);
        for p in &drawn.positions[4..] {
            assert!(p[2] <= 0.0 && p[2] >= -THICK);
        }
        // Each triangle of the lip faces as its vertices' normals say.
        for t in drawn.indices[6..].chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(drawn.positions[t[k] as usize]));
            let face = (b - a).cross(c - a);
            let normal: Vec3 = t
                .iter()
                .map(|&v| Vec3::from(drawn.normals[v as usize]))
                .sum();
            assert!(face.dot(normal) > 0.0, "{face} against {normal}");
        }
    }

    /// A pressed pleat's reversed layer has its right side toward the body: a lip "behind" it
    /// would stick out through the layer on top, as a tab at the foot of each fold.
    #[test]
    fn a_reversed_layer_of_a_pressed_piece_gets_no_lip() {
        // A strip of an upright cylinder about the y axis, seen from +z: two columns.
        let around = |reversed: bool| {
            let at = |a: f32, y: f32| [a.sin(), y, a.cos()];
            let positions: Vec<[f32; 3]> = [0.0, 0.1]
                .iter()
                .flat_map(|&y| [-0.3, 0.0, 0.3].map(|a| at(a, y)))
                .collect();
            let sign = if reversed { -1.0 } else { 1.0 };
            let normals = (positions.iter())
                .map(|p| [p[0] * sign, 0.0, p[2] * sign])
                .collect();
            let mut indices = vec![0, 1, 4, 0, 4, 3, 1, 2, 5, 1, 5, 4];
            if reversed {
                indices.chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
            }
            let mut piece = Draped::empty(PieceId(1));
            piece.positions.clone_from(&positions);
            piece.indices.clone_from(&indices);
            piece.sewn = vec![false; 6];
            let drawn = Drawn {
                positions,
                indices,
                normals,
                uvs: vec![[0.0; 4]; 6],
                surface: Surface {
                    pressed: true,
                    ..Surface::default()
                },
            };
            (piece, drawn)
        };
        let (piece, mut drawn) = around(true);
        thicken(&piece, &mut drawn, Vec3::ZERO);
        assert_eq!(drawn.positions.len(), 6, "no lip on the reversed layer");
        let (piece, mut drawn) = around(false);
        thicken(&piece, &mut drawn, Vec3::ZERO);
        assert_eq!(
            drawn.positions.len(),
            6 + 24,
            "the outer layer keeps its lip"
        );
        // Not pressed: a reversed face is a piece seen from its other side, as before.
        let (piece, mut drawn) = around(true);
        drawn.surface.pressed = false;
        thicken(&piece, &mut drawn, Vec3::ZERO);
        assert_eq!(drawn.positions.len(), 6 + 24);
    }

    /// The side edge of a flat reversed layer, tilted a little: seen from the middle of its own
    /// piece it looks as if it faced out, from the middle of the garment it does not.
    #[test]
    fn the_side_edge_of_a_reversed_layer_gets_no_lip() {
        let (mut piece, mut drawn) = square([false; 4]);
        // In front of the garment (z = 1), its right side toward it.
        let positions = vec![
            [0.0, 0.0, 1.0],
            [0.0, 0.1, 1.0],
            [0.1, 0.1, 1.0],
            [0.1, 0.0, 1.0],
        ];
        piece.positions.clone_from(&positions);
        drawn.positions = positions;
        drawn.normals = vec![[-0.2, 0.0, -0.98]; 4];
        drawn.surface.pressed = true;
        thicken(&piece, &mut drawn, Vec3::ZERO);
        assert_eq!(drawn.positions.len(), 4, "no lip on any of its edges");
    }

    #[test]
    fn a_sewn_edge_gets_a_line_without_a_lip() {
        let (piece, mut drawn) = square([true; 4]);
        thicken(&piece, &mut drawn, Vec3::ZERO);
        // Two rows of each border vertex, one strip along each edge.
        assert_eq!(drawn.positions.len(), 4 + 8);
        assert_eq!(drawn.indices.len(), 6 + 4 * 6);
        for t in drawn.indices[6..].chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(drawn.positions[t[k] as usize]));
            assert!((b - a).cross(c - a).z > 0.0, "it faces the right side");
        }
        // The cloth itself is as it was; the strip's edge leans out of the piece.
        assert_eq!(drawn.normals[0], [0.0, 0.0, 1.0]);
        assert!(drawn.positions[..4].iter().all(|p| p[2] == 0.0));
        assert!(drawn.normals[4][0] < 0.0 || drawn.normals[4][1] < 0.0);
    }
}
