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
//! - Inertia: `m / (2h²) |x − y|²`.

use glam::{Mat3, Vec3};

use crate::setup::{Hinge, Triangle};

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
