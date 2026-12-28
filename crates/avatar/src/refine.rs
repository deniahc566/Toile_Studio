//! A finer head for the person (v2 ticket 44). The data's head is coarse at the jaw, the nose
//! and the ears; the files stay as they are and the head is split after the fit, one step of
//! Loop's subdivision (1987):
//!
//! - an edge inside the head gets a point of its two ends and the two vertices across from it,
//! - a vertex inside the head moves toward the mean of its neighbours,
//! - the rims (the eyes, the mouth, the border to the coarse mesh) stay where they are, so the
//!   eyes and the lashes still fit and the border has no crack.
//!
//! A triangle is split by the number of its edges that have a midpoint. A texture seam splits a
//! point of the body into several vertices: they all take the point's place.

use std::collections::{BTreeMap, HashMap, HashSet};

use glam::Vec3;

use crate::person::vertex_normals;
use crate::person_mesh::VERTEX_FLOATS;

/// Splits the head's triangles of one surface in four, adding vertices to `vertices`
/// ([`VERTEX_FLOATS`] floats each). `point`: for each of the old vertices, the point of the body
/// that it is. `fine`: whether each point is of the head. Returns the finer triangles of
/// `indices` and of `live`, the live view's lighter list over the same vertices: its head
/// triangles are those of `indices`, so both lists share the new vertices.
pub fn refine(
    vertices: &mut Vec<f32>,
    point: &[u32],
    fine: &[bool],
    indices: &[u32],
    live: &[u32],
) -> (Vec<u32>, Vec<u32>) {
    let old = vertices.len() / VERTEX_FLOATS;
    let mut places = vec![Vec3::ZERO; fine.len()];
    for i in 0..old {
        places[point[i] as usize] = read(vertices, i, 0);
    }
    // Across each edge of the body's points: the third corners of its triangles.
    // In order: the sums below are of floats, and two fits must give the same bytes.
    let mut across: BTreeMap<(u32, u32), Vec<u32>> = BTreeMap::new();
    for t in indices.chunks_exact(3) {
        for k in 0..3 {
            let [a, b, c] = [0, 1, 2].map(|i| point[t[(k + i) % 3] as usize]);
            across.entry((a.min(b), a.max(b))).or_default().push(c);
        }
    }
    let mut held: Vec<bool> = fine.iter().map(|&f| !f).collect();
    let mut around: Vec<(Vec3, u32)> = vec![(Vec3::ZERO, 0); fine.len()];
    for (&(a, b), third) in &across {
        let [i, j] = [a as usize, b as usize];
        // A rim, or the border of the head.
        if third.len() != 2 || !(fine[i] && fine[j]) {
            held[i] = true;
            held[j] = true;
        }
        around[i] = (around[i].0 + places[j], around[i].1 + 1);
        around[j] = (around[j].0 + places[i], around[j].1 + 1);
    }
    // Where the surface folds sharply (the lids' corners, the ear's folds) a smoothed triangle
    // can turn against the one it was cut from. Such a triangle is cut flat instead: its corners
    // stay and its edges get their middles.
    let mut flat: HashSet<(u32, u32)> = HashSet::new();
    let (full, light, point, points) = loop {
        let moved: Vec<Vec3> = places
            .iter()
            .zip(&around)
            .zip(&held)
            .map(|((&p, &(sum, n)), &held)| {
                if held || n < 3 {
                    return p;
                }
                let share = if n == 3 {
                    3.0 / 16.0
                } else {
                    3.0 / (8.0 * n as f32)
                };
                p * (1.0 - n as f32 * share) + sum * share
            })
            .collect();
        vertices.truncate(old * VERTEX_FLOATS);
        for i in 0..old {
            moved[point[i] as usize].write_to_slice(&mut vertices[i * VERTEX_FLOATS..][..3]);
        }
        let mut split = Split {
            vertices: &mut *vertices,
            point: point.to_vec(),
            fine,
            places: &places,
            across: &across,
            flat: &flat,
            midpoints: HashMap::new(),
            of_edge: HashMap::new(),
            points: fine.len(),
        };
        let full = split.triangles(indices);
        let light = split.triangles(live);
        let (of, points) = (split.point, split.points);
        let turned = turned_parents(vertices, &of, &places, fine, indices, &full);
        let before = (flat.len(), held.iter().filter(|&&h| h).count());
        for parent in turned {
            let corner = [0, 1, 2].map(|k| point[parent[k] as usize]);
            for k in 0..3 {
                let (a, b) = (corner[k], corner[(k + 1) % 3]);
                flat.insert((a.min(b), a.max(b)));
                held[a as usize] = true;
            }
        }
        if before == (flat.len(), held.iter().filter(|&&h| h).count()) {
            break (full, light, of, points);
        }
    };

    // The smooth normals of the finer surface, where it is finer.
    let mut positions = vec![Vec3::ZERO; points];
    for (i, &p) in point.iter().enumerate() {
        positions[p as usize] = read(vertices, i, 0);
    }
    let triangles = full.chunks_exact(3).map(|t| [t[0], t[1], t[2]]);
    let by_point = triangles.map(|t| t.map(|i| point[i as usize]));
    let normals = vertex_normals(&positions, by_point, |p| p);
    for (i, &p) in point.iter().enumerate() {
        if fine.get(p as usize).copied().unwrap_or(true) {
            normals[p as usize].write_to_slice(&mut vertices[i * VERTEX_FLOATS + 3..][..3]);
        }
    }
    (full, light)
}

/// The triangles of `indices` with a child in `full` that faces against them. `full` is in the
/// order of `indices`, one child more for each edge of the head.
fn turned_parents<'a>(
    vertices: &[f32],
    point: &[u32],
    places: &[Vec3],
    fine: &[bool],
    indices: &'a [u32],
    full: &[u32],
) -> Vec<&'a [u32]> {
    let mut children = full.chunks_exact(3);
    indices
        .chunks_exact(3)
        .filter(|parent| {
            let corner = [0, 1, 2].map(|k| point[parent[k] as usize] as usize);
            let split = (0..3)
                .filter(|&k| fine[corner[k]] && fine[corner[(k + 1) % 3]])
                .count();
            let [a, b, c] = corner.map(|i| places[i]);
            let face = (b - a).cross(c - a);
            let mut turned = false;
            for child in children.by_ref().take(split + 1) {
                let [a, b, c] = [0, 1, 2].map(|k| read(vertices, child[k] as usize, 0));
                let new = (b - a).cross(c - a);
                turned |= split > 0 && new.length() > 1e-9 && new.dot(face) <= 0.0;
            }
            turned
        })
        .collect()
}

fn read(vertices: &[f32], i: usize, at: usize) -> Vec3 {
    Vec3::from_slice(&vertices[i * VERTEX_FLOATS + at..][..3])
}

struct Split<'a> {
    vertices: &'a mut Vec<f32>,
    /// The point of each vertex; midpoints of an edge of points are a point of their own.
    point: Vec<u32>,
    fine: &'a [bool],
    /// Where each old point was before any move.
    places: &'a [Vec3],
    across: &'a BTreeMap<(u32, u32), Vec<u32>>,
    /// Edges that are cut at their middle.
    flat: &'a HashSet<(u32, u32)>,
    midpoints: HashMap<(u32, u32), u32>,
    of_edge: HashMap<(u32, u32), u32>,
    points: usize,
}

impl Split<'_> {
    fn triangles(&mut self, indices: &[u32]) -> Vec<u32> {
        let mut out = Vec::with_capacity(4 * indices.len());
        for t in indices.chunks_exact(3) {
            let corner = [t[0], t[1], t[2]];
            let mid: [Option<u32>; 3] =
                std::array::from_fn(|k| self.midpoint(corner[k], corner[(k + 1) % 3]));
            match mid {
                [None, None, None] => out.extend(corner),
                [Some(a), Some(b), Some(c)] => {
                    let [p, q, r] = corner;
                    out.extend([p, a, c, a, q, b, c, b, r, a, b, c]);
                }
                _ => {
                    // Turn the triangle so that its first edge is split and its last is not.
                    let k = (0..3)
                        .find(|&k| mid[k].is_some() && mid[(k + 2) % 3].is_none())
                        .expect("one or two edges are split");
                    let [p, q, r] = std::array::from_fn(|i| corner[(k + i) % 3]);
                    let a = mid[k].expect("split");
                    match mid[(k + 1) % 3] {
                        None => out.extend([p, a, r, a, q, r]),
                        Some(b) => {
                            out.extend([a, q, b]);
                            // The rest is four-sided: cut along its shorter diagonal.
                            let length = |x, y| {
                                read(self.vertices, x as usize, 0).distance(read(
                                    self.vertices,
                                    y as usize,
                                    0,
                                ))
                            };
                            if length(p, b) <= length(a, r) {
                                out.extend([p, a, b, p, b, r]);
                            } else {
                                out.extend([p, a, r, a, b, r]);
                            }
                        }
                    }
                }
            }
        }
        out
    }

    /// The vertex at the middle of the edge, if the edge is one of the head's.
    fn midpoint(&mut self, a: u32, b: u32) -> Option<u32> {
        let [i, j] = [a, b].map(|v| self.point[v as usize]);
        // Only an edge of the full mesh: a lighter list's own edges stay whole.
        if !(self.fine[i as usize] && self.fine[j as usize])
            || !self.across.contains_key(&(i.min(j), i.max(j)))
        {
            return None;
        }
        let ends = (a.min(b), a.max(b));
        if let Some(&m) = self.midpoints.get(&ends) {
            return Some(m);
        }
        let edge = (i.min(j), i.max(j));
        let [p, q] = [i, j].map(|v| self.places[v as usize]);
        let place = match self.across.get(&edge).map(Vec::as_slice) {
            Some(&[c, d]) if !self.flat.contains(&edge) => {
                (p + q) * 0.375 + (self.places[c as usize] + self.places[d as usize]) * 0.125
            }
            // A rim.
            _ => (p + q) / 2.0,
        };
        let middle: [f32; VERTEX_FLOATS] = std::array::from_fn(|k| {
            (self.vertices[a as usize * VERTEX_FLOATS + k]
                + self.vertices[b as usize * VERTEX_FLOATS + k])
                / 2.0
        });
        let index = (self.vertices.len() / VERTEX_FLOATS) as u32;
        self.vertices.extend(middle);
        place.write_to_slice(&mut self.vertices[index as usize * VERTEX_FLOATS..][..3]);
        let points = &mut self.points;
        let own = *self.of_edge.entry(edge).or_insert_with(|| {
            *points += 1;
            (*points - 1) as u32
        });
        self.point.push(own);
        self.midpoints.insert(ends, index);
        Some(index)
    }
}
