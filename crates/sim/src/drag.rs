//! Dragging the cloth (tickets 17 and 34): the pointer holds a small patch of the cloth, and
//! [`pick`] finds the cloth under the pointer.
//!
//! - [`Grip`]: where the pointer took the cloth. The grabbed point (a point of a triangle, by its
//!   barycentric weights) and the patch around it: the unpinned vertices of the same piece within
//!   [`Grip::RADIUS`] of it in the pattern, each with the weight of a smooth falloff (Σ 1).
//!   [`Grip::drag`] moves the patch as it was taken (a translation) so that the grabbed point goes
//!   to the pointer's target.
//! - [`Drag`]: what the solvers use: a spring per held vertex toward its own target, with its
//!   weight's share of [`Drag::STIFFNESS`]. A spring pulls with `k s` (`s` the distance to its
//!   target) up to [`Drag::reach`], farther with that same force: in all the patch pulls with at
//!   most the force [`Grip::max_force`], the shear stiffness of the grabbed piece's fabric times
//!   [`Grip::PULL_WIDTH`]. [`DragPoint::force`] is the spring, the same in `cpu.rs` and
//!   `solver.wgsl` (the GPU gets the drag as a uniform: `gpu::DragUniform`, written only when the
//!   pointer moves; nothing comes back each frame).
//! - [`pick`] runs on positions that the caller has on the CPU: read back once when the pointer
//!   goes down (`GpuCloth::read_positions`), or the CPU solver's.
//! - [`Drag::for_setup`] keeps a drag safe for the solvers: no pinned slot is held, at most
//!   [`MAX_POINTS`] vertices, each stiffness at most [`Drag::MAX_STIFFNESS`], each target at most
//!   [`Drag::MAX_REACH`] from its slot's first position (a far target would stretch triangles
//!   past what f32 can hold).
//!
//! Why these numbers: README, Firmer drag (ticket 34).

use glam::{DVec3, Vec2, Vec3};

use crate::setup::ClothSetup;

/// The most vertices a drag holds (the size of the drag uniform's array, `solver.wgsl`).
pub const MAX_POINTS: usize = 64;

/// One held vertex: a spring pulls it toward its own target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DragPoint {
    /// The held slot.
    pub slot: u32,
    /// Where the spring pulls it, metres.
    pub target: Vec3,
    /// The spring, N/m. 0: no pull.
    pub stiffness: f32,
}

impl DragPoint {
    /// The spring's force on the vertex at `x`, and the stiffness of the vertex's block (its
    /// Hessian is `k I`): `k (target − x)` up to `reach` from the target; farther, the force of
    /// `reach` (`k reach / s` along the spring, `s` the distance). The same operations as
    /// `drag_spring` in `solver.wgsl`.
    pub fn force(&self, x: Vec3, reach: f32) -> (Vec3, f32) {
        let d = self.target - x;
        let s = d.dot(d).sqrt();
        let mut k = self.stiffness;
        if s > reach {
            k *= reach / s;
        }
        (d * k, k)
    }

    /// The spring's energy with the vertex at `x`, J: `½ k s²` up to `reach`, then
    /// `k reach (s − reach / 2)` (its force is [`DragPoint::force`]).
    pub fn energy(&self, x: Vec3, reach: f32) -> f32 {
        let s = x.distance(self.target);
        if s > reach {
            self.stiffness * reach * (s - 0.5 * reach)
        } else {
            0.5 * self.stiffness * s * s
        }
    }
}

/// The pull of the pointer on the cloth: a spring on each held vertex.
#[derive(Debug, Clone, PartialEq)]
pub struct Drag {
    /// The held vertices (each slot once, at most [`MAX_POINTS`]).
    pub points: Vec<DragPoint>,
    /// How far from its target a spring's force grows, m: farther, it stays (the drag pulls with
    /// at most `reach` × its total stiffness).
    pub reach: f32,
}

impl Drag {
    /// The total stiffness of the pointer's drag, N/m (shared by the held vertices): the grabbed
    /// point is 1 mm behind the pointer for each newton the cloth needs to follow.
    pub const STIFFNESS: f32 = 1000.0;
    /// The stiffest spring the solvers take on one vertex, N/m.
    pub const MAX_STIFFNESS: f32 = 1.0e5;
    /// The farthest a target can be from its slot's first position, m; also the largest reach.
    pub const MAX_REACH: f32 = 2.0;

    /// One vertex pulled toward `target` by a spring of `stiffness` N/m that never stops
    /// growing within [`Drag::MAX_REACH`] (ticket 17's drag).
    pub fn vertex(slot: u32, target: Vec3, stiffness: f32) -> Self {
        Self {
            points: vec![DragPoint {
                slot,
                target,
                stiffness,
            }],
            reach: Self::MAX_REACH,
        }
    }

    /// The drag as the solvers of `setup` use it: `None` if no held vertex is left once the
    /// points that are not in the setup, pinned, or with a target or a stiffness that is not a
    /// number are dropped, or if the reach is not a number; else at most [`MAX_POINTS`] points,
    /// each stiffness clamped to 0–[`Drag::MAX_STIFFNESS`], each target moved to at most
    /// [`Drag::MAX_REACH`] from its slot's first position, the reach clamped to
    /// 0–[`Drag::MAX_REACH`].
    pub fn for_setup(self, setup: &ClothSetup) -> Option<Drag> {
        if self.reach.is_nan() {
            return None;
        }
        let points: Vec<DragPoint> = self
            .points
            .into_iter()
            .filter(|p| {
                let slot = p.slot as usize;
                slot < setup.vertex_count()
                    && !setup.pinned[slot]
                    && p.target.is_finite()
                    && !p.stiffness.is_nan()
            })
            .take(MAX_POINTS)
            .map(|p| {
                let first = setup.positions[p.slot as usize];
                let offset = p.target - first;
                let target = if offset.length() > Self::MAX_REACH {
                    first + offset.normalize() * Self::MAX_REACH
                } else {
                    p.target
                };
                DragPoint {
                    slot: p.slot,
                    target,
                    stiffness: p.stiffness.clamp(0.0, Self::MAX_STIFFNESS),
                }
            })
            .collect();
        (!points.is_empty()).then_some(Drag {
            points,
            reach: self.reach.clamp(0.0, Self::MAX_REACH),
        })
    }

    /// The springs' energy with the cloth at `x` (one position per slot), J.
    pub fn energy(&self, x: &[Vec3]) -> f32 {
        self.points
            .iter()
            .map(|p| p.energy(x[p.slot as usize], self.reach))
            .sum()
    }
}

/// Where the pointer took the cloth: the grabbed point and the patch that the pointer holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Grip {
    /// The grabbed point: a triangle's corners and their barycentric weights (a vertex: three
    /// times the same slot, weights 1, 0, 0).
    pub corners: [u32; 3],
    pub weights: [f32; 3],
    /// The grabbed point when the pointer took it, m.
    pub point: Vec3,
    /// The held vertices: slot, share of the pull (Σ 1), and position when taken (m).
    pub held: Vec<(u32, f32, Vec3)>,
    /// The shear stiffness of the grabbed piece's fabric, N/m.
    pub shear: f32,
}

impl Grip {
    /// The radius of the held patch in the pattern, m.
    pub const RADIUS: f32 = 0.025;
    /// The most force of the pointer's drag over the shear stiffness of the grabbed fabric, m
    /// ([`Grip::max_force`]).
    pub const PULL_WIDTH: f32 = 0.05;

    /// The grip of the pointer ([`Grip::RADIUS`]) at the point of the cloth with these corners and
    /// barycentric weights, with the cloth at `positions`. `None` if every vertex near it is
    /// pinned.
    pub fn new(
        setup: &ClothSetup,
        positions: &[Vec3],
        corners: [u32; 3],
        weights: [f32; 3],
    ) -> Option<Grip> {
        Self::with_radius(setup, positions, corners, weights, Self::RADIUS)
    }

    /// A grip that holds the unpinned vertices of the grabbed point's piece within `radius` (m)
    /// of it in the pattern (and at least the nearest unpinned corner of its triangle), each
    /// with the weight `(1 − (d / r)²)²` (`d` its distance in the pattern, `r` the radius, at
    /// least 1.5 × the farthest corner of the triangle from the point, so that the triangle's
    /// corners are held), scaled to a sum of 1; at most [`MAX_POINTS`] of them, the heaviest.
    pub fn with_radius(
        setup: &ClothSetup,
        positions: &[Vec3],
        corners: [u32; 3],
        weights: [f32; 3],
        radius: f32,
    ) -> Option<Grip> {
        let count = setup.vertex_count();
        if corners.iter().any(|&c| c as usize >= count) || positions.len() != count {
            return None;
        }
        let at = |slot: u32| setup.pattern[slot as usize];
        let pattern = |slot: u32| Vec2::from(at(slot)) * 1.0e-3;
        let point = corners
            .iter()
            .zip(weights)
            .map(|(&c, w)| positions[c as usize] * w)
            .sum::<Vec3>();
        let grabbed = corners
            .iter()
            .zip(weights)
            .map(|(&c, w)| pattern(c) * w)
            .sum::<Vec2>();
        let farthest = corners
            .iter()
            .map(|&c| pattern(c).distance(grabbed))
            .fold(0.0f32, f32::max);
        let r = radius.max(1.5 * farthest);
        let piece = setup
            .pieces
            .iter()
            .find(|piece| piece.slots.contains(&corners[0]));
        let mut held: Vec<(u32, f32, Vec3)> = piece
            .map(|piece| piece.slots.as_slice())
            .unwrap_or(&[])
            .iter()
            .filter(|&&slot| !setup.pinned[slot as usize])
            .filter_map(|&slot| {
                let d = pattern(slot).distance(grabbed) / r;
                (d < 1.0).then(|| {
                    let falloff = 1.0 - d * d;
                    (slot, falloff * falloff, positions[slot as usize])
                })
            })
            .collect();
        if held.is_empty() {
            // Only pins near the point: the nearest unpinned corner, if there is one.
            let nearest = corners
                .iter()
                .filter(|&&c| !setup.pinned[c as usize])
                .min_by(|&&a, &&b| {
                    let (da, db) = (pattern(a).distance(grabbed), pattern(b).distance(grabbed));
                    da.total_cmp(&db)
                })?;
            held.push((*nearest, 1.0, positions[*nearest as usize]));
        }
        let shear = piece.map_or(0.0, |piece| piece_shear(setup, piece));
        held.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        held.truncate(MAX_POINTS);
        let total: f32 = held.iter().map(|h| h.1).sum();
        for h in &mut held {
            h.1 /= total;
        }
        Some(Grip {
            corners,
            weights,
            point,
            held,
            shear,
        })
    }

    /// A grip of one vertex alone (the patch of ticket 17's drag; tests).
    pub fn vertex(setup: &ClothSetup, positions: &[Vec3], slot: u32) -> Grip {
        let point = positions[slot as usize];
        let shear = setup
            .pieces
            .iter()
            .find(|piece| piece.slots.contains(&slot))
            .map_or(0.0, |piece| piece_shear(setup, piece));
        Grip {
            corners: [slot; 3],
            weights: [1.0, 0.0, 0.0],
            point,
            held: vec![(slot, 1.0, point)],
            shear,
        }
    }

    /// The most force the pointer's drag pulls with, N: [`Grip::PULL_WIDTH`] × the shear
    /// stiffness of the grabbed piece's fabric (cotton poplin 2 N, jersey 0.5 N, denim 6 N).
    pub fn max_force(&self) -> f32 {
        Self::PULL_WIDTH * self.shear
    }

    /// The pointer's drag toward `target` for the grabbed point: [`Drag::STIFFNESS`] and
    /// [`Grip::max_force`].
    pub fn drag(&self, target: Vec3) -> Drag {
        self.drag_with(target, Drag::STIFFNESS, self.max_force())
    }

    /// A drag that moves the patch as it was taken by `target − point` (each held vertex toward
    /// its position then plus that move), with `stiffness` N/m in all (each vertex its weight's
    /// share) and at most `max_force` N in all.
    pub fn drag_with(&self, target: Vec3, stiffness: f32, max_force: f32) -> Drag {
        let offset = target - self.point;
        Drag {
            points: self
                .held
                .iter()
                .map(|&(slot, weight, at)| DragPoint {
                    slot,
                    target: at + offset,
                    stiffness: stiffness * weight,
                })
                .collect(),
            reach: if stiffness > 0.0 {
                max_force / stiffness
            } else {
                0.0
            },
        }
    }

    /// The grabbed point with the cloth at `positions`, m.
    pub fn point_at(&self, positions: &[Vec3]) -> Vec3 {
        self.corners
            .iter()
            .zip(self.weights)
            .map(|(&c, w)| positions[c as usize] * w)
            .sum()
    }

    /// The held vertex with the largest share of the pull.
    pub fn main_slot(&self) -> u32 {
        self.held[0].0
    }
}

/// The shear stiffness of a piece's fabric, N/m: its triangles' shear stiffness over their rest
/// area.
fn piece_shear(setup: &ClothSetup, piece: &crate::setup::PieceSlots) -> f32 {
    let (mut stiffness, mut area) = (0.0f64, 0.0f64);
    for t in &setup.triangles[piece.triangles.start as usize..piece.triangles.end as usize] {
        let [a, b, c, d] = t.dm_inv;
        let det = (a * d - b * c) as f64;
        if det != 0.0 {
            stiffness += t.stiffness[2] as f64;
            area += 0.5 / det.abs();
        }
    }
    if area > 0.0 {
        (stiffness / area) as f32
    } else {
        0.0
    }
}

/// The cloth under a ray.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pick {
    /// The corner of the hit triangle nearest to the hit point that is not pinned.
    pub slot: u32,
    /// The distance along the ray to the hit point, m.
    pub distance: f64,
    /// The hit point on the cloth, m.
    pub point: DVec3,
    /// The hit triangle's corners and the hit point's barycentric weights in it.
    pub corners: [u32; 3],
    pub weights: [f32; 3],
}

/// The cloth under the ray `origin + t direction` (`direction` a unit vector): the nearest
/// triangle that the ray meets (two-sided, Möller–Trumbore in f64), the hit point in it, and its
/// corner nearest to the hit point that is not pinned. `None` if the ray meets no triangle, or
/// the nearest one has only pinned corners. `positions` has one position per slot.
pub fn pick(
    setup: &ClothSetup,
    positions: &[Vec3],
    origin: DVec3,
    direction: DVec3,
) -> Option<Pick> {
    let at = |slot: u32| positions.get(slot as usize).map(|p| p.as_dvec3());
    let mut nearest: Option<([f64; 3], [u32; 3])> = None;
    for triangle in &setup.triangles {
        let corners = [triangle.v[0], triangle.v[1], triangle.v[2]];
        let (Some(a), Some(b), Some(c)) = (at(corners[0]), at(corners[1]), at(corners[2])) else {
            continue;
        };
        if let Some(hit) = ray_triangle(origin, direction, a, b, c)
            && nearest.is_none_or(|(n, _)| hit[0] < n[0])
        {
            nearest = Some((hit, corners));
        }
    }
    let ([distance, u, v], corners) = nearest?;
    let point = origin + direction * distance;
    let slot = corners
        .iter()
        .filter(|&&slot| !setup.pinned[slot as usize])
        .map(|&slot| (slot, positions[slot as usize].as_dvec3().distance(point)))
        .min_by(|a, b| a.1.total_cmp(&b.1))?
        .0;
    Some(Pick {
        slot,
        distance,
        point,
        corners,
        weights: [(1.0 - u - v) as f32, u as f32, v as f32],
    })
}

/// The distance along the ray to the triangle (either side) and the hit point's barycentric
/// weights of `b` and `c`, if the ray meets it.
pub fn ray_triangle(
    origin: DVec3,
    direction: DVec3,
    a: DVec3,
    b: DVec3,
    c: DVec3,
) -> Option<[f64; 3]> {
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
    (t > 0.0).then_some([t, u, v])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ray_meets_a_triangle_from_both_sides() {
        let [a, b, c] = [DVec3::ZERO, DVec3::X, DVec3::Y];
        let hit = ray_triangle(DVec3::new(0.2, 0.3, 2.0), -DVec3::Z, a, b, c).unwrap();
        assert_eq!(hit[0], 2.0);
        assert!((hit[1] - 0.2).abs() < 1e-12 && (hit[2] - 0.3).abs() < 1e-12);
        let back = ray_triangle(DVec3::new(0.2, 0.2, -1.0), DVec3::Z, a, b, c).unwrap();
        assert_eq!(back[0], 1.0);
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
    fn a_spring_pulls_with_k_s_up_to_its_reach_then_with_the_same_force() {
        let point = DragPoint {
            slot: 0,
            target: Vec3::new(0.0, 1.0, 0.0),
            stiffness: 100.0,
        };
        let reach = 0.02;
        assert_eq!(point.energy(point.target, reach), 0.0);
        assert_eq!(point.force(point.target, reach), (Vec3::ZERO, 100.0));
        let near = Vec3::new(0.01, 1.0, 0.0);
        assert!((point.energy(near, reach) - 0.005).abs() < 1e-7);
        let (force, k) = point.force(near, reach);
        assert!((force - Vec3::new(-1.0, 0.0, 0.0)).length() < 1e-5);
        assert_eq!(k, 100.0);
        // 5 cm away: the force of 2 cm (2 N), along the spring; the block's stiffness is the
        // secant one.
        let far = Vec3::new(0.0, 1.05, 0.0);
        let (force, k) = point.force(far, reach);
        assert!(
            (force - Vec3::new(0.0, -2.0, 0.0)).length() < 1e-4,
            "{force}"
        );
        assert!((k - 40.0).abs() < 1e-3);
        // The force is minus the energy's gradient, on both sides of the reach.
        for x in [near, far, Vec3::new(0.02, 1.03, -0.01)] {
            let step = 1.0e-3;
            for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
                let slope = (point.energy(x + axis * step, reach)
                    - point.energy(x - axis * step, reach))
                    / (2.0 * step);
                let f = point.force(x, reach).0.dot(axis);
                assert!((slope + f).abs() < 2e-3, "{x} {axis}: {slope} {f}");
            }
        }
    }
}
