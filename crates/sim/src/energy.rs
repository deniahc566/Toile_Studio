//! The energies of the elements, their gradient and their 3 × 3 Hessian block for one vertex,
//! and the local solve. f32, written operation by operation like `solver.wgsl` (keep the two the
//! same), so the CPU reference and the GPU agree to rounding.
//!
//! - Membrane: anisotropic St. Venant–Kirchhoff in the warp/weft frame, per unit rest area
//!   `½ k_warp E_ww² + ½ k_weft E_ff² + 2 G E_wf²` (Green strain E = ½ (FᵀF − I), F the 3 × 2
//!   deformation gradient, no Poisson coupling). The Hessian block is made positive
//!   semi-definite: the strain part `Σ ∂Eᵀ C ∂E` always is, and the stress part `(gᵀ S g) I` is
//!   kept only when positive (it is negative under compression, where the cloth buckles).
//! - Bending: the quadratic model of Bergou et al. 2006 (constant Hessian), see [`crate::Hinge`].
//! - Seams (ticket 16): a zero-length spring per sewn pair, `½ k |Σ w_j x_j|²` (constant
//!   Hessian), see [`crate::Spring`]; its stiffness rises while it is open and closes slowly
//!   ([`sew_stiffness`]); a damper on its gap keeps it from closing faster than
//!   [`crate::sew::SEAM_TOP_SPEED`] (ticket 31, [`spring_force`]).
//! - Inertia: `m / (2h²) |x − y|²`.
//! - Contact with the body and the floor (ticket 15): [`contact_start`], [`add_contact`],
//!   [`keep_out`].

use glam::{Mat3, Vec3, Vec4};

use crate::body::HARD_SHARE;
use crate::setup::{Contact, Hinge, Spring, Triangle};

/// The membrane energy of a triangle, J.
pub fn membrane_energy(t: &Triangle, x: [Vec3; 3]) -> f32 {
    let (fw, ff) = deformation(t, x);
    let e00 = 0.5 * (fw.dot(fw) - 1.0);
    let e11 = 0.5 * (ff.dot(ff) - 1.0);
    let e01 = 0.5 * fw.dot(ff);
    let [kw, kf, ks, _] = t.stiffness;
    0.5 * kw * e00 * e00 + 0.5 * kf * e11 * e11 + 2.0 * ks * e01 * e01
}

/// The warp and weft columns of the deformation gradient.
fn deformation(t: &Triangle, x: [Vec3; 3]) -> (Vec3, Vec3) {
    let [a, b, c, d] = t.dm_inv;
    let e1 = x[1] - x[0];
    let e2 = x[2] - x[0];
    (e1 * a + e2 * c, e1 * b + e2 * d)
}

/// The gradient of the membrane energy for `corner` (0–2) and its Hessian block (PSD).
pub fn membrane_force(t: &Triangle, corner: u32, x: [Vec3; 3]) -> (Vec3, Mat3) {
    let [a, b, c, d] = t.dm_inv;
    let (fw, ff) = deformation(t, x);
    let (g0, g1) = match corner {
        0 => (-(a + c), -(b + d)),
        1 => (a, b),
        _ => (c, d),
    };
    let [kw, kf, ks, _] = t.stiffness;
    let s00 = kw * (0.5 * (fw.dot(fw) - 1.0));
    let s11 = kf * (0.5 * (ff.dot(ff) - 1.0));
    let s01 = ks * fw.dot(ff);
    let gradient = fw * (s00 * g0 + s01 * g1) + ff * (s01 * g0 + s11 * g1);
    let q = fw * g1 + ff * g0;
    let stress = (s00 * g0 * g0 + 2.0 * s01 * g0 * g1 + s11 * g1 * g1).max(0.0);
    let hessian = outer(fw, fw * (kw * g0 * g0))
        + outer(ff, ff * (kf * g1 * g1))
        + outer(q, q * ks)
        + Mat3::from_diagonal(Vec3::splat(stress));
    (gradient, hessian)
}

/// The bending energy of a hinge, J.
pub fn hinge_energy(hinge: &Hinge, x: [Vec3; 4]) -> f32 {
    let s = hinge_sum(hinge, x);
    0.5 * s.dot(s)
}

/// `Σ w_j x_j`: the gradient for corner `c` is `w_c` times this.
pub fn hinge_sum(hinge: &Hinge, x: [Vec3; 4]) -> Vec3 {
    x[0] * hinge.w[0] + x[1] * hinge.w[1] + x[2] * hinge.w[2] + x[3] * hinge.w[3]
}

/// The gap of a seam spring (ticket 16): `Σ w_j x_j`, from its place on the other side to its
/// vertex, metres. The gradient for corner `c` is `k w_c` times this, the Hessian `k w_c² I`.
pub fn spring_gap(spring: &Spring, x: [Vec3; 3]) -> Vec3 {
    x[0] * spring.w[0] + x[1] * spring.w[1] + x[2] * spring.w[2]
}

/// The gradient of a seam spring and its damper for `corner` in a step, and its Hessian block:
/// `½ k |g|² + ½ d |g − g₀|²` with `g` the gap now ([`spring_gap`]), `g₀` the gap at the start of
/// the step (`before`) and `d = k |g₀| ramp[3]` ([`crate::sew::seam_ramp`]: `1 / (V h)`, `V` =
/// [`crate::sew::SEAM_TOP_SPEED`]). The second term is implicit damping of the gap's rate with
/// `c = d h = k |g₀| / V`: a spring that pulls with `k |g|` closes at `V` at most, whatever its
/// stiffness, and the damper fades as the gap closes (it does not change a closed seam). The
/// same operations as the spring in `solve` in `solver.wgsl`.
pub fn spring_force(
    spring: &Spring,
    corner: u32,
    gap: Vec3,
    before: Vec3,
    ramp: [f32; 4],
) -> (Vec3, Mat3) {
    let w = spring.w[corner as usize];
    let k = spring.stiffness[0];
    let d = k * before.dot(before).sqrt() * ramp[3];
    let pull = gap * k + (gap - before) * d;
    (pull * w, Mat3::from_diagonal(Vec3::splat((k + d) * w * w)))
}

/// The energy of a seam spring at its stiffness now, J.
pub fn spring_energy(spring: &Spring, x: [Vec3; 3]) -> f32 {
    let gap = spring_gap(spring, x);
    0.5 * spring.stiffness[0] * gap.dot(gap)
}

/// The stiffness of a seam spring for the next step and its gap, after a step that ended with
/// `gap` ([`spring_gap`]; the new `stiffness[0]` and `stiffness[2]`). `ramp` is
/// [`crate::sew::seam_ramp`]: while the gap is more than the closed distance (`ramp[1]`) and it
/// closed by less than `ramp[2]` in the step (from `stiffness[2]`, the gap after the step before),
/// the stiffness rises by `ramp[0]` up to the full stiffness (`stiffness[1]`); else it stays. The
/// same operations as `sew_stiffness` in `solver.wgsl`.
pub fn sew_stiffness(stiffness: [f32; 4], gap: Vec3, ramp: [f32; 4]) -> [f32; 2] {
    let open = gap.dot(gap).sqrt();
    if open > ramp[1] && stiffness[2] - open < ramp[2] {
        [(stiffness[0] * ramp[0]).min(stiffness[1]), open]
    } else {
        [stiffness[0], open]
    }
}

/// The start of a step for a vertex that touches the body or the floor when the step begins
/// (ticket 15): `motion` is its start point minus its position (the velocity part and its share
/// of the step's gravity drop, see `cpu.rs`), `gravity` the step's gravity drop g h², `obstacle`
/// [`crate::Body::obstacle`] at the vertex. Returns the motion to start from. The same operations
/// as `contact_start` in `solver.wgsl`.
///
/// The motion into the body goes (the body holds the vertex), and the motion along the surface
/// loses what Coulomb friction from the cloth's weight takes in one step (μ times the weight's
/// part into the surface; a vertex that friction holds does not start to slide). The sweeps of
/// one step cannot move a stiff piece far along its own plane (see `cpu.rs`): the start point
/// mostly decides how far it slides, so friction must be in it; [`add_contact`] then adds the
/// friction of the actual normal force (the weight, and the pressure of cloth pulled over the
/// body) in the iterations.
pub fn contact_start(motion: Vec3, gravity: Vec3, obstacle: Vec4, contact: &Contact) -> Vec3 {
    let n = obstacle.truncate();
    let normal = n.dot(motion);
    let along = motion - n * normal;
    let load = (-gravity.dot(n)).max(0.0);
    let budget = contact.friction * load;
    let slip = along.dot(along).sqrt();
    let keep = if slip > budget {
        1.0 - budget / slip
    } else {
        0.0
    };
    n * normal.max(0.0) + along * keep
}

/// The Newton step `step` of a vertex at `obstacle` ([`crate::Body::obstacle`]) from the body or
/// the floor (ticket 15), changed so that it ends no nearer than [`crate::body::HARD_SHARE`] of the
/// vertex's contact distance (on the tangent plane at the vertex: the normal part of the step is
/// raised if needed). The penalty of [`add_contact`] holds cloth that comes at the body at a
/// reasonable speed, or that is pulled round it as tight as a garment is, within that range; this
/// is the hard limit behind it, for a piece that is pulled very hard (one that starts crumpled
/// after [`crate::Body::push_out`], wound round an arm): the penalty alone would let it into the
/// arm as far as the pull is strong. The same operations as `keep_out` in `solver.wgsl`.
pub fn keep_out(step: Vec3, obstacle: Vec4, contact: &Contact) -> Vec3 {
    let n = obstacle.truncate();
    let least = HARD_SHARE * contact.distance - obstacle.w;
    let normal = n.dot(step);
    if normal < least {
        step + n * (least - normal)
    } else {
        step
    }
}

/// Adds the contact of a vertex at `x` with the body or the floor (ticket 15) to its block: the
/// force (minus the gradient) and the Hessian of its inertia and elements in, the same with the
/// contact out (unchanged if it does not touch). `obstacle` is [`crate::Body::obstacle`] at `x`
/// (unit normal n, signed distance d), `previous` the vertex at the start of the step, `epsilon`
/// the step's static friction range ([`crate::body::FRICTION_SPEED`] × h, metres). The same
/// operations as `add_contact` in `solver.wgsl`.
///
/// - Normal: a penalty `½ k (d₀ − d)²` while d < d₀ (the contact distance), Hessian `k n nᵀ`
///   (Gauss–Newton: the body's curvature is left out). Also for a vertex outside whose Newton
///   step without the penalty ends inside (ticket 31): the step is then the one of the penalty
///   continued past d₀, which ends inside too, where the energy (convex along n) is least.
///   Without this, a vertex that the cloth round it presses onto the body crossed d₀ in every
///   iteration (in by the cloth's pull, with a step that does not see the penalty; out by the
///   penalty) and ended each step at another depth: on the sewn sample bodice a vertex of the
///   back's hem went 0.3 mm in and out every five steps (0.14 m/s) and the garment never came to
///   rest.
/// - Friction: lagged Coulomb friction as in IPC (Li et al. 2020) and VBD: the tangential motion
///   of the step `u = (I − n nᵀ)(x − previous)` meets `−μ λ f₁(|u|)/|u| u`, with
///   `f₁(y)/y = (2 − y/ε)/ε` below ε (static: a stiff spring back to where the step started) and
///   `1/y` above (sliding: μ λ against the motion); Hessian `μ λ f₁(|u|)/|u| (I − n nᵀ)`.
/// - λ, the normal force, is the one after this iteration's step (the Newton step of the block
///   with the normal term, its normal part; zero if the vertex leaves), not the one at `x`: the
///   iterate can be far inside the body after a step that did not touch it (the start point of
///   a free piece's step has the step's gravity in it), and the penalty there is hundreds of
///   times the cloth's weight; friction from it would stop any sliding.
pub fn add_contact(
    force: Vec3,
    hessian: Mat3,
    x: Vec3,
    previous: Vec3,
    obstacle: Vec4,
    contact: &Contact,
    epsilon: f32,
) -> (Vec3, Mat3) {
    let depth = contact.distance - obstacle.w;
    if depth.is_nan() {
        return (force, hessian);
    }
    let n = obstacle.truncate();
    if depth <= 0.0 {
        // Outside: the penalty counts only if the step without it ends inside.
        match solve3(hessian, force) {
            Some(free) if n.dot(free) < depth => {}
            _ => return (force, hessian),
        }
    }
    let k = contact.stiffness;
    let force = force + n * (k * depth);
    let hessian = hessian + outer(n, n * k);
    let Some(step) = solve3(hessian, force) else {
        return (force, hessian);
    };
    let lambda = k * (depth - n.dot(step)).max(0.0);
    let dx = x - previous;
    let u = dx - n * n.dot(dx);
    let slip = u.dot(u).sqrt();
    let weight = if slip < epsilon {
        (2.0 - slip / epsilon) / epsilon
    } else {
        1.0 / slip
    };
    let c = contact.friction * lambda * weight;
    (
        force - u * c,
        hessian + (Mat3::from_diagonal(Vec3::splat(c)) - outer(n, n * c)),
    )
}

/// `a bᵀ`.
pub fn outer(a: Vec3, b: Vec3) -> Mat3 {
    Mat3::from_cols(a * b.x, a * b.y, a * b.z)
}

/// Solves `H dx = f` for a symmetric positive definite `H` (adjugate and determinant, as the
/// shader does). `None` if `H` is singular.
pub fn solve3(h: Mat3, f: Vec3) -> Option<Vec3> {
    let [[a00, a10, a20], [a01, a11, a21], [a02, a12, a22]] = h.to_cols_array_2d();
    let c00 = a11 * a22 - a12 * a21;
    let c01 = a02 * a21 - a01 * a22;
    let c02 = a01 * a12 - a02 * a11;
    let c10 = a12 * a20 - a10 * a22;
    let c11 = a00 * a22 - a02 * a20;
    let c12 = a02 * a10 - a00 * a12;
    let c20 = a10 * a21 - a11 * a20;
    let c21 = a01 * a20 - a00 * a21;
    let c22 = a00 * a11 - a01 * a10;
    let det = a00 * c00 + a01 * c10 + a02 * c20;
    // Also catches NaN, like `!(det > 1e-30)` in the shader.
    if det.is_nan() || det <= 1.0e-30 {
        return None;
    }
    let inv = 1.0 / det;
    Some(Vec3::new(
        (c00 * f.x + c01 * f.y + c02 * f.z) * inv,
        (c10 * f.x + c11 * f.y + c12 * f.z) * inv,
        (c20 * f.x + c21 * f.y + c22 * f.z) * inv,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn triangle() -> Triangle {
        // Rest: (0,0), (0.02,0), (0,0.03) in the warp/weft frame.
        let (e1, e2) = ([0.02f64, 0.0], [0.0f64, 0.03]);
        let det = e1[0] * e2[1] - e2[0] * e1[1];
        let area = 0.5 * det.abs();
        Triangle {
            v: [0, 1, 2, 0],
            dm_inv: [e2[1] / det, -e2[0] / det, -e1[1] / det, e1[0] / det].map(|v| v as f32),
            stiffness: [
                (area * 900.0) as f32,
                (area * 400.0) as f32,
                (area * 60.0) as f32,
                0.0,
            ],
        }
    }

    fn deformed() -> [Vec3; 3] {
        [
            Vec3::new(0.001, -0.002, 0.003),
            Vec3::new(0.023, 0.001, -0.002),
            Vec3::new(-0.004, 0.032, 0.006),
        ]
    }

    #[test]
    fn the_rest_shape_has_no_energy_and_no_force() {
        let t = triangle();
        // The rest shape turned into 3D (x, y, 0) and moved.
        let x = [
            Vec3::new(0.5, 1.0, 0.3),
            Vec3::new(0.52, 1.0, 0.3),
            Vec3::new(0.5, 1.03, 0.3),
        ];
        assert!(membrane_energy(&t, x).abs() < 1.0e-9);
        // f32 positions near 1 m: about 1e-7 m of rounding, a strain of 5e-6 on a 2 cm edge.
        for corner in 0..3 {
            let (g, _) = membrane_force(&t, corner, x);
            assert!(g.length() < 1.0e-4, "{g}");
        }
    }

    #[test]
    fn the_gradient_and_the_hessian_match_finite_differences() {
        let t = triangle();
        let x = deformed();
        let eps = 1.0e-4f32;
        for corner in 0..3u32 {
            let (g, h) = membrane_force(&t, corner, x);
            for axis in 0..3 {
                let mut plus = x;
                let mut minus = x;
                plus[corner as usize][axis] += eps;
                minus[corner as usize][axis] -= eps;
                let numeric =
                    (membrane_energy(&t, plus) - membrane_energy(&t, minus)) / (2.0 * eps);
                assert!(
                    (numeric - g[axis]).abs() <= 2.0e-3 * g.length().max(1.0e-3),
                    "corner {corner} axis {axis}: {numeric} vs {}",
                    g[axis]
                );
                // This shape is stretched (no negative stress): the block is the exact one.
                let column = (membrane_force(&t, corner, plus).0
                    - membrane_force(&t, corner, minus).0)
                    / (2.0 * eps);
                let exact = h.col(axis);
                assert!(
                    (column - exact).length() <= 2.0e-2 * exact.length().max(1.0e-2),
                    "corner {corner} axis {axis}: {column} vs {exact}"
                );
            }
        }
    }

    #[test]
    fn a_seam_closes_no_faster_than_its_top_speed_whatever_its_stiffness() {
        // Ticket 31: one corner of a pair, the other side held, a vertex too light to matter (the
        // inertia left out): one Newton step from the gap at the start of the step.
        let params = crate::SimParams::default();
        let h = params.step();
        let ramp = crate::sew::seam_ramp(&params);
        let most = crate::sew::SEAM_TOP_SPEED * h;
        for gap in [0.27f32, 0.01, 1.0e-4] {
            let before = Vec3::new(gap, 0.0, 0.0);
            for k in [1.0e-3f32, 1.0, 1.0e3, 1.0e6] {
                let spring = Spring {
                    v: [0, 1, 1, 2],
                    w: [1.0, -1.0, 0.0, 0.0],
                    stiffness: [k, k, 0.0, 0.0],
                };
                let (gradient, block) = spring_force(&spring, 0, before, before, ramp);
                let step = solve3(block, -gradient).unwrap();
                // Closes, never past the other side, at most `SEAM_TOP_SPEED h` in the step.
                assert!(step.x < 0.0 && -step.x < gap, "gap {gap} k {k}: {step}");
                assert!(-step.x <= most * 1.0001, "gap {gap} k {k}: {step}");
                // The damper fades as the gap closes: a 0.1 mm gap closes almost all at once.
                if gap < 0.1 * most {
                    assert!(-step.x > 0.9 * gap, "gap {gap} k {k}: {step}");
                }
            }
        }
    }

    #[test]
    fn a_vertex_pressed_onto_the_body_from_just_outside_stops_at_the_penalty() {
        // Ticket 31: a vertex 6 µm outside its contact distance that the cloth round it presses
        // onto the body (7 mN inward, a soft block). The step without the penalty would take it
        // 0.35 mm in; with it, it stops where the piecewise energy is least, just inside.
        let contact = Contact {
            distance: 0.0021,
            friction: 0.3,
            stiffness: 1350.0,
            pad: 0.0,
        };
        let n = Vec3::new(0.0, 0.6, 0.8);
        let d = contact.distance + 6.0e-6;
        let obstacle = n.extend(d);
        let x = Vec3::new(0.1, 1.0, -0.1);
        let force = -n * 7.0e-3;
        let hessian = Mat3::from_diagonal(Vec3::splat(20.0));
        let (f, hm) = add_contact(force, hessian, x, x, obstacle, &contact, 1.0e-6);
        let step = solve3(hm, f).unwrap();
        let least =
            (contact.stiffness * (contact.distance - d) - 7.0e-3) / (20.0 + contact.stiffness);
        assert!(
            (n.dot(step) - least).abs() < 1.0e-8,
            "{} vs {least}",
            n.dot(step)
        );
        assert!(d + n.dot(step) < contact.distance);
        assert!(d + n.dot(step) > contact.distance - 2.0e-5);
        // A step that stays outside does not see the body.
        let (f, hm) = add_contact(-force, hessian, x, x, obstacle, &contact, 1.0e-6);
        assert_eq!((f, hm), (-force, hessian));
    }

    #[test]
    fn the_local_solve_inverts_a_symmetric_matrix() {
        let h = Mat3::from_cols(
            Vec3::new(4.0, 1.0, 0.5),
            Vec3::new(1.0, 3.0, 0.2),
            Vec3::new(0.5, 0.2, 2.0),
        );
        let f = Vec3::new(1.0, -2.0, 0.5);
        let x = solve3(h, f).unwrap();
        assert!((h * x - f).length() < 1.0e-5);
        assert_eq!(solve3(Mat3::ZERO, f), None);
    }
}
