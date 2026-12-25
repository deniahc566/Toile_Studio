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
/// How much the normals at a sewn edge lean into the seam.
const INTO_SEAM: f32 = 0.55;
/// How far the vertices of a seam are pressed in, m.
const PRESSED: f32 = 0.0009;

/// Adds the edges' thickness and the seams' fold to `drawn`, made from `piece`.
pub(crate) fn thicken(piece: &Draped, drawn: &mut Drawn) {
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
    // The rows of the lip for a border vertex, made once: (place, normal).
    let mut rows: HashMap<u32, [u32; 4]> = HashMap::new();
    for &(a, b) in &border {
        if sewn(a) && sewn(b) {
            continue;
        }
        let mut row = |v: u32| {
            *rows.entry(v).or_insert_with(|| {
                let p = vec(drawn.positions[v as usize]);
                let n = vec(drawn.normals[v as usize]);
                let o = out[&v];
                let uv = drawn.uvs[v as usize];
                let mut add = |place: Vec3, normal: Vec3| {
                    drawn.positions.push(place.to_array());
                    drawn.normals.push(normal.normalize_or_zero().to_array());
                    drawn.uvs.push(uv);
                    drawn.positions.len() as u32 - 1
                };
                [
                    add(p, n + o * 0.35),
                    add(p + o * (0.55 * THICK) - n * (0.45 * THICK), o + n * 0.2),
                    add(p + o * (0.1 * THICK) - n * THICK, o * 0.4 - n),
                    add(p - o * RETURN - n * THICK, -n),
                ]
            })
        };
        let (from, to) = (row(a), row(b));
        for k in 0..3 {
            drawn.indices.extend([to[k], from[k], from[k + 1]]);
            drawn.indices.extend([to[k], from[k + 1], to[k + 1]]);
        }
    }
    for (&v, &o) in &out {
        if sewn(v) {
            let n = vec(drawn.normals[v as usize]);
            drawn.normals[v as usize] = (n + o * INTO_SEAM).normalize_or_zero().to_array();
            drawn.positions[v as usize] =
                (vec(drawn.positions[v as usize]) - n * PRESSED).to_array();
        }
    }
}
