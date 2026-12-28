//! The fabric lab's test pieces (ticket 25) as a library: the native lab tests (`tests/lab.rs`)
//! and the browser's GPU check of the cantilever (ticket 18, `toile-web`) build the same strip.
//!
//! The lab has no collision and no floor (but [`folded_strip`], for the cloth's collision with
//! itself): the table is pinned vertices. The pattern plane is in
//! mm, the world in m (y up).

use glam::{DVec2, Vec3};
use toile_engine::PieceId;
use toile_engine::geometry::{Path, Point, Segment};
use toile_mesher::{Mesh, MeshInput, mesh};

use crate::{ClothPiece, ClothSetup, Fabric, SimParams};

/// The solver's gravity, m/s².
pub fn gravity() -> f64 {
    SimParams::INTERACTIVE.gravity.length() as f64
}

/// The warp and the weft for a warp at `degrees` from the pattern's y axis (0: the grainline
/// vertical, as on most pieces; the mesher's lattice rows run along x).
pub fn grain(degrees: f64) -> (DVec2, DVec2) {
    let a = degrees.to_radians();
    (DVec2::new(a.sin(), a.cos()), DVec2::new(a.cos(), -a.sin()))
}

/// A strip along the unit vector `along` (pattern plane, mm): `s` from `from` to `to` along it,
/// `t` from 0 to `width` across. Each `cut` (a value of `s`) is an internal line across the strip,
/// so that a row of vertices lies exactly on it (a table edge, a clamp line, a gauge mark).
pub fn strip(along: DVec2, from: f64, to: f64, width: f64, cuts: &[f64], h: f64) -> Mesh {
    let across = DVec2::new(-along.y, along.x);
    let at = |s: f64, t: f64| {
        let p = along * s + across * t;
        Point::new(p.x, p.y)
    };
    let mut stations = vec![from];
    stations.extend_from_slice(cuts);
    stations.push(to);
    // Corners at every cut, so that the cut lines end on outline vertices.
    let mut corners: Vec<Point> = stations.iter().map(|&s| at(s, 0.0)).collect();
    corners.extend(stations.iter().rev().map(|&s| at(s, width)));
    let outline = corners
        .iter()
        .enumerate()
        .map(|(i, &start)| {
            let to = corners[(i + 1) % corners.len()];
            (start, Segment::Line { to })
        })
        .collect();
    let mut input = MeshInput::new(outline, h);
    input.internal_lines = cuts
        .iter()
        .map(|&s| Path {
            start: at(s, 0.0),
            segments: vec![Segment::Line { to: at(s, width) }],
            closed: false,
        })
        .collect();
    mesh(&input).expect("a strip meshes")
}

/// A strip folded over onto itself (ticket 46: the cloth's collision with itself): `length` ×
/// `width` mm at edge `h` along the pattern's x, its first `bend` mm flat at y = 1 m and pinned (a
/// table), then a half turn of radius `radius` mm up, then the rest flat 2 `radius` above, back
/// over the first part. The mesh, the first positions (m), the pins and the pattern x where the
/// top part starts.
pub fn folded_strip(
    length: f64,
    width: f64,
    bend: f64,
    radius: f64,
    h: f64,
) -> (Mesh, Vec<Vec3>, Vec<u32>, f64) {
    let mesh = strip(DVec2::X, 0.0, length, width, &[], h);
    let top = bend + std::f64::consts::PI * radius;
    let positions = mesh
        .positions
        .iter()
        .map(|p| {
            let (s, t) = (p.x, p.y);
            let (x, y) = if s <= bend {
                (s, 0.0)
            } else if s <= top {
                let a = (s - bend) / radius;
                (bend + radius * a.sin(), radius * (1.0 - a.cos()))
            } else {
                (bend - (s - top), 2.0 * radius)
            };
            Vec3::new(
                (x * 1.0e-3) as f32,
                (1.0 + y * 1.0e-3) as f32,
                (t * 1.0e-3) as f32,
            )
        })
        .collect();
    let pins = vertices(&mesh, |p| p.x <= bend + 1.0e-9);
    (mesh, positions, pins, top)
}

/// The mesh vertices for which `keep` holds of their pattern position.
pub fn vertices(mesh: &Mesh, keep: impl Fn(DVec2) -> bool) -> Vec<u32> {
    (0..mesh.vertex_count() as u32)
        .filter(|&v| {
            let p = mesh.positions[v as usize];
            keep(DVec2::new(p.x, p.y))
        })
        .collect()
}

/// A piece of `fabric` on `mesh` with these first positions and pins.
pub fn piece(
    mesh: &Mesh,
    fabric: Fabric,
    (warp, weft): (DVec2, DVec2),
    positions: Vec<Vec3>,
    pins: Vec<u32>,
) -> ClothPiece<'_> {
    ClothPiece {
        piece: PieceId(1),
        mesh,
        generation: 1,
        warp,
        weft,
        mirror: None,
        fabric,
        positions,
        pins,
        gravity_start: None,
        layer: 0,
        elastic: Vec::new(),
        interfacing: Vec::new(),
        on_arm: false,
        on_back: false,
        on_torso: false,
        placed_on: None,
    }
}

/// The heavy elastica: an inextensible strip of length 1, clamped level at s = 0, bent by its own
/// weight, with `alpha = w l³ / B`. `B θ'' = −w (l − s) cos θ`, θ(0) = 0, θ'(l) = 0 (θ downward),
/// solved by shooting on θ'(0). The points (x, y) (y downward) at s = i / n.
pub fn elastica(alpha: f64, n: usize) -> Vec<DVec2> {
    let shoot = |k0: f64| {
        let ds = 1.0 / n as f64;
        let (mut theta, mut k) = (0.0f64, k0);
        let mut p = DVec2::ZERO;
        let mut points = vec![p];
        // RK4 on (θ, θ', x, y).
        let f = |s: f64, theta: f64, k: f64| {
            [
                k,
                -alpha * (1.0 - s) * theta.cos(),
                theta.cos(),
                theta.sin(),
            ]
        };
        for i in 0..n {
            let s = i as f64 * ds;
            let a = f(s, theta, k);
            let b = f(s + ds / 2.0, theta + ds / 2.0 * a[0], k + ds / 2.0 * a[1]);
            let c = f(s + ds / 2.0, theta + ds / 2.0 * b[0], k + ds / 2.0 * b[1]);
            let d = f(s + ds, theta + ds * c[0], k + ds * c[1]);
            let step = |j: usize| ds / 6.0 * (a[j] + 2.0 * b[j] + 2.0 * c[j] + d[j]);
            theta += step(0);
            k += step(1);
            p += DVec2::new(step(2), step(3));
            points.push(p);
        }
        (k, points)
    };
    // θ'(1) grows with θ'(0): bisect.
    let (mut low, mut high) = (0.0, alpha);
    for _ in 0..60 {
        let middle = 0.5 * (low + high);
        if shoot(middle).0 > 0.0 {
            high = middle;
        } else {
            low = middle;
        }
    }
    shoot(0.5 * (low + high)).1
}

/// The angle below the horizontal of the line from the clamp to the tip, degrees.
pub fn chord_angle(points: &[DVec2]) -> f64 {
    let tip = points[points.len() - 1];
    tip.y.atan2(tip.x).to_degrees()
}

/// The cantilever bending test (the principle of ASTM D1388): a strip 25 mm wide over a table
/// edge by twice its bending length `c = (B / w)^(1/3)`; at rest the line from the edge to the
/// tip falls 41.5° ([`Cantilever::expected`]). The table is 5 mm or more of pinned strip.
pub struct Cantilever {
    pub mesh: Mesh,
    pub fabric: Fabric,
    /// The bending length, mm.
    pub c: f64,
    /// The overhang, mm (2 c).
    pub overhang: f64,
    along: DVec2,
    alpha: f64,
    pins: Vec<u32>,
    tip: Vec<u32>,
}

impl Cantilever {
    /// The strip width, mm.
    pub const WIDTH: f64 = 25.0;

    /// The bending length (mm) of a warp strip (curved along the warp) or a weft strip.
    pub fn bending_length(fabric: &Fabric, warp_strip: bool) -> f64 {
        let bend = if warp_strip {
            fabric.bend_warp
        } else {
            fabric.bend_weft
        } as f64;
        (bend / (fabric.density() as f64 * gravity())).cbrt() * 1.0e3
    }

    /// The mesh edge (mm) of the lab's cantilever: `c / 8`, but at least 8 edges across the
    /// strip, `min(c, WIDTH) / 8` (ticket 45: at `c / 8` a long bending length leaves few edges
    /// across the 25 mm strip, whose outline edges have no hinge; canvas, c 42 mm, fell 44.6°
    /// and wool coating, c 27 mm weft, 44.7°, against 43.0° and 42.8° at `c / 16`).
    pub fn edge(fabric: &Fabric, warp_strip: bool) -> f64 {
        Self::bending_length(fabric, warp_strip).min(Self::WIDTH) / 8.0
    }

    /// The strip of `fabric` along the warp or the weft, mesh edge `h` (mm).
    pub fn new(fabric: Fabric, warp_strip: bool, h: f64) -> Self {
        let bend = if warp_strip {
            fabric.bend_warp
        } else {
            fabric.bend_weft
        } as f64;
        let w = fabric.density() as f64 * gravity();
        let c = Self::bending_length(&fabric, warp_strip);
        let overhang = 2.0 * c;
        let clamp = (4.0 * h).max(5.0);
        let grain = grain(0.0);
        let along = if warp_strip { grain.0 } else { grain.1 };
        let mesh = strip(along, -clamp, overhang, Self::WIDTH, &[0.0], h);
        let s_of = |p: DVec2| p.dot(along);
        let pins = vertices(&mesh, |p| s_of(p) <= 1.0e-9);
        let tip = vertices(&mesh, |p| s_of(p) >= overhang - 1.0e-9);
        Self {
            mesh,
            fabric,
            c,
            overhang,
            along,
            alpha: (overhang * 1.0e-3).powi(3) * w / bend,
            pins,
            tip,
        }
    }

    /// The angle at rest that the elastica gives (l = 2c: w l³ / B = 8), degrees. ASTM D1388
    /// uses 41.5°; the exact elastica gives the same to 0.1°.
    pub fn expected() -> f64 {
        chord_angle(&elastica(8.0, 400))
    }

    /// The system, started from the elastica of `w l³ / B × factor` (a start bent less than the
    /// rest shape for a factor below 1, more above): the low-frequency bending modes settle
    /// slowly, so two runs from both sides bracket the rest angle. The strip lies along +x at
    /// height 0, the table edge at x = 0; across is +z.
    pub fn setup(&self, factor: f64) -> ClothSetup {
        let across = DVec2::new(-self.along.y, self.along.x);
        let shape = elastica(self.alpha * factor, 400);
        let positions = self
            .mesh
            .positions
            .iter()
            .map(|p| {
                let p = DVec2::new(p.x, p.y);
                let (s, t) = (p.dot(self.along), p.dot(across) * 1.0e-3);
                let q = if s <= 0.0 {
                    DVec2::new(s * 1.0e-3, 0.0)
                } else {
                    let u = (s / self.overhang * 400.0).min(400.0);
                    let i = (u.floor() as usize).min(399);
                    shape[i].lerp(shape[i + 1], u - i as f64) * self.overhang * 1.0e-3
                };
                Vec3::new(q.x as f32, -q.y as f32, t as f32)
            })
            .collect();
        ClothSetup::build(&[piece(
            &self.mesh,
            self.fabric,
            grain(0.0),
            positions,
            self.pins.clone(),
        )])
    }

    /// The angle below the horizontal of the line from the table edge to the tip, degrees, for
    /// the positions `x` by slot (`slots`: the slot of each mesh vertex, `PieceSlots::slots`).
    pub fn angle(&self, x: &[Vec3], slots: &[u32]) -> f64 {
        let sum: Vec3 = self
            .tip
            .iter()
            .map(|&v| x[slots[v as usize] as usize])
            .sum();
        let p = sum / self.tip.len() as f32;
        (-p.y as f64).atan2(p.x as f64).to_degrees()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_elastica_of_twice_the_bending_length_falls_41_5_degrees() {
        assert!((Cantilever::expected() - 41.5).abs() < 0.1);
    }

    #[test]
    fn the_start_shape_has_the_elastica_angle() {
        let lab = Cantilever::new(Fabric::COTTON, true, 5.0);
        let setup = lab.setup(1.0);
        let angle = lab.angle(&setup.positions, &setup.pieces[0].slots);
        assert!((angle - Cantilever::expected()).abs() < 0.5, "{angle}");
    }
}
