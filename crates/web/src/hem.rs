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

/// How many parts each side of a quilt's triangle is cut into.
const PARTS: u32 = 4;

/// Lifts a quilted piece between its seams (v2 ticket 36): each triangle of the cloth is cut into
/// smaller ones whose vertices stand out along the normal, so the outline and the shadows are
/// quilted too. A piece's edges stay where they are. The normals stay the drape's: the puff's
/// light is the shader's, as in the view. After [`thicken`].
pub(crate) fn puff(piece: &Draped, drawn: &mut Drawn) {
    let look = drawn.surface.look;
    if look.puff() == 0.0 {
        return;
    }
    let at = |i: usize| piece.indices[i] as usize;
    let edges: HashSet<(usize, usize)> = (0..piece.indices.len())
        .map(|i| (at(i), at(i - i % 3 + (i + 1) % 3)))
        .collect();
    let old: Vec<u32> = drawn.indices.drain(..piece.indices.len()).collect();
    let mut new = Vec::with_capacity(old.len() * (PARTS * PARTS) as usize);
    for (t, corners) in old.chunks_exact(3).enumerate() {
        let corners = [0, 1, 2].map(|k| corners[k] as usize);
        // Which side of the triangle (opposite corner k) is on the piece's edge.
        let open =
            [0, 1, 2].map(|k| !edges.contains(&(at(t * 3 + (k + 2) % 3), at(t * 3 + (k + 1) % 3))));
        let first = drawn.positions.len() as u32;
        // Row i has PARTS - i + 1 vertices.
        let row = |i: u32| first + i * (PARTS + 1) - i * i.saturating_sub(1) / 2;
        for i in 0..=PARTS {
            for j in 0..=PARTS - i {
                let w = [PARTS - i - j, i, j].map(|w| w as f32 / PARTS as f32);
                let mix = |list: &[[f32; 3]]| {
                    (0..3).fold(Vec3::ZERO, |sum, k| {
                        sum + Vec3::from(list[corners[k]]) * w[k]
                    })
                };
                let normal = mix(&drawn.normals).normalize_or_zero();
                let uv = [0, 1, 2, 3]
                    .map(|c| (0..3).map(|k| drawn.uvs[corners[k]][c] * w[k]).sum::<f32>());
                let edge = (0..3).any(|k| open[k] && w[k] == 0.0);
                let height = if edge {
                    0.0
                } else {
                    look.puff_at(uv[0], uv[1])
                };
                let place = mix(&drawn.positions) + normal * height;
                drawn.positions.push(place.to_array());
                drawn.normals.push(normal.to_array());
                drawn.uvs.push(uv);
            }
        }
        for i in 0..PARTS {
            for j in 0..PARTS - i {
                new.extend([row(i) + j, row(i + 1) + j, row(i) + j + 1]);
                if j + 1 < PARTS - i {
                    new.extend([row(i + 1) + j, row(i + 1) + j + 1, row(i) + j + 1]);
                }
            }
        }
    }
    new.append(&mut drawn.indices);
    drawn.indices = new;
}

/// Adds the edges' thickness and the seams' lines to `drawn`, made from `piece`.
pub(crate) fn thicken(piece: &Draped, drawn: &mut Drawn) {
    // The drawing has the fold lines' vertices twice: an edge of the mesh is between places.
    let at = |v: u32| piece.indices[v as usize] as usize;
    let edges: HashSet<(usize, usize)> = (0..piece.indices.len())
        .map(|i| {
            let next = i - i % 3 + (i + 1) % 3;
            (at(i as u32), at(next as u32))
        })
        .collect();
    // A thick material's edge is as thick as its fabric (v2 ticket 36).
    // A quilt's edge is bound flat: no more than 4 mm.
    let thick = if drawn.surface.thickness > 0.0 {
        drawn.surface.thickness.min(0.004)
    } else {
        THICK
    };
    let back = RETURN.max(3.0 * thick);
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
                    (p + o * (0.55 * thick) - n * (0.45 * thick), o + n * 0.2),
                    (p + o * (0.1 * thick) - n * thick, o * 0.4 - n),
                    (p - o * back - n * thick, -n),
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
        thicken(&piece, &mut drawn);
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

    #[test]
    fn a_sewn_edge_gets_a_line_without_a_lip() {
        let (piece, mut drawn) = square([true; 4]);
        thicken(&piece, &mut drawn);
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

    /// A quilt stands up inside its triangles and stays at the piece's edges.
    #[test]
    fn a_quilt_is_lifted_between_its_edges() {
        let (piece, mut drawn) = square([false; 4]);
        drawn.surface.look = toile_render::look::preset_look("quilted")
            .unwrap()
            .quilted(2, 1.0);
        drawn.uvs = drawn
            .positions
            .iter()
            .map(|p| [p[0], p[1], 0.0, 0.0])
            .collect();
        puff(&piece, &mut drawn);
        assert_eq!(drawn.indices.len(), 2 * 16 * 3);
        let high = drawn.positions.iter().map(|p| p[2]).fold(0.0, f32::max);
        assert!(high > 0.004, "{high}");
        for p in &drawn.positions {
            let on_edge = [p[0], p[1]]
                .iter()
                .any(|&v| !(1.0e-6..=1.0 - 1.0e-6).contains(&v));
            assert!(!on_edge || p[2] == 0.0, "{p:?}");
        }
        // Each small triangle turns as its big one did.
        for t in drawn.indices.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(drawn.positions[t[k] as usize]));
            assert!((b - a).cross(c - a).z > 0.0);
        }
    }
}
