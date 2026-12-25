//! A lighter copy of a mesh for the live view (v2 ticket 22): triangles are taken away by
//! collapsing edges, the cheapest first (quadric error metrics). A vertex that stays keeps its
//! place and everything that belongs to it, so the light copy is only a second list of indices
//! into the same vertices: it is fitted, lit and textured as the full mesh is.
//!
//! The surface may split a vertex at a texture seam (`weld` gives the place of each vertex). An
//! edge along a seam collapses only along the seam, so no triangle reaches from one part of the
//! texture into another. A collapse also costs how far it moves the texture on the surface, so
//! that what is painted stays where it was (the hem of the base layer is a line in the texture).

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use glam::{DVec2, DVec3, Vec3};

/// A quadric: the sum of the squared distances to planes, as a symmetric 4 × 4 matrix.
#[derive(Debug, Clone, Copy, Default)]
struct Quadric([f64; 10]);

impl Quadric {
    fn plane(n: DVec3, p: DVec3, weight: f64) -> Quadric {
        let d = -n.dot(p);
        let q = [
            n.x * n.x,
            n.x * n.y,
            n.x * n.z,
            n.x * d,
            n.y * n.y,
            n.y * n.z,
            n.y * d,
            n.z * n.z,
            n.z * d,
            d * d,
        ];
        Quadric(q.map(|v| v * weight))
    }

    fn add(&mut self, other: &Quadric) {
        for (a, b) in self.0.iter_mut().zip(other.0) {
            *a += b;
        }
    }

    fn at(&self, p: DVec3) -> f64 {
        let [a, b, c, d, e, f, g, h, i, j] = self.0;
        a * p.x * p.x
            + 2.0 * (b * p.x * p.y + c * p.x * p.z + d * p.x)
            + e * p.y * p.y
            + 2.0 * (f * p.y * p.z + g * p.y)
            + h * p.z * p.z
            + 2.0 * i * p.z
            + j
    }
}

struct Mesh<'a> {
    positions: &'a [Vec3],
    uvs: &'a [[f32; 2]],
    weld: &'a [u32],
    importance: &'a [f32],
    /// Three render vertices per triangle.
    triangles: Vec<[u32; 3]>,
    alive: Vec<bool>,
    /// The triangles at each place (indexed by the welded vertex).
    at: Vec<Vec<u32>>,
    quadrics: Vec<Quadric>,
    removed: Vec<bool>,
    version: Vec<u32>,
    /// No collapse makes an edge longer than this (squared).
    longest: f64,
}

/// An edge in the queue: its cost (bits of a non-negative f64 order as the number does), the
/// place that goes, the place it goes to, and their versions when the cost was found.
type Candidate = Reverse<(u64, u32, u32, u32, u32)>;

impl Mesh<'_> {
    fn point(&self, place: u32) -> DVec3 {
        self.positions[place as usize].as_dvec3()
    }

    fn corners(&self, t: u32) -> [u32; 3] {
        self.triangles[t as usize].map(|v| self.weld[v as usize])
    }

    fn normal(&self, c: [u32; 3]) -> DVec3 {
        let [a, b, d] = c.map(|i| self.point(i));
        (b - a).cross(d - a)
    }

    fn live(&self, place: u32) -> impl Iterator<Item = u32> + '_ {
        self.at[place as usize]
            .iter()
            .copied()
            .filter(|&t| self.alive[t as usize])
    }

    fn neighbours(&self, place: u32) -> Vec<u32> {
        let mut out: Vec<u32> = self
            .live(place)
            .flat_map(|t| self.corners(t))
            .filter(|&p| p != place)
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The render vertex of each corner of triangle `t` at the place `p`.
    fn wedge(&self, t: u32, p: u32) -> Option<u32> {
        self.triangles[t as usize]
            .iter()
            .copied()
            .find(|&v| self.weld[v as usize] == p)
    }

    /// Whether the edge between `u` and `v` has one triangle only (the mesh's rim).
    fn rim(&self, u: u32, v: u32) -> bool {
        self.live(u)
            .filter(|&t| self.corners(t).contains(&v))
            .count()
            == 1
    }

    /// How far the texture moves where `u` is, if `u` collapses to `v`: the squared distance in
    /// texture units between the texture at `u` and what the new triangles show there, times
    /// their area; summed over the sides of a seam.
    fn texture_shift(&self, u: u32, v: u32) -> f64 {
        let shared: Vec<u32> = self
            .live(u)
            .filter(|&t| self.corners(t).contains(&v))
            .collect();
        let new: Vec<[u32; 3]> = self
            .live(u)
            .filter(|t| !shared.contains(t))
            .filter_map(|t| {
                let from = self.wedge(t, u)?;
                let onto = shared
                    .iter()
                    .find(|&&s| self.wedge(s, u) == Some(from))
                    .and_then(|&s| self.wedge(s, v))?;
                Some(self.triangles[t as usize].map(|c| if c == from { onto } else { c }))
            })
            .collect();
        let p = self.point(u);
        let uv_of = |w: u32| DVec2::from(self.uvs[w as usize].map(f64::from));
        let mut shift = 0.0;
        let mut seen: Vec<u32> = Vec::new();
        for t in self.live(u) {
            let Some(from) = self.wedge(t, u) else {
                continue;
            };
            if seen.contains(&from) {
                continue;
            }
            seen.push(from);
            // The new triangle that lies nearest to where `u` was, on this side of the seam.
            let best = new
                .iter()
                .map(|t| {
                    let [a, b, c] = t.map(|w| self.point(self.weld[w as usize]));
                    let n = (b - a).cross(c - a);
                    let l = n.length_squared().max(1e-30);
                    let wb = (p - a).cross(c - a).dot(n) / l;
                    let wc = (b - a).cross(p - a).dot(n) / l;
                    let weights = [1.0 - wb - wc, wb, wc].map(|w| w.clamp(0.0, 1.0));
                    let sum: f64 = weights.iter().sum();
                    let at = (a * weights[0] + b * weights[1] + c * weights[2]) / sum;
                    let uv = (uv_of(t[0]) * weights[0]
                        + uv_of(t[1]) * weights[1]
                        + uv_of(t[2]) * weights[2])
                        / sum;
                    (at.distance_squared(p), uv, l.sqrt() / 2.0)
                })
                .filter(|(_, uv, _)| uv.distance(uv_of(from)) < 0.2)
                .min_by(|x, y| x.0.total_cmp(&y.0));
            if let Some((_, uv, area)) = best {
                shift += uv.distance_squared(uv_of(from)) * area;
            }
        }
        shift
    }

    fn cost(&self, u: u32, v: u32) -> f64 {
        let mut q = self.quadrics[u as usize];
        q.add(&self.quadrics[v as usize]);
        let length = self.point(u).distance_squared(self.point(v));
        // The second term keeps triangles of a like size where the surface is flat.
        (q.at(self.point(v)).max(0.0) + 1e-9 * length * length.sqrt() + self.texture_shift(u, v))
            * f64::from(self.importance[u as usize])
    }

    fn push(&self, queue: &mut BinaryHeap<Candidate>, u: u32, v: u32) {
        queue.push(Reverse((
            self.cost(u, v).to_bits(),
            u,
            v,
            self.version[u as usize],
            self.version[v as usize],
        )));
    }

    /// Moves every corner at `u` to `v`, if that keeps the mesh and its seams whole. Returns the
    /// number of triangles that went.
    fn collapse(&mut self, u: u32, v: u32) -> Option<usize> {
        let around: Vec<u32> = self.live(u).collect();
        let shared: Vec<u32> = around
            .iter()
            .copied()
            .filter(|&t| self.corners(t).contains(&v))
            .collect();
        if shared.is_empty() || shared.len() > 2 {
            return None;
        }
        // The only places next to both are the third corners of the shared triangles.
        let third: Vec<u32> = shared
            .iter()
            .flat_map(|&t| self.corners(t))
            .filter(|&p| p != u && p != v)
            .collect();
        let near_v = self.neighbours(v);
        if self
            .neighbours(u)
            .iter()
            .any(|p| near_v.binary_search(p).is_ok() && !third.contains(p))
        {
            return None;
        }
        // A rim vertex moves along the rim only.
        let on_rim = self.neighbours(u).iter().any(|&p| self.rim(u, p));
        if on_rim && !self.rim(u, v) {
            return None;
        }
        // Each side of a seam at `u` needs its own side of the seam at `v`.
        let mut to: Vec<(u32, u32)> = Vec::new();
        for &t in &shared {
            let (from, onto) = (self.wedge(t, u)?, self.wedge(t, v)?);
            match to.iter().find(|(f, _)| *f == from) {
                Some(&(_, other)) if other != onto => return None,
                Some(_) => {}
                None => to.push((from, onto)),
            }
        }
        let mut moved = Vec::new();
        for &t in around.iter().filter(|t| !shared.contains(t)) {
            let from = self.wedge(t, u)?;
            let &(_, onto) = to.iter().find(|(f, _)| *f == from)?;
            let old = self.corners(t);
            let new = old.map(|p| if p == u { v } else { p });
            let (a, b) = (self.normal(old), self.normal(new));
            // No triangle folds over or becomes a sliver.
            if b.length() < 1e-12 || a.normalize_or_zero().dot(b.normalize_or_zero()) < 0.35 {
                return None;
            }
            let far =
                |p: &u32| *p != v && self.point(*p).distance_squared(self.point(v)) > self.longest;
            if new.iter().any(far) {
                return None;
            }
            moved.push((t, from, onto));
        }
        for &t in &shared {
            self.alive[t as usize] = false;
        }
        for (t, from, onto) in moved {
            for corner in &mut self.triangles[t as usize] {
                if *corner == from {
                    *corner = onto;
                }
            }
            self.at[v as usize].push(t);
        }
        self.removed[u as usize] = true;
        let q = self.quadrics[u as usize];
        self.quadrics[v as usize].add(&q);
        Some(shared.len())
    }
}

/// The indices of a copy of the mesh with about `target` triangles. `uvs` has one per vertex
/// (empty: the surface has no texture).
///
/// `weld` gives each vertex the lowest index of a vertex at its place (itself where the surface
/// does not split it). `importance` is how much the form at a vertex matters (1: as usual); it is
/// read at the welded vertex. No new edge is longer than `longest`: a long one spans a curve of
/// the body and bulges out of it. The result uses a subset of the same vertices.
pub fn decimate(
    positions: &[Vec3],
    uvs: &[[f32; 2]],
    weld: &[u32],
    importance: &[f32],
    indices: &[u32],
    target: usize,
    longest: f32,
) -> Vec<u32> {
    let triangles: Vec<[u32; 3]> = indices
        .chunks_exact(3)
        .map(|t| [t[0], t[1], t[2]])
        .collect();
    let mut at = vec![Vec::new(); positions.len()];
    for (t, triangle) in triangles.iter().enumerate() {
        for &v in triangle {
            at[weld[v as usize] as usize].push(t as u32);
        }
    }
    let no_uvs;
    let uvs = if uvs.is_empty() {
        no_uvs = vec![[0.0; 2]; positions.len()];
        &no_uvs
    } else {
        uvs
    };
    let mut mesh = Mesh {
        positions,
        uvs,
        weld,
        importance,
        alive: vec![true; triangles.len()],
        triangles,
        at,
        quadrics: vec![Quadric::default(); positions.len()],
        removed: vec![false; positions.len()],
        version: vec![0; positions.len()],
        longest: f64::from(longest) * f64::from(longest),
    };
    let mut left = 0;
    for t in 0..mesh.triangles.len() as u32 {
        let corners = mesh.corners(t);
        if corners[0] == corners[1] || corners[1] == corners[2] || corners[2] == corners[0] {
            mesh.alive[t as usize] = false;
            continue;
        }
        left += 1;
        let normal = mesh.normal(corners);
        let area = normal.length() / 2.0;
        let q = Quadric::plane(normal.normalize_or_zero(), mesh.point(corners[0]), area);
        for p in corners {
            mesh.quadrics[p as usize].add(&q);
        }
        // The rim holds its line: a plane through each rim edge, upright to the triangle.
        for k in 0..3 {
            let (a, b) = (corners[k], corners[(k + 1) % 3]);
            if mesh.rim(a, b) {
                let edge = mesh.point(b) - mesh.point(a);
                let upright = edge.cross(normal).normalize_or_zero();
                let q = Quadric::plane(upright, mesh.point(a), edge.length_squared() * 10.0);
                mesh.quadrics[a as usize].add(&q);
                mesh.quadrics[b as usize].add(&q);
            }
        }
    }
    let mut queue = BinaryHeap::new();
    for place in 0..positions.len() as u32 {
        if weld[place as usize] == place {
            for other in mesh.neighbours(place) {
                mesh.push(&mut queue, place, other);
            }
        }
    }
    while left > target {
        let Some(Reverse((_, u, v, of_u, of_v))) = queue.pop() else {
            break;
        };
        let stale = mesh.removed[u as usize]
            || mesh.removed[v as usize]
            || mesh.version[u as usize] != of_u
            || mesh.version[v as usize] != of_v;
        if stale {
            continue;
        }
        let Some(gone) = mesh.collapse(u, v) else {
            continue;
        };
        left -= gone;
        mesh.version[v as usize] += 1;
        for other in mesh.neighbours(v) {
            mesh.push(&mut queue, v, other);
            mesh.push(&mut queue, other, v);
        }
    }
    mesh.triangles
        .iter()
        .zip(&mesh.alive)
        .filter(|(_, alive)| **alive)
        .flat_map(|(t, _)| *t)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A flat square of `n × n` cells, split along x = n / 2 as a texture seam splits a surface.
    fn grid(n: u32) -> (Vec<Vec3>, Vec<u32>, Vec<u32>) {
        let mut positions = Vec::new();
        for y in 0..=n {
            for x in 0..=n {
                positions.push(Vec3::new(x as f32, y as f32, 0.0));
            }
        }
        let places = positions.len() as u32;
        let mut weld: Vec<u32> = (0..places).collect();
        // The right half has its own vertices along the seam.
        let mut copy = std::collections::HashMap::new();
        for y in 0..=n {
            let original = y * (n + 1) + n / 2;
            copy.insert(original, positions.len() as u32);
            positions.push(positions[original as usize]);
            weld.push(original);
        }
        let mut indices = Vec::new();
        for y in 0..n {
            for x in 0..n {
                let i = y * (n + 1) + x;
                for t in [[i, i + 1, i + n + 2], [i, i + n + 2, i + n + 1]] {
                    indices.extend(t.map(|v| match copy.get(&v) {
                        Some(&c) if x >= n / 2 => c,
                        _ => v,
                    }));
                }
            }
        }
        (positions, weld, indices)
    }

    fn area(positions: &[Vec3], indices: &[u32]) -> f32 {
        indices
            .chunks_exact(3)
            .map(|t| {
                let [a, b, c] = [0, 1, 2].map(|k| positions[t[k] as usize]);
                (b - a).cross(c - a).z / 2.0
            })
            .sum()
    }

    #[test]
    fn a_flat_square_keeps_its_area_its_rim_and_its_seam() {
        let (positions, weld, indices) = grid(8);
        let importance = vec![1.0; positions.len()];
        let light = decimate(
            &positions,
            &[],
            &weld,
            &importance,
            &indices,
            20,
            f32::INFINITY,
        );
        assert!(
            light.len() / 3 <= 24,
            "{} triangles of {}",
            light.len() / 3,
            indices.len() / 3
        );
        // No triangle folded over, none left a hole and the outline is the square's.
        assert!((area(&positions, &light) - 64.0).abs() < 1e-3);
        // No triangle uses the vertices of both sides of the seam.
        for t in light.chunks_exact(3) {
            let xs: Vec<f32> = t.iter().map(|&i| positions[i as usize].x).collect();
            assert!(
                xs.iter().all(|&x| x <= 4.0) || xs.iter().all(|&x| x >= 4.0),
                "a triangle reaches over the seam: {xs:?}"
            );
        }
    }

    #[test]
    fn a_target_of_all_triangles_changes_nothing() {
        let (positions, weld, indices) = grid(4);
        let importance = vec![1.0; positions.len()];
        assert_eq!(
            decimate(
                &positions,
                &[],
                &weld,
                &importance,
                &indices,
                indices.len() / 3,
                f32::INFINITY
            ),
            indices
        );
    }
}
