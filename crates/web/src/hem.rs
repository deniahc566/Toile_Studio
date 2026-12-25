//! What a final picture adds to a drape (v2 ticket 32): an edge that is not sewn (a hem, a neck,
//! an armhole) gets the thickness of its turned fabric, a rounded lip with a narrow return inside;
//! at a sewn edge the two pieces turn down into the seam. Nothing of this moves the cloth.

use std::collections::{HashMap, HashSet};

use glam::Vec3;
use toile_engine::{Engine, PieceId};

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

/// The ramp of the puff around a trim, mm.
const AROUND: f32 = 8.0;
/// Under another piece the quilt is flat, and this far beside it, m; then the puff rises over
/// [`RISE`].
const CLEAR: f32 = 0.006;
const RISE: f32 = 0.008;

/// The pieces that lie on `piece`, or over it as seen from outside (v2 ticket 26, the same rule as
/// the cloth's contacts in `toile_sim::lie`): those sewn onto a line inside it (a pocket), and
/// for a facing traced from another piece, that piece.
pub(crate) fn covering(engine: &Engine, piece: PieceId) -> Vec<PieceId> {
    let mut over = Vec::new();
    for seam in engine.seams() {
        for (here, there) in [(&seam.a, &seam.b), (&seam.b, &seam.a)] {
            if here.piece != piece || there.piece == piece {
                continue;
            }
            let (Some(this), Some(other)) = (engine.piece(piece), engine.piece(there.piece)) else {
                continue;
            };
            let (on_this, on_other) = (this.is_on_line(here), other.is_on_line(there));
            let offset = |p: &toile_engine::Piece| p.placement().map(|p| p.offset);
            let facing = !on_this
                && !on_other
                && this.traced_from().iter().any(|n| n == other.name())
                && offset(this).zip(offset(other)).is_some_and(|(a, b)| a < b);
            if (on_this && !on_other) || facing {
                over.push(there.piece);
            }
        }
    }
    over
}

/// The distance from `p` to the triangle (Ericson, Real-Time Collision Detection 5.1.5).
fn distance(p: Vec3, [a, b, c]: [Vec3; 3]) -> f32 {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let normal = ab.cross(ac).normalize_or_zero();
    let flat = p - normal * ap.dot(normal);
    // Over the triangle: the distance to its plane.
    let inside = [(a, b), (b, c), (c, a)]
        .iter()
        .all(|&(from, to)| (to - from).cross(flat - from).dot(normal) >= 0.0);
    if inside && normal != Vec3::ZERO {
        return ap.dot(normal).abs();
    }
    [(a, ab), (b, c - b), (c, a - c)]
        .iter()
        .map(|&(from, side)| {
            let t = ((p - from).dot(side) / side.length_squared().max(f32::MIN_POSITIVE))
                .clamp(0.0, 1.0);
            p.distance(from + side * t)
        })
        .fold(f32::MAX, f32::min)
}

/// Lifts a quilted piece between its seams (v2 ticket 36): each triangle of the cloth is cut into
/// smaller ones whose vertices stand out along the normal, so the outline and the shadows are
/// quilted too. The piece's edges and fold lines stay where they are, and so does the cloth under
/// a trim (`flat`: each a middle and a radius on the pattern, mm) and under another piece
/// (`cover`: the triangles of those that lie on it, [`covering`]). The normals stay the drape's:
/// the puff's light is the shader's, as in the view. A sewn edge gets its line here, on the lifted
/// cloth. After [`thicken`].
pub(crate) fn puff(piece: &Draped, drawn: &mut Drawn, flat: &[[f32; 3]], cover: &[[Vec3; 3]]) {
    let look = drawn.surface.look;
    if look.puff() == 0.0 {
        return;
    }
    let old: Vec<u32> = drawn.indices.drain(..piece.indices.len()).collect();
    // The open sides of the drawn triangles: the piece's edge, and a fold line, whose two sides
    // have their own vertices and push along their own normals. Their ends stay down.
    let sides: HashSet<(u32, u32)> = (0..old.len())
        .map(|i| (old[i], old[i - i % 3 + (i + 1) % 3]))
        .collect();
    let still: HashSet<u32> = sides
        .iter()
        .filter(|&&(a, b)| !sides.contains(&(b, a)))
        .flat_map(|&(a, b)| [a, b])
        .collect();
    // The mesh's edge, where a side that is sewn gets a line.
    let at = |i: usize| piece.indices[i] as usize;
    let mesh: HashSet<(usize, usize)> = (0..piece.indices.len())
        .map(|i| (at(i), at(i - i % 3 + (i + 1) % 3)))
        .collect();
    // The box that holds every place where the cover flattens the quilt.
    let reach = Vec3::splat(CLEAR + RISE);
    let (low, high) = cover
        .iter()
        .flatten()
        .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(low, high), &p| {
            (low.min(p - reach), high.max(p + reach))
        });
    // How much of its height the cloth at `p` keeps beside the cover.
    let clear = |p: Vec3| {
        if p.cmplt(low).any() || p.cmpgt(high).any() {
            return 1.0;
        }
        let near = cover
            .iter()
            .fold(f32::MAX, |near, &t| near.min(distance(p, t)));
        ((near - CLEAR) / RISE).clamp(0.0, 1.0)
    };
    let mut new = Vec::with_capacity(old.len() * (PARTS * PARTS) as usize);
    let mut seams = Vec::new();
    for (t, corners) in old.chunks_exact(3).enumerate() {
        // The side opposite corner k, from its first corner to its second.
        let side = |k: usize| [(k + 1) % 3, (k + 2) % 3];
        let open = [0, 1, 2].map(|k| {
            let [a, b] = side(k);
            !sides.contains(&(corners[b], corners[a]))
        });
        let sewn = [0, 1, 2].map(|k| {
            let [a, b] = side(k).map(|c| at(t * 3 + c));
            !mesh.contains(&(b, a)) && piece.sewn[a] && piece.sewn[b]
        });
        let corners = [0, 1, 2].map(|k| corners[k] as usize);
        let first = drawn.positions.len() as u32;
        // Row i has PARTS - i + 1 vertices.
        let row = |i: u32| first + i * (PARTS + 1) - i * i.saturating_sub(1) / 2;
        for i in 0..=PARTS {
            for j in 0..=PARTS - i {
                let w = [PARTS - i - j, i, j];
                // A corner of the big triangle, or a point of an open side of it.
                let down = (0..3).any(|k| {
                    (open[k] && w[k] == 0)
                        || (w[k] == PARTS && still.contains(&(corners[k] as u32)))
                });
                let w = w.map(|w| w as f32 / PARTS as f32);
                let mix = |list: &[[f32; 3]]| {
                    (0..3).fold(Vec3::ZERO, |sum, k| {
                        sum + Vec3::from(list[corners[k]]) * w[k]
                    })
                };
                let normal = mix(&drawn.normals).normalize_or_zero();
                let uv = [0, 1, 2, 3]
                    .map(|c| (0..3).map(|k| drawn.uvs[corners[k]][c] * w[k]).sum::<f32>());
                // Pressed pleats (v2 ticket 24) lie a few millimetres apart: a puffed layer
                // under would come through the one above, so their quilt lies flat.
                let height = if down || drawn.surface.pressed {
                    0.0
                } else {
                    flat.iter()
                        .fold(look.puff_at(uv[0], uv[1]), |height, &[x, y, r]| {
                            let far = ((uv[2] - x).hypot(uv[3] - y) - r) / AROUND;
                            height * far.clamp(0.0, 1.0)
                        })
                };
                let flat_place = mix(&drawn.positions);
                let height = if height > 0.0 {
                    height * clear(flat_place)
                } else {
                    height
                };
                let place = flat_place + normal * height;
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
        // The sewn sides' small sides, each with the third vertex of its small triangle.
        let point = |w: [u32; 3]| row(w[1]) + w[2];
        for (k, _) in sewn.iter().enumerate().filter(|(_, sewn)| **sewn) {
            let [a, b] = side(k);
            for step in 0..PARTS {
                let weights = |to_b: u32, inward: u32| {
                    let mut w = [0; 3];
                    w[a] = PARTS - to_b - inward;
                    w[b] = to_b;
                    w[k] = inward;
                    w
                };
                seams.push([
                    point(weights(step, 0)),
                    point(weights(step + 1, 0)),
                    point(weights(step, 1)),
                ]);
            }
        }
    }
    for [from, to, third] in seams {
        seam_line(drawn, &mut new, [from, to], third);
    }
    new.append(&mut drawn.indices);
    drawn.indices = new;
}

/// The line of a sewn edge of a quilt, on the small triangle of the edge's side `edge` and the
/// vertex `third`: a strip as wide as [`thicken`]'s, lying on that triangle.
fn seam_line(drawn: &mut Drawn, indices: &mut Vec<u32>, edge: [u32; 2], third: u32) {
    let at = |v: u32| Vec3::from(drawn.positions[v as usize]);
    let [from, to, third] = [at(edge[0]), at(edge[1]), at(third)];
    let along = (to - from).normalize_or_zero();
    // How far the third vertex is from the edge.
    let across = (third - from).reject_from_normalized(along).length();
    let part = (SEAM / across.max(SEAM)).min(1.0);
    let face = (to - from).cross(third - from).normalize_or_zero();
    let first = drawn.positions.len() as u32;
    for (v, place) in edge.into_iter().zip([from, to]) {
        let normal = Vec3::from(drawn.normals[v as usize]);
        let out = along.cross(normal).normalize_or_zero();
        let uv = drawn.uvs[v as usize];
        for (place, normal) in [
            (place + face * RAISED, normal + out * INTO_SEAM),
            (place.lerp(third, part) + face * RAISED, normal),
        ] {
            drawn.positions.push(place.to_array());
            drawn.normals.push(normal.normalize_or_zero().to_array());
            drawn.uvs.push(uv);
        }
    }
    // Each end's row is its vertex at the edge, then the one inside.
    let next = first + 2;
    indices.extend([next, first + 1, first]);
    indices.extend([next, next + 1, first + 1]);
}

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
    let quilted = drawn.surface.look.puff() > 0.0;
    for &(a, b) in &border {
        let seam = sewn(a) && sewn(b);
        if seam && quilted {
            // [`puff`] draws it on the lifted cloth.
            continue;
        }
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
        puff(&piece, &mut drawn, &[], &[]);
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

    /// Pressed pleats lie a few millimetres apart (v2 ticket 24): a puffed layer under would
    /// come through the one above, so a pressed quilt lies flat.
    #[test]
    fn a_pressed_quilt_is_not_lifted() {
        let (piece, mut drawn) = square([false; 4]);
        quilted(&mut drawn, 2);
        drawn.surface.pressed = true;
        puff(&piece, &mut drawn, &[], &[]);
        assert!(drawn.positions.iter().all(|p| p[2] == 0.0));
    }

    /// A quilted look with cells of 1 m and UVs from the places (pattern mm: 1000 to the unit).
    fn quilted(drawn: &mut Drawn, pattern: u32) {
        drawn.surface.look = toile_render::look::preset_look("quilted")
            .unwrap()
            .quilted(pattern, 1.0);
        drawn.uvs = drawn
            .positions
            .iter()
            .map(|p| [p[0], p[1], 1000.0 * p[0], 1000.0 * p[1]])
            .collect();
    }

    /// A square of 3 × 3 quads in the plane z = 0, with the given cloth's corners.
    fn grid() -> (Draped, Drawn) {
        let positions: Vec<[f32; 3]> = (0..16)
            .map(|i| [(i % 4) as f32 / 3.0, (i / 4) as f32 / 3.0, 0.0])
            .collect();
        let indices: Vec<u32> = [0, 1, 2, 4, 5, 6, 8, 9, 10]
            .into_iter()
            .flat_map(|v| [v, v + 1, v + 5, v, v + 5, v + 4])
            .collect();
        let mut piece = Draped::empty(PieceId(1));
        piece.positions.clone_from(&positions);
        piece.indices.clone_from(&indices);
        piece.sewn = vec![false; 16];
        let drawn = Drawn {
            normals: vec![[0.0, 0.0, 1.0]; 16],
            uvs: vec![[0.0; 4]; 16],
            positions,
            indices,
            surface: Surface::default(),
        };
        (piece, drawn)
    }

    /// A triangle that touches the edge at one corner only does not lift that corner: no crack.
    #[test]
    fn a_quilt_does_not_lift_a_vertex_of_the_edge() {
        let (piece, mut drawn) = grid();
        quilted(&mut drawn, 1);
        puff(&piece, &mut drawn, &[], &[]);
        for p in &drawn.positions {
            let on_edge = [p[0], p[1]]
                .iter()
                .any(|&v| !(1.0e-5..=1.0 - 1.0e-5).contains(&v));
            assert!(!on_edge || p[2] == 0.0, "{p:?}");
        }
    }

    /// The two sides of a fold line have their own normals: the puff stays 0 along it.
    #[test]
    fn a_quilt_stays_closed_along_a_crease() {
        let (piece, mut drawn) = square([false; 4]);
        // The diagonal is a crease: the second triangle has its ends again.
        drawn
            .positions
            .extend([drawn.positions[0], drawn.positions[2]]);
        drawn.normals.extend([[0.0, 0.6, 0.8]; 2]);
        drawn.indices = vec![0, 1, 2, 4, 5, 3];
        quilted(&mut drawn, 2);
        puff(&piece, &mut drawn, &[], &[]);
        for p in &drawn.positions {
            assert!((p[0] - p[1]).abs() > 1.0e-5 || p[2] == 0.0, "{p:?}");
        }
    }

    /// The cloth under a button or a zipper is not lifted.
    #[test]
    fn a_quilt_lies_flat_under_a_trim() {
        let (piece, mut drawn) = grid();
        quilted(&mut drawn, 1);
        puff(&piece, &mut drawn, &[[500.0, 500.0, 150.0]], &[]);
        let near = |p: &&[f32; 3]| (p[0] - 0.5).hypot(p[1] - 0.5) <= 0.15;
        assert!(drawn.positions.iter().filter(near).count() > 4);
        assert!(drawn.positions.iter().filter(near).all(|p| p[2] == 0.0));
        assert!(drawn.positions.iter().any(|p| p[2] > 0.004));
    }

    /// A sewn seam's line lies on the lifted cloth, not under it.
    #[test]
    fn a_quilts_seam_line_lies_on_the_puff() {
        let (piece, mut drawn) = square([true; 4]);
        quilted(&mut drawn, 2);
        thicken(&piece, &mut drawn, Vec3::ZERO);
        puff(&piece, &mut drawn, &[], &[]);
        let cloth = 2 * 16 * 3;
        assert!(drawn.indices.len() > cloth);
        let at = |v: u32| Vec3::from(drawn.positions[v as usize]);
        // The cloth's height under the point (x, y).
        let under = |p: Vec3| {
            drawn.indices[..cloth].chunks_exact(3).find_map(|t| {
                let [a, b, c] = [at(t[0]), at(t[1]), at(t[2])];
                let area =
                    |p: Vec3, q: Vec3, r: Vec3| (q - p).truncate().perp_dot((r - p).truncate());
                let w = [area(p, b, c), area(a, p, c), area(a, b, p)].map(|w| w / area(a, b, c));
                w.iter()
                    .all(|&w| w >= -1.0e-4)
                    .then(|| w[0] * a.z + w[1] * b.z + w[2] * c.z)
            })
        };
        for t in drawn.indices[cloth..].chunks_exact(3) {
            for p in [at(t[0]), at(t[1]), at(t[2])] {
                let height = under(p).expect("over the piece");
                assert!(p.z >= height - 1.0e-6, "{p} under {height}");
            }
            let middle = (at(t[0]) + at(t[1]) + at(t[2])) / 3.0;
            assert!(middle.z >= under(middle).unwrap() - 1.0e-6, "{middle}");
            let face = (at(t[1]) - at(t[0])).cross(at(t[2]) - at(t[0]));
            assert!(face.z > 0.0, "it faces the right side: {face}");
        }
    }

    /// A quilt stays flat under a pocket that lies on it, also a little beside it: the pocket
    /// does not sink into the puff.
    #[test]
    fn a_quilt_lies_flat_under_a_piece_on_it() {
        let (piece, mut drawn) = grid();
        quilted(&mut drawn, 1);
        // A square of 0.1 m, 2 mm over the middle.
        let p = |x: f32, y: f32| Vec3::new(x, y, 0.002);
        let cover = [
            [p(0.45, 0.45), p(0.55, 0.45), p(0.55, 0.55)],
            [p(0.45, 0.45), p(0.55, 0.55), p(0.45, 0.55)],
        ];
        puff(&piece, &mut drawn, &[], &cover);
        let under = |p: &&[f32; 3]| (p[0] - 0.5).abs() <= 0.052 && (p[1] - 0.5).abs() <= 0.052;
        assert!(drawn.positions.iter().filter(under).count() > 0);
        assert!(drawn.positions.iter().filter(under).all(|p| p[2] == 0.0));
        assert!(drawn.positions.iter().any(|p| p[2] > 0.004));
    }

    /// A flap sewn onto a line inside the front lies on the front, not the front on the flap.
    #[test]
    fn a_piece_sewn_onto_a_line_covers_the_piece_with_the_line() {
        let square = |name: &str, id: u64, x: f64| {
            let points: Vec<String> = [(x, 0.0), (x + 100.0, 0.0), (x + 100.0, 100.0), (x, 100.0)]
                .iter()
                .enumerate()
                .map(|(i, (x, y))| {
                    format!(r#""{}": {{ "x": {x:?}, "y": {y:?} }}"#, id + 1 + i as u64)
                })
                .collect();
            let outline: Vec<String> = (1..5)
                .map(|i| {
                    format!(
                        r#"{{ "start": {}, "curve": {{ "type": "line" }} }}"#,
                        id + i
                    )
                })
                .collect();
            (format!(r#""id": {id}, "name": "{name}""#), points, outline)
        };
        let (front, mut points, outline) = square("Front", 1, 0.0);
        points.push(r#""13": { "x": 20.0, "y": 50.0 }, "14": { "x": 60.0, "y": 50.0 }"#.into());
        let (flap, flap_points, flap_outline) = square("Flap", 6, 200.0);
        let file = format!(
            r#"{{ "format": "toile", "version": 24, "nextId": 16, "project": {{ "name": "Sewn",
            "pieces": [
                {{ {front}, "points": {{ {} }}, "outline": [ {} ],
                  "internalLines": [{{ "id": 12, "points": [13, 14], "curves": [{{ "type": "line" }}] }}] }},
                {{ {flap}, "points": {{ {} }}, "outline": [ {} ] }}
            ],
            "seams": [{{ "id": 15, "number": 1, "a": {{ "piece": 6, "from": 9, "to": 10 }},
                "b": {{ "piece": 1, "from": 13, "to": 14 }}, "reversed": false }}] }} }}"#,
            points.join(","),
            outline.join(","),
            flap_points.join(","),
            flap_outline.join(",")
        );
        let mut engine = Engine::new();
        engine.load(file.as_bytes()).unwrap();
        assert_eq!(covering(&engine, PieceId(1)), [PieceId(6)]);
        assert_eq!(covering(&engine, PieceId(6)), []);
    }
}
