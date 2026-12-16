//! Dragging the cloth (ticket 17): a spring pulls one vertex toward a target, and [`pick`] finds
//! the vertex under the pointer.
//!
//! - The spring adds `½ k |x − target|²` to the dragged vertex's block in `solve`: force
//!   `k (target − x)`, Hessian `k I` (the same in `cpu.rs` and `solver.wgsl`). One vertex at a
//!   time. The GPU gets it as a uniform (slot, target, stiffness: `gpu::DragUniform`), written
//!   only when the pointer moves; nothing comes back each frame.
//! - [`pick`] runs on positions that the caller has on the CPU: read back once when the pointer
//!   goes down (`GpuCloth::read_positions`), or the CPU solver's.
//! - [`Drag::for_setup`] keeps a drag safe for the solvers: a pinned slot is not dragged, the
//!   stiffness is at most [`Drag::MAX_STIFFNESS`], and the target is at most [`Drag::MAX_REACH`]
//!   from the slot's first position (a far target would stretch triangles past what f32 can
//!   hold).

use glam::{DVec3, Vec3};

use crate::setup::ClothSetup;

/// One vertex pulled toward a target by a spring.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drag {
    /// The dragged slot.
    pub slot: u32,
    /// Where the spring pulls it, metres.
    pub target: Vec3,
    /// The spring, N/m. 0: no pull.
    pub stiffness: f32,
}

impl Drag {
    /// The spring of a pointer drag, N/m. Much softer than the cloth around one vertex (stretch
    /// 10³ N/m): the vertex follows the pointer when the cloth comes with it, but when the pins
    /// (or, from ticket 15, the body) hold the cloth back, the spring gives, and the cloth
    /// stretches 20–25 % at most around the vertex. A stiffer spring (200–2000 N/m) stretches the
    /// triangles around the vertex so far that, after the release, the interactive budget does
    /// not take that energy out: the cloth swings farther than it was pulled, for seconds. With
    /// 50 N/m, pulls of 5–14 cm on 20–30 mm meshes come to rest within 5 s after the release.
    pub const STIFFNESS: f32 = 50.0;
    /// The stiffest spring the solvers take, N/m.
    pub const MAX_STIFFNESS: f32 = 1.0e5;
    /// The farthest a target can be from the slot's first position, m.
    pub const MAX_REACH: f32 = 2.0;

    /// A drag of `slot` toward `target` with the pointer's spring ([`Drag::STIFFNESS`]).
    pub fn new(slot: u32, target: Vec3) -> Self {
        Self {
            slot,
            target,
            stiffness: Self::STIFFNESS,
        }
    }

    /// The drag as the solvers of `setup` use it: `None` if the slot is not in the setup or is
    /// pinned, or the target or the stiffness is not a number; else the stiffness clamped to
    /// 0–[`Drag::MAX_STIFFNESS`] and the target moved to at most [`Drag::MAX_REACH`] from the
    /// slot's first position.
    pub fn for_setup(self, setup: &ClothSetup) -> Option<Drag> {
        let slot = self.slot as usize;
        if slot >= setup.vertex_count()
            || setup.pinned[slot]
            || !self.target.is_finite()
            || self.stiffness.is_nan()
        {
            return None;
        }
        let first = setup.positions[slot];
        let offset = self.target - first;
        let target = if offset.length() > Self::MAX_REACH {
            first + offset.normalize() * Self::MAX_REACH
        } else {
            self.target
        };
        Some(Drag {
            slot: self.slot,
            target,
            stiffness: self.stiffness.clamp(0.0, Self::MAX_STIFFNESS),
        })
    }

    /// The spring energy with the vertex at `x`, J.
    pub fn energy(&self, x: Vec3) -> f32 {
        0.5 * self.stiffness * (x - self.target).length_squared()
    }
}

/// The cloth under a ray.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pick {
    /// The vertex to drag: the corner of the hit triangle nearest to the hit point that is not
    /// pinned.
    pub slot: u32,
    /// The distance along the ray to the hit point, m.
    pub distance: f64,
    /// The hit point on the cloth, m.
    pub point: DVec3,
}

/// The vertex to drag under the ray `origin + t direction` (`direction` a unit vector): the
/// nearest triangle that the ray meets (two-sided, Möller–Trumbore in f64), then its corner
/// nearest to the hit point that is not pinned. `None` if the ray meets no triangle, or the
/// nearest one has only pinned corners. `positions` has one position per slot.
pub fn pick(
    setup: &ClothSetup,
    positions: &[Vec3],
    origin: DVec3,
    direction: DVec3,
) -> Option<Pick> {
    let at = |slot: u32| positions.get(slot as usize).map(|p| p.as_dvec3());
    let mut nearest: Option<(f64, [u32; 3])> = None;
    for triangle in &setup.triangles {
        let corners = [triangle.v[0], triangle.v[1], triangle.v[2]];
        let (Some(a), Some(b), Some(c)) = (at(corners[0]), at(corners[1]), at(corners[2])) else {
            continue;
        };
        if let Some(t) = ray_triangle(origin, direction, a, b, c)
            && nearest.is_none_or(|(n, _)| t < n)
        {
            nearest = Some((t, corners));
        }
    }
    let (distance, corners) = nearest?;
    let point = origin + direction * distance;
    corners
        .iter()
        .filter(|&&slot| !setup.pinned[slot as usize])
        .map(|&slot| (slot, positions[slot as usize].as_dvec3().distance(point)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(slot, _)| Pick {
            slot,
            distance,
            point,
        })
}

/// The distance along the ray to the triangle (either side), if the ray meets it.
fn ray_triangle(origin: DVec3, direction: DVec3, a: DVec3, b: DVec3, c: DVec3) -> Option<f64> {
    let (e1, e2) = (b - a, c - a);
    let p = direction.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-14 {
        return None;
    }
    let inverse = 1.0 / det;
    let s = origin - a;
    let u = s.dot(p) * inverse;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = direction.dot(q) * inverse;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = e2.dot(q) * inverse;
    (t > 0.0).then_some(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ray_meets_a_triangle_from_both_sides() {
        let [a, b, c] = [DVec3::ZERO, DVec3::X, DVec3::Y];
        let hit = ray_triangle(DVec3::new(0.2, 0.2, 2.0), -DVec3::Z, a, b, c);
        assert_eq!(hit, Some(2.0));
        let back = ray_triangle(DVec3::new(0.2, 0.2, -1.0), DVec3::Z, a, b, c);
        assert_eq!(back, Some(1.0));
        assert_eq!(
            ray_triangle(DVec3::new(0.9, 0.9, 2.0), -DVec3::Z, a, b, c),
            None
        );
        // Behind the origin: no hit.
        assert_eq!(
            ray_triangle(DVec3::new(0.2, 0.2, 2.0), DVec3::Z, a, b, c),
            None
        );
    }

    #[test]
    fn the_spring_energy_is_half_k_times_the_distance_squared() {
        let drag = Drag {
            slot: 0,
            target: Vec3::new(0.0, 1.0, 0.0),
            stiffness: 100.0,
        };
        assert_eq!(drag.energy(drag.target), 0.0);
        assert!((drag.energy(Vec3::new(0.1, 1.0, 0.0)) - 0.5).abs() < 1e-5);
    }
}
