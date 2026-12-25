//! The energies of the elements, their gradient and their 3 × 3 Hessian block for one vertex,
//! and the local solve. f32, written operation by operation like `solver.wgsl` (keep the two the
//! same), so the CPU reference and the GPU agree to rounding.
//!
//! - Membrane: anisotropic St. Venant–Kirchhoff in the warp/weft frame, per unit rest area
//!   `½ k_warp E_ww² + ½ k_weft E_ff² + 2 G E_wf²` (Green strain E = ½ (FᵀF − I), F the 3 × 2
//!   deformation gradient, no Poisson coupling). The Hessian block is made positive
//!   semi-definite: the strain part `Σ ∂Eᵀ C ∂E` always is, and the stress part `(gᵀ S g) I` is
//!   kept only when positive (it is negative under compression, where the cloth buckles). Below
//!   [`AREA_FLOOR`] of its rest area a triangle also has an area term (ticket 42), see
//!   [`membrane_energy`].
//! - Bending (ticket 32): per hinge `½ S² tan²(θ / 2)`, the discrete-shell energy with
//!   `2 tan(θ / 2)` in the place of the angle, measured through the cotangent weights of
//!   Bergou et al. 2006, see [`crate::Hinge`] and [`hinge_energy`].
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

/// The share of its rest area below which a triangle's area term starts (ticket 42).
pub const AREA_FLOOR: f32 = 0.7;

/// How much the stress rises past a knit's stretch limit (v2 ticket 37): a direction whose Green
/// strain E is past the limit E_L carries `k (E + HARDENING (E − E_L)² / E_L)`, so its tangent
/// stiffness is `k (1 + 2 HARDENING (E − E_L) / E_L)`: 9 × at twice E_L. Assumed (the shape of a
/// knit's load–extension curve, soft while the loops open and then steep; no curve of a fabric of
/// the library was read).
pub const HARDENING: f32 = 4.0;

/// The Green strain of a stretch limit in % of elongation (0: no limit, 0).
pub fn green_lock(limit: f32) -> f32 {
    if limit > 0.0 {
        let stretch = 1.0 + limit / 100.0;
        0.5 * (stretch * stretch - 1.0)
    } else {
        0.0
    }
}

/// The membrane energy of a triangle, J: StVK, and below [`AREA_FLOOR`] (A) of its rest area
/// the area term `k (A − J)² / J`, J the area ratio `|f_w × f_f|` (from the dot products,
/// `J² = |f_w|² |f_f|² − (f_w · f_f)²`), k the smaller of the warp and weft stiffness (times the
/// rest area, as [`Triangle::stiffness`]).
///
/// StVK pushes back less and less below a stretch of 1/√3 (0.58), to nothing at 0: a fold that
/// closed fast crushed a triangle instead of folding further (a stiff 5 mm sheet lifted by a
/// corner, a silk drape at 10 mm dropped flat). The area term grows without bound as the area
/// goes to zero; it does not touch a triangle that keeps 70 % of its area (no drape of the lab
/// comes near), so the laws of the cloth are the same. Cheap: its test uses the dot products
/// that StVK needs (`J² = |f_w|² |f_f|² − (f_w · f_f)²`).
pub fn membrane_energy(t: &Triangle, x: [Vec3; 3]) -> f32 {
    let (fw, ff) = deformation(t, x);
    let ww = fw.dot(fw);
    let wf = fw.dot(ff);
    let fff = ff.dot(ff);
    let e00 = 0.5 * (ww - 1.0);
    let e11 = 0.5 * (fff - 1.0);
    let e01 = 0.5 * wf;
    let [kw, kf, ks, lock] = t.stiffness;
    let mut stvk = 0.5 * kw * e00 * e00 + 0.5 * kf * e11 * e11 + 2.0 * ks * e01 * e01;
    // Past the stretch limit (v2 ticket 37, [`HARDENING`]): the cubic term of each direction.
    if lock > 0.0 {
        let w = (e00 - lock).max(0.0);
        let f = (e11 - lock).max(0.0);
        stvk += HARDENING * (kw * w * w * w + kf * f * f * f) / (3.0 * lock);
    }
    let jj = ww * fff - wf * wf;
    if jj < AREA_FLOOR * AREA_FLOOR && jj > 0.0 {
        let j = jj.sqrt();
        let gap = AREA_FLOOR - j;
        stvk + kw.min(kf) * gap * gap / j
    } else {
        stvk
    }
}

/// The warp and weft columns of the deformation gradient.
fn deformation(t: &Triangle, x: [Vec3; 3]) -> (Vec3, Vec3) {
    let [a, b, c, d] = t.dm_inv;
    let e1 = x[1] - x[0];
    let e2 = x[2] - x[0];
    (e1 * a + e2 * c, e1 * b + e2 * d)
}

/// The gradient of the membrane energy for `corner` (0–2) and its Hessian block (PSD). The same
/// operations as `membrane` in `solver.wgsl`.
pub fn membrane_force(t: &Triangle, corner: u32, x: [Vec3; 3]) -> (Vec3, Mat3) {
    let [a, b, c, d] = t.dm_inv;
    let (fw, ff) = deformation(t, x);
    let (g0, g1) = match corner {
        0 => (-(a + c), -(b + d)),
        1 => (a, b),
        _ => (c, d),
    };
    let [kw, kf, ks, lock] = t.stiffness;
    let ww = fw.dot(fw);
    let wf = fw.dot(ff);
    let fff = ff.dot(ff);
    let mut s00 = kw * (0.5 * (ww - 1.0));
    let mut s11 = kf * (0.5 * (fff - 1.0));
    // The tangent stiffness along each direction: past the stretch limit it rises (v2 ticket 37).
    let (mut cw, mut cf) = (kw, kf);
    if lock > 0.0 {
        let w = (0.5 * (ww - 1.0) - lock).max(0.0);
        let f = (0.5 * (fff - 1.0) - lock).max(0.0);
        s00 += kw * HARDENING * w * w / lock;
        s11 += kf * HARDENING * f * f / lock;
        cw += 2.0 * kw * HARDENING * w / lock;
        cf += 2.0 * kf * HARDENING * f / lock;
    }
    let s01 = ks * wf;
    let stress = (s00 * g0 * g0 + 2.0 * s01 * g0 * g1 + s11 * g1 * g1).max(0.0);
    // The area term (ticket 42, see `membrane_energy`), with `φ(J) = (A − J)² / J`: the gradient
    // `k φ'(J) ∇J` and the Gauss–Newton block `k φ''(J) ∇J ∇Jᵀ` (`φ' = 1 − A² / J²`,
    // `φ'' = 2 A² / J³`; the part with the Hessian of J is left out: φ' < 0 and J is convex in one
    // vertex). `∇J = (f_w u + f_f v) / J` with `u = g0 |f_f|² − g1 (f_w · f_f)` and
    // `v = g1 |f_w|² − g0 (f_w · f_f)`: the gradient is StVK's with `k φ' / J` (|f_f|²,
    // −f_w · f_f, |f_w|²) added to its stress. On SwiftShader every lane runs this branch,
    // needed or not: it is most of what ticket 42 adds to the frame time there (written with
    // cross products, or with J² and one division instead of J, it cost the same).
    let (mut t00, mut t01, mut t11) = (s00, s01, s11);
    let mut block = Mat3::ZERO;
    let jj = ww * fff - wf * wf;
    if jj < AREA_FLOOR * AREA_FLOOR && jj > 0.0 {
        let j = jj.sqrt();
        let k = kw.min(kf);
        let floor = AREA_FLOOR * AREA_FLOOR;
        let area = k * (1.0 - floor / jj) / j;
        t00 += area * fff;
        t01 -= area * wf;
        t11 += area * ww;
        let r = fw * (g0 * fff - g1 * wf) + ff * (g1 * ww - g0 * wf);
        block = outer(r, r * (2.0 * k * floor / (jj * jj * j)));
    }
    let gradient = fw * (t00 * g0 + t01 * g1) + ff * (t01 * g0 + t11 * g1);
    let q = fw * g1 + ff * g0;
    let hessian = outer(fw, fw * (cw * g0 * g0))
        + outer(ff, ff * (cf * g1 * g1))
        + outer(q, q * ks)
        + Mat3::from_diagonal(Vec3::splat(stress))
        + block;
    (gradient, hessian)
}

/// The largest fold a hinge's energy follows exactly: `q = sin²(θ / 2)` of 168.5°. Beyond it
/// (a fold of more than 168.5°, or a hinge stretched open) the energy goes on with the slope it has
/// there (quadratic in `s`), so that it stays finite and convex. With 0.97 (160°) a silk satin at
/// 20 mm edges settled once in ten starts into a collapsed drape with hinges at up to 172°.
pub const FOLD_CAP: f32 = 0.99;

/// The weight of `corner` (0–3) in a hinge ([`Hinge::w`]): the fourth is minus the sum of the
/// others (the cotangent weights add up to 0).
pub fn hinge_weight(hinge: &Hinge, corner: u32) -> f32 {
    if corner < 3 {
        hinge.w[corner as usize]
    } else {
        -(hinge.w[0] + hinge.w[1] + hinge.w[2])
    }
}

/// `s = Σ w_j x_j`, taken from the fourth corner (the weights add up to 0): for a hinge folded
/// without stretching, `|s|² / S² = sin²(θ / 2)`, θ the angle between the two triangles' planes
/// (0 when flat), see [`crate::Hinge`].
pub fn hinge_sum(hinge: &Hinge, x: [Vec3; 4]) -> Vec3 {
    (x[0] - x[3]) * hinge.w[0] + (x[1] - x[3]) * hinge.w[1] + (x[2] - x[3]) * hinge.w[2]
}

/// The bending energy of a hinge, J: `½ S² Ψ(q)` with `q = |s|² / S²` (sin²(θ / 2)) and
/// `Ψ(q) = q / (1 − q)` (tan²(θ / 2)) up to [`FOLD_CAP`], then linear in `q`.
pub fn hinge_energy(hinge: &Hinge, x: [Vec3; 4]) -> f32 {
    // A crease or a layer contact (v2 ticket 23).
    if crate::fold::is_fold(hinge) {
        return crate::fold::energy(hinge, x);
    }
    let s = hinge_sum(hinge, x);
    let ss = s.dot(s);
    let inv = hinge.w[3];
    let q = ss * inv;
    if q <= FOLD_CAP {
        return 0.5 * ss / (1.0 - q);
    }
    let r = 1.0 / (1.0 - FOLD_CAP);
    0.5 * (ss * r * r - FOLD_CAP * r * (r - 1.0) / inv)
}

/// The gradient of a hinge's energy for `corner` and its Hessian block (positive semi-definite),
/// exact: with `r = 1 / (1 − q)` (q at most [`FOLD_CAP`]), the gradient is `r² w s` and the block
/// `r² w² I + 4 r³ / S² (w s)(w s)ᵀ` (Ψ' = r², Ψ'' = 2 r³), without the second term beyond the
/// cap, where Ψ is linear (kept there, that term grows with q, and a jersey drape at 20 mm blew
/// up). The same operations as the hinge part of `solve` in `solver.wgsl`.
pub fn hinge_force(hinge: &Hinge, corner: u32, x: [Vec3; 4]) -> (Vec3, Mat3) {
    if crate::fold::is_fold(hinge) {
        return crate::fold::force(hinge, corner, x);
    }
    let s = hinge_sum(hinge, x);
    let w = hinge_weight(hinge, corner);
    let q = s.dot(s) * hinge.w[3];
    let r = 1.0 / (1.0 - q.min(FOLD_CAP));
    let g = r * r;
    let curve = if q <= FOLD_CAP {
        4.0 * r * g * hinge.w[3]
    } else {
        0.0
    };
    let ws = s * w;
    (
        ws * g,
        Mat3::from_diagonal(Vec3::splat(w * w * g)) + outer(ws, ws * curve),
    )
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
    let (u, c) = friction(x - previous, n, contact.friction, lambda, epsilon);
    (force - u * c, hessian + tangent_block(n, c))
}

/// Lagged Coulomb friction (IPC, Li et al. 2020; see [`add_contact`]) for the motion `d` over the
/// step, the unit normal `n`, the coefficient `mu`, the normal force `lambda` and the static range
/// `epsilon`: the tangential motion `u = (I − n nᵀ) d` and the factor `c = μ λ f₁(|u|)/|u|` (the
/// force is `−c u`, the block [`tangent_block`]). The body's contact and the cloth's
/// ([`crate::collide::add_cloth_contacts`]); `friction` in `solver.wgsl`.
pub fn friction(d: Vec3, n: Vec3, mu: f32, lambda: f32, epsilon: f32) -> (Vec3, f32) {
    let u = d - n * n.dot(d);
    let slip = u.dot(u).sqrt();
    let weight = if slip < epsilon {
        (2.0 - slip / epsilon) / epsilon
    } else {
        1.0 / slip
    };
    (u, mu * lambda * weight)
}

/// The friction's block `c (I − n nᵀ)` ([`friction`]); `tangent_block` in `solver.wgsl`.
pub fn tangent_block(n: Vec3, c: f32) -> Mat3 {
    Mat3::from_diagonal(Vec3::splat(c)) - outer(n, n * c)
}

/// How far above the lowest energy it has had a cloth may go before [`limit_energy`] takes
/// energy off, J per kg of cloth (the energy of lifting it by 1 µm): the f32 rounding of the
/// step's energy, and the creep of a strip near rest, stay within it.
pub const ENERGY_SLACK: f32 = 1.0e-5;

/// The most of its kinetic energy a cloth gives to [`limit_energy`] in one step: the rest of the
/// excess waits for the next steps. A burst in one place (a fold that snaps through) then slows
/// the cloth over a few steps instead of stopping it in one. Measured (see `limit_energy`): 0.5
/// and more slow a push that folds the cloth; 0.2 has the most margin of the values tried.
pub const ENERGY_SHARE: f32 = 0.2;

/// The slack of [`limit_energy`] for a cloth of these slot masses, J.
pub fn energy_slack(masses: &[f32]) -> f32 {
    ENERGY_SLACK * masses.iter().sum::<f32>()
}

/// What the energy check does to the velocities after a step (ticket 42, [`limit_energy`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Limit {
    /// Nothing.
    Keep,
    /// `v = a + s (v − a)`, `a` the velocity the step started from (after the air's drag): the
    /// step's change of velocity scaled by `s`.
    Change(f32),
    /// `v = s v`: every velocity scaled by `s`.
    All(f32),
}

/// The energy check after a step (ticket 42): `excess` is how far the cloth's energy is above
/// the lowest it has had, J, before the step plus how much it changed in the step (the sum of
/// what each slot owns, see `cpu.rs`); `sums` the kinetic energy of the velocity `a` that the
/// step started from, the cross term and that of the step's change of velocity
/// `[½ Σ m |a|², Σ m a · (v − a), ½ Σ m |v − a|²]` (the kinetic energy at the end is their sum);
/// `slack` is [`energy_slack`]. Returns what to do to the velocities and the excess after the
/// step. When the excess is more than the slack, the kinetic energy pays for the part above
/// it: from the step's change of velocity if that is enough (the root in [0, 1] of the kinetic
/// energy as a quadratic in the change's scale), else from every velocity. The same operations
/// as `limit_energy` in `solver.wgsl`.
///
/// The sweeps of a step are far from converged with an interactive budget, and an unconverged
/// implicit Euler step is not dissipative: the residual force does work. A stiff flap that swings
/// about a line of hinges (a denim strip at 10 mm, released flat) gained up to 1.2 mJ, four
/// times what gravity gives it, and denim dropped flat on the drape disc at 10 mm blew up (it
/// still does with the area term alone). The gain comes from what the sweeps did in the step, so
/// it is taken first from the step's change of velocity: the motion the cloth had (a fall, a
/// push) goes on. Paying all the excess at once slowed the whole cloth at a burst in one place:
/// a push in the plane of a sheet at 10 mm (the cloth above folds) fell 41.8 mm behind the
/// pointer with a share of 1, 27.4 mm with 0.5, 15.2 mm with 0.2 (16.4 mm before ticket 42).
/// Without the slack (from each step's own gain) a cantilever near rest froze 0.7° from where
/// the other start rested: the rounding of an f32 step (the strip moved by a few nanometres a
/// step) took all its motion, and with it the creep toward rest.
pub fn limit_energy(excess: f32, sums: [f32; 3], slack: f32) -> (Limit, f32) {
    let excess = excess.max(0.0);
    let over = excess - slack;
    let [a, b, c] = sums;
    let kinetic = a + b + c;
    if !(over > 0.0 && kinetic > 0.0) {
        return (Limit::Keep, excess);
    }
    let paid = over.min(ENERGY_SHARE * kinetic);
    let goal = kinetic - paid;
    if a <= goal && c > 0.0 {
        // A + B s + C s² = goal, the larger root (A ≤ goal < A + B + C: it is in [0, 1)).
        let d = goal - a;
        let root = (b * b + 4.0 * c * d).sqrt();
        let s = if b < 0.0 {
            (root - b) / (2.0 * c)
        } else if b + root > 0.0 {
            2.0 * d / (b + root)
        } else {
            0.0
        };
        (Limit::Change(s.min(1.0)), excess - paid)
    } else {
        (Limit::All((goal / kinetic).sqrt()), excess - paid)
    }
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

    /// The test triangle squeezed along the warp to `warp` of its length (and a little along
    /// the weft, sheared, out of plane), turned and moved: its area ratio and positions.
    fn squeezed(warp: f32) -> (f32, [Vec3; 3]) {
        let turn = glam::Quat::from_euler(glam::EulerRot::XYZ, 0.4, -0.2, 0.7);
        let at = Vec3::new(0.3, 0.9, -0.1);
        let local = [
            Vec3::ZERO,
            Vec3::new(0.02 * warp, 0.0005, 0.0003),
            Vec3::new(0.001, 0.03 * 0.95, -0.0004),
        ];
        let x = local.map(|p| turn * p + at);
        let t = triangle();
        let (fw, ff) = deformation(&t, x);
        (fw.cross(ff).length(), x)
    }

    #[test]
    fn a_crushed_triangle_pushes_back_without_bound() {
        // Ticket 42: StVK alone stores less and less below a stretch of 1/√3, nothing at 0; with
        // the area term the energy rises without bound as the area goes to zero.
        let t = triangle();
        let mut last = 0.0;
        for warp in [0.8f32, 0.6, 0.4, 0.2, 0.05, 0.01] {
            let (j, x) = squeezed(warp);
            let energy = membrane_energy(&t, x);
            assert!(energy > last, "{warp}: {energy} J after {last} J");
            last = energy;
            // The force on the squeezed corner opens the triangle along the warp.
            let (g, block) = membrane_force(&t, 1, x);
            let open = (x[1] - x[0]).normalize();
            if j < AREA_FLOOR {
                assert!(g.dot(open) < 0.0, "{warp}: {g}");
            }
            assert!(g.is_finite() && block.is_finite());
            for d in [Vec3::X, Vec3::Y, Vec3::Z, Vec3::new(1.0, -2.0, 0.5)] {
                assert!(d.dot(block * d) >= 0.0);
            }
        }
        assert!(last > 20.0 * membrane_energy(&t, squeezed(0.4).1));
        // Above the floor nothing changes: the energy is StVK's.
        let (j, x) = squeezed(0.9);
        assert!(j > AREA_FLOOR);
        let (fw, ff) = deformation(&t, x);
        let [kw, kf, ks, _] = t.stiffness;
        let (e00, e11, e01) = (
            0.5 * (fw.dot(fw) - 1.0),
            0.5 * (ff.dot(ff) - 1.0),
            0.5 * fw.dot(ff),
        );
        let stvk = 0.5 * kw * e00 * e00 + 0.5 * kf * e11 * e11 + 2.0 * ks * e01 * e01;
        assert_eq!(membrane_energy(&t, x), stvk);
    }

    /// The test triangle stretched in its plane by `warp` and `weft` (the new lengths as ratios).
    fn pulled(warp: f32, weft: f32) -> [Vec3; 3] {
        [
            Vec3::ZERO,
            Vec3::new(0.02 * warp, 0.0, 0.0),
            Vec3::new(0.0, 0.03 * weft, 0.0),
        ]
    }

    #[test]
    fn a_knit_past_its_stretch_limit_gets_stiffer() {
        // v2 ticket 37: up to the limit (a Green strain in `stiffness[3]`) the law is the linear
        // one, bit for bit; past it the stress rises by `HARDENING k (E − E_L)² / E_L`.
        let soft = triangle();
        let lock = green_lock(30.0);
        assert!((lock - 0.345).abs() < 1.0e-6, "{lock}");
        let mut knit = soft;
        knit.stiffness[3] = lock;
        for x in [pulled(1.29, 1.1), pulled(1.0, 1.0), deformed()] {
            assert_eq!(membrane_energy(&knit, x), membrane_energy(&soft, x));
            for corner in 0..3 {
                assert_eq!(
                    membrane_force(&knit, corner, x),
                    membrane_force(&soft, corner, x)
                );
            }
        }
        // Past it along the warp: the energy has the cubic term, and only along the warp.
        let x = pulled(1.5, 1.1);
        let e = 0.5 * (1.5 * 1.5 - 1.0) - lock;
        let extra = membrane_energy(&knit, x) - membrane_energy(&soft, x);
        let expected = soft.stiffness[0] * HARDENING * e * e * e / (3.0 * lock);
        assert!(
            (extra / expected - 1.0).abs() < 1.0e-4,
            "{extra} {expected}"
        );
        // The force and the block are its derivatives.
        let eps = 1.0e-5f32;
        for x in [x, pulled(1.2, 1.6), pulled(1.45, 1.5)] {
            for corner in 0..3u32 {
                let (g, h) = membrane_force(&knit, corner, x);
                for axis in 0..2 {
                    let mut plus = x;
                    let mut minus = x;
                    plus[corner as usize][axis] += eps;
                    minus[corner as usize][axis] -= eps;
                    let numeric = (membrane_energy(&knit, plus) as f64
                        - membrane_energy(&knit, minus) as f64)
                        / (2.0 * eps as f64);
                    assert!(
                        (numeric - g[axis] as f64).abs() <= 1.0e-2 * g.length() as f64,
                        "corner {corner} axis {axis}: {numeric} vs {}",
                        g[axis]
                    );
                    let step = 1.0e-4f32;
                    let mut plus = x;
                    let mut minus = x;
                    plus[corner as usize][axis] += step;
                    minus[corner as usize][axis] -= step;
                    let column = (membrane_force(&knit, corner, plus).0
                        - membrane_force(&knit, corner, minus).0)
                        / (2.0 * step);
                    let exact = h.col(axis);
                    assert!(
                        (column - exact).length() <= 3.0e-2 * exact.length(),
                        "corner {corner} axis {axis}: {column} vs {exact}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_area_term_matches_finite_differences() {
        let t = triangle();
        for warp in [0.5f32, 0.2] {
            let (j, x) = squeezed(warp);
            assert!(j < AREA_FLOOR - 0.05, "{j}");
            let eps = 1.0e-5f32;
            for corner in 0..3u32 {
                let (g, _) = membrane_force(&t, corner, x);
                for axis in 0..3 {
                    let mut plus = x;
                    let mut minus = x;
                    plus[corner as usize][axis] += eps;
                    minus[corner as usize][axis] -= eps;
                    let numeric = (membrane_energy(&t, plus) as f64
                        - membrane_energy(&t, minus) as f64)
                        / (2.0 * eps as f64);
                    assert!(
                        (numeric - g[axis] as f64).abs() <= 5.0e-3 * g.length() as f64,
                        "{warp} corner {corner} axis {axis}: {numeric} vs {}",
                        g[axis]
                    );
                }
            }
        }
    }

    /// A hinge of stiffness `k` on a flat quad that is not symmetric: the edge (0,0)–(0.02,0),
    /// opposite vertices above and below; returns it, |e|² / (A0 + A1), and the rest positions.
    fn hinge(k: f64) -> (Hinge, f64, [glam::DVec2; 4]) {
        use glam::DVec2;
        let rest = [
            DVec2::new(0.0, 0.0),
            DVec2::new(0.02, 0.0),
            DVec2::new(0.006, 0.015),
            DVec2::new(0.013, -0.011),
        ];
        let area = 0.5 * 0.02 * 0.015 + 0.5 * 0.02 * 0.011;
        let w = crate::setup::hinge_weights(rest, area, k);
        let hinge = Hinge {
            v: [0, 1, 2, 3],
            w: w.map(|w| w as f32),
        };
        (hinge, 0.02 * 0.02 / area, rest)
    }

    /// The hinge's quad folded by `theta` (radians) about its edge without stretching, turned and
    /// moved away from the origin.
    fn folded(rest: [glam::DVec2; 4], theta: f64) -> [Vec3; 4] {
        let turn = glam::DQuat::from_euler(glam::EulerRot::XYZ, 0.3, -0.5, 0.8);
        let at = glam::DVec3::new(0.4, 1.1, -0.2);
        rest.map(|p| {
            // The second triangle (below the edge) turns about the x axis.
            let q = if p.y < 0.0 {
                glam::DVec3::new(p.x, p.y * theta.cos(), -p.y * theta.sin())
            } else {
                glam::DVec3::new(p.x, p.y, 0.0)
            };
            (turn * q + at).as_vec3()
        })
    }

    #[test]
    fn a_folded_hinge_stores_tan_squared_of_half_its_angle() {
        // ½ k |e|² / (A0 + A1) (2 tan(θ / 2))², the plate energy on a smooth bend (2 tan(θ / 2) ≈
        // θ) and without bound as the fold closes; the quadratic model stored sin²(θ / 2).
        let k = 2.0e-5;
        let (h, scale, rest) = hinge(k);
        for degrees in [5.0f64, 30.0, 60.0, 90.0, 120.0, 150.0, 165.0] {
            let theta = degrees.to_radians();
            let expected = 0.5 * k * scale * (2.0 * (theta / 2.0).tan()).powi(2);
            let energy = hinge_energy(&h, folded(rest, theta)) as f64;
            assert!(
                (energy / expected - 1.0).abs() < 2.0e-3,
                "{degrees}°: {energy} J, expected {expected} J"
            );
        }
        // Beyond the cap (168.5°) it goes on rising, finite, also at 180°.
        let at_cap = hinge_energy(&h, folded(rest, 168.0f64.to_radians()));
        let closed = hinge_energy(&h, folded(rest, std::f64::consts::PI));
        assert!(closed > at_cap && closed.is_finite(), "{at_cap} {closed}");
        // Flat, turned and moved: no energy.
        assert!(hinge_energy(&h, folded(rest, 0.0)) < 1.0e-12);
    }

    #[test]
    fn the_hinge_gradient_and_hessian_match_finite_differences() {
        let (h, _, rest) = hinge(2.0e-5);
        // Folds of 50°, 140° and 176° (beyond the cap), each with a little stretch (not
        // isometric).
        for (degrees, stretch) in [(50.0f64, 1.0), (140.0, 1.0), (176.0, -1.0)] {
            let mut x = folded(rest, degrees.to_radians());
            x[2] += Vec3::new(0.0004, -0.0003, 0.0002) * stretch;
            let q = hinge_sum(&h, x).length_squared() * h.w[3];
            // Beyond the cap the energy is quadratic (a central difference is exact at any step)
            // and large against its change: a longer step for f32.
            let eps = if degrees > 170.0 {
                assert!(q > FOLD_CAP + 0.005, "{q}");
                1.0e-4f32
            } else {
                assert!(q < FOLD_CAP, "{q}");
                2.0e-5
            };
            for corner in 0..4u32 {
                let (g, block) = hinge_force(&h, corner, x);
                for axis in 0..3 {
                    let mut plus = x;
                    let mut minus = x;
                    plus[corner as usize][axis] += eps;
                    minus[corner as usize][axis] -= eps;
                    let numeric = (hinge_energy(&h, plus) as f64 - hinge_energy(&h, minus) as f64)
                        / (2.0 * eps as f64);
                    assert!(
                        (numeric - g[axis] as f64).abs() <= 2.0e-3 * g.length() as f64,
                        "{degrees}° corner {corner} axis {axis}: {numeric} vs {}",
                        g[axis]
                    );
                    let column = (hinge_force(&h, corner, plus).0
                        - hinge_force(&h, corner, minus).0)
                        / (2.0 * eps);
                    let exact = block.col(axis);
                    assert!(
                        (column - exact).length()
                            <= 1.0e-2 * block.col(0).length().max(exact.length()),
                        "{degrees}° corner {corner} axis {axis}: {column} vs {exact}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_hinge_block_is_positive_semi_definite_and_finite_beyond_the_cap() {
        let (h, _, rest) = hinge(2.0e-5);
        // Closed flat (180°), and pulled open across the edge so that |s| > S (q > 1).
        let closed = folded(rest, std::f64::consts::PI);
        let mut stretched = folded(rest, 2.9);
        stretched[2] += Vec3::new(0.0, 0.0, 0.01);
        for x in [closed, stretched] {
            for corner in 0..4 {
                let (g, block) = hinge_force(&h, corner, x);
                assert!(g.is_finite() && block.is_finite());
                for d in [Vec3::X, Vec3::Y, Vec3::Z, Vec3::new(1.0, -2.0, 0.5)] {
                    assert!(d.dot(block * d) >= 0.0);
                }
            }
            assert!(hinge_energy(&h, x).is_finite());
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
            radius: 0.0,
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
    fn the_energy_check_takes_the_gain_above_the_slack_from_the_step_or_from_all() {
        // Ticket 42. The kinetic energy for the start velocity `a` and the step's change `d` of
        // two slots, the change scaled by `s`; `slow` is a step that slowed them down.
        let (m, a, d) = (
            [0.002f32, 0.003],
            [Vec3::new(0.1, -0.2, 0.05), Vec3::new(0.0, 0.3, -0.1)],
            [Vec3::new(0.05, 0.02, 0.0), Vec3::new(0.01, 0.04, -0.03)],
        );
        let slow = [a[0] * -0.2, a[1] * -0.2];
        let kinetic = |d: [Vec3; 2], s: f32| -> f32 {
            (0..2)
                .map(|i| 0.5 * m[i] * (a[i] + d[i] * s).length_squared())
                .sum()
        };
        let sums = |d: [Vec3; 2]| -> [f32; 3] {
            [
                (0..2).map(|i| 0.5 * m[i] * a[i].dot(a[i])).sum::<f32>(),
                (0..2).map(|i| m[i] * a[i].dot(d[i])).sum(),
                (0..2).map(|i| 0.5 * m[i] * d[i].dot(d[i])).sum(),
            ]
        };
        let slack = 1.0e-6;
        // Within the slack: nothing, the excess is kept; a loss below zero is forgotten.
        assert_eq!(limit_energy(0.8e-6, sums(d), slack), (Limit::Keep, 0.8e-6));
        assert_eq!(limit_energy(-1.0e-3, sums(d), slack), (Limit::Keep, 0.0));
        // The step sped the cloth up by more than the gain: its change pays.
        let gain = 0.25 * (kinetic(d, 1.0) - kinetic(d, 0.0));
        let (limit, left) = limit_energy(gain + slack, sums(d), slack);
        let Limit::Change(s) = limit else {
            panic!("{limit:?}")
        };
        assert!(s > 0.0 && s < 1.0, "{s}");
        assert!((kinetic(d, 1.0) - kinetic(d, s) - gain).abs() < 1.0e-3 * gain);
        assert!((left - slack).abs() < 1.0e-9);
        // The step slowed the cloth down: every velocity pays.
        let gain = 0.05 * kinetic(slow, 1.0);
        let (limit, left) = limit_energy(gain + slack, sums(slow), slack);
        let Limit::All(s) = limit else {
            panic!("{limit:?}")
        };
        assert!((kinetic(slow, 1.0) * (1.0 - s * s) - gain).abs() < 1.0e-3 * gain);
        assert!((left - slack).abs() < 1.0e-9);
        // More than ENERGY_SHARE of the kinetic energy: that share goes, the rest stays in the
        // excess.
        let big = kinetic(slow, 1.0) + 1.0e-3;
        let (limit, left) = limit_energy(big, sums(slow), slack);
        let Limit::All(s) = limit else {
            panic!("{limit:?}")
        };
        assert!((s * s - (1.0 - ENERGY_SHARE)).abs() < 1.0e-6, "{s}");
        assert!(
            (left - (big - ENERGY_SHARE * kinetic(slow, 1.0))).abs() < 1.0e-9,
            "{left}"
        );
        // The same for a step that sped the cloth up, from its change.
        let big = kinetic(d, 1.0) + 1.0e-3;
        let (limit, left) = limit_energy(big, sums(d), slack);
        let Limit::Change(s) = limit else {
            panic!("{limit:?}")
        };
        assert!((kinetic(d, s) - (1.0 - ENERGY_SHARE) * kinetic(d, 1.0)).abs() < 1.0e-8);
        assert!(
            (left - (big - ENERGY_SHARE * kinetic(d, 1.0))).abs() < 1.0e-9,
            "{left}"
        );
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
