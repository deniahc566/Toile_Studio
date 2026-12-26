//! The avatar as the solver sees it (ticket 15): a signed distance field (SDF) on a regular grid,
//! and the floor it stands on.
//!
//! - **The field.** [`Body`] holds the signed distance (metres, negative inside) at the nodes of
//!   a grid, as half floats (f16 bits): the GPU reads the same values from an `r16float` 3D
//!   texture with `textureLoad` (no sampler, no optional feature) and interpolates them itself,
//!   trilinearly, exactly as [`Body::sample`] does here, so the CPU reference and the GPU agree
//!   to rounding. Subnormal halves are stored as zero (a GPU may flush them).
//! - **Made once.** [`Body::from_distance`] samples a signed distance function on the grid; a
//!   coarse pass skips the nodes far from the surface (they get the coarse value, which is far
//!   enough: no cloth touches them). [`Body::of_shape`] is the field of a mannequin
//!   (`toile_avatar::Shape::distance`, the function its mesh is made from; ticket 44: of the
//!   project's measurements): about 0.1–0.2 s natively.
//!   The app makes it in a worker ([`Body::to_bytes`] crosses to the page).
//! - **The floor**: the plane y = [`Body::floor`], a second obstacle (a piece that slides off the
//!   body lands on it and comes to rest).
//!
//! The contact itself (a penalty on the distance and lagged friction) is
//! [`crate::energy::contact_force`]; the per-vertex numbers are [`crate::Contact`].

use std::fmt;

use glam::{DVec3, Vec3, Vec4};
use toile_avatar::grid::{grid_size, sample_grid};

/// The grid step of the avatar's field, metres: the interpolation error is about 0.2 mm on the
/// torso and under 1 mm on the forearm (radius 2.6 cm).
pub const BODY_CELL: f64 = 0.01;
/// A fine node whose coarse cell has every corner at least this far from the surface (metres)
/// gets the coarse value: it is then at least 2.4 cm from the surface (half a coarse diagonal,
/// 2.6 cm, less), more than any contact distance.
const BAND: f64 = 0.05;
/// The room of the field's grid round the body's box, below and above (metres): more than the
/// largest contact distance and a cell, and the floor below the soles. These are the margins of
/// ticket 15's grid.
const FIELD_ROOM: [DVec3; 2] = [
    DVec3::new(0.038, 0.03, 0.038),
    DVec3::new(0.038, 0.038, 0.048),
];
/// The distance the solver uses outside the grid (no contact), metres.
pub const FAR: f32 = 1.0e9;
/// The gap between the body (and the floor) and a fabric of no thickness, metres: it covers the
/// field's interpolation error, the flat triangles of the drawn avatar (inside the true surface on
/// round parts, outside in hollows) and the cloth's own triangles between its vertices. A
/// vertex's contact distance is this plus half the fabric's thickness.
pub const SKIN_OFFSET: f32 = 0.002;
/// The contact stiffness per square metre of cloth, N/m³: a vertex gets this times its area
/// (N/m), so that the penetration does not depend on the mesh: a pressure of 1 kPa (cloth pulled
/// tight round an arm) pushes it 0.1 mm in, the cloth's own weight a few micrometres.
pub const CONTACT_STIFFNESS: f32 = 1.0e7;
/// The speed below which friction holds (static friction), m/s: a vertex on a slope that friction
/// holds creeps at most this fast (IPC's lagged friction, ε_v).
pub const FRICTION_SPEED: f32 = 1.0e-3;
/// A vertex nearer to the body than its contact distance plus this, metres, touches it when a
/// step begins ([`crate::energy::contact_start`]).
pub const CONTACT_RANGE: f32 = 5.0e-4;
/// No iteration takes a vertex nearer to the body (or the floor) than this share of its contact
/// distance ([`crate::energy::keep_out`]): the penalty acts above, a hard limit here.
pub const HARD_SHARE: f32 = 0.5;
/// The bytes of [`Body::to_bytes`] start with this.
const MAGIC: &[u8; 4] = b"TSDF";
/// The header of [`Body::to_bytes`], bytes.
pub const HEADER: usize = 40;

/// The avatar's signed distance field and the floor.
#[derive(Clone, PartialEq)]
pub struct Body {
    /// The position of grid node (0, 0, 0), metres.
    pub origin: Vec3,
    /// The grid step, metres.
    pub cell: f32,
    /// Nodes along x, y and z (at least 2 each).
    pub size: [u32; 3],
    /// The signed distance at each node, f16 bits; x varies fastest, then y, then z.
    pub values: Vec<u16>,
    /// The height of the floor, metres.
    pub floor: f32,
}

impl fmt::Debug for Body {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Body")
            .field("origin", &self.origin)
            .field("cell", &self.cell)
            .field("size", &self.size)
            .field("floor", &self.floor)
            .finish_non_exhaustive()
    }
}

/// Why bytes are not a body field.
#[derive(Debug, Clone, PartialEq)]
pub struct BodyError(pub String);

impl fmt::Display for BodyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "The avatar's collision field is damaged: {}", self.0)
    }
}

impl std::error::Error for BodyError {}

impl Body {
    /// The field of a mannequin of the project's measurements (ticket 44), the floor at y = 0.
    /// The grid is the shape's box (`Shape::bounds`) with [`FIELD_ROOM`] round it: for the
    /// default, x ±0.80, y −0.03–1.80, z −0.26–0.29, 161 × 184 × 56 nodes; larger for a larger
    /// shape.
    pub fn of_shape(shape: &toile_avatar::Shape) -> Body {
        let (min, max) = shape.bounds();
        let [below, above] = FIELD_ROOM;
        let (mut low, mut high) = (min - below, max + above);
        // The body is mirrored about x = 0: so are the grid's nodes (v2 ticket 40), a whole
        // number of cells to each side. Short of the last node by a hair, so that rounding adds
        // none.
        let half = ((-low.x).max(high.x) / BODY_CELL - 1.0e-6).ceil() * BODY_CELL;
        (low.x, high.x) = (-half, half - 1.0e-9);
        Body::from_distance(|p| shape.distance(p), low, high, BODY_CELL, 0.0)
    }

    /// Samples `distance` (signed, metres, negative inside; about a true distance near the
    /// surface and a lower bound further away) on a grid from `min` with step `cell` that covers
    /// `max`. Nodes far from the surface get a coarse interpolation (see [`BAND`]).
    pub fn from_distance(
        distance: impl Fn(DVec3) -> f64,
        min: DVec3,
        max: DVec3,
        cell: f64,
        floor: f32,
    ) -> Body {
        let size = grid_size(min, max, cell);
        let mut values = Vec::with_capacity(size.iter().product());
        sample_grid(distance, min, cell, size, BAND, |value| {
            values.push(f16_bits(value as f32));
        });
        let [nx, ny, nz] = size;
        Body {
            origin: min.as_vec3(),
            cell: cell as f32,
            size: [nx as u32, ny as u32, nz as u32],
            values,
            floor,
        }
    }

    /// The value at node (i, j, k), metres.
    pub fn node(&self, i: u32, j: u32, k: u32) -> f32 {
        let [nx, ny, _] = self.size;
        f32_from_f16(self.values[((k * ny + j) * nx + i) as usize])
    }

    /// The field at `p`: xyz its gradient (trilinear in the cell, not normalised), w the signed
    /// distance, metres. Outside the grid: `(0, 0, 0, FAR)`. The same operations as
    /// `body_distance` in `solver.wgsl`.
    pub fn sample(&self, p: Vec3) -> Vec4 {
        let inv_cell = 1.0 / self.cell;
        let g = (p - self.origin) * inv_cell;
        let [nx, ny, nz] = self.size;
        let last = Vec3::new((nx - 1) as f32, (ny - 1) as f32, (nz - 1) as f32);
        // Also false for NaN.
        let inside = g.x >= 0.0
            && g.y >= 0.0
            && g.z >= 0.0
            && g.x <= last.x
            && g.y <= last.y
            && g.z <= last.z;
        if !inside {
            return Vec4::new(0.0, 0.0, 0.0, FAR);
        }
        let i = (g.x.floor() as u32).min(nx - 2);
        let j = (g.y.floor() as u32).min(ny - 2);
        let k = (g.z.floor() as u32).min(nz - 2);
        let t = g - Vec3::new(i as f32, j as f32, k as f32);
        let c000 = self.node(i, j, k);
        let c100 = self.node(i + 1, j, k);
        let c010 = self.node(i, j + 1, k);
        let c110 = self.node(i + 1, j + 1, k);
        let c001 = self.node(i, j, k + 1);
        let c101 = self.node(i + 1, j, k + 1);
        let c011 = self.node(i, j + 1, k + 1);
        let c111 = self.node(i + 1, j + 1, k + 1);
        // Along x, then y, then z.
        let x00 = c000 + (c100 - c000) * t.x;
        let x10 = c010 + (c110 - c010) * t.x;
        let x01 = c001 + (c101 - c001) * t.x;
        let x11 = c011 + (c111 - c011) * t.x;
        let y0 = x00 + (x10 - x00) * t.y;
        let y1 = x01 + (x11 - x01) * t.y;
        let d = y0 + (y1 - y0) * t.z;
        // The derivatives of the same interpolation, per cell, then per metre.
        let dx0 = (c100 - c000) + ((c110 - c010) - (c100 - c000)) * t.y;
        let dx1 = (c101 - c001) + ((c111 - c011) - (c101 - c001)) * t.y;
        let dx = dx0 + (dx1 - dx0) * t.z;
        let dy = (x10 - x00) + ((x11 - x01) - (x10 - x00)) * t.z;
        let dz = y1 - y0;
        Vec4::new(dx * inv_cell, dy * inv_cell, dz * inv_cell, d)
    }

    /// The nearest obstacle at `p`, body or floor: xyz the outward unit normal, w the signed
    /// distance (`FAR` and a zero normal if neither is near, or the field has no direction there). The same operations as
    /// `obstacle` in `solver.wgsl`.
    pub fn obstacle(&self, p: Vec3) -> Vec4 {
        let field = self.sample(p);
        let floor = p.y - self.floor;
        if floor < field.w {
            return Vec4::new(0.0, 1.0, 0.0, floor);
        }
        let g = field.truncate();
        let gg = g.dot(g);
        // No direction (outside the grid, or a flat spot deep inside): no contact.
        if gg.is_nan() || gg <= 1.0e-12 {
            return Vec4::new(0.0, 0.0, 0.0, FAR);
        }
        (g / gg.sqrt()).extend(field.w)
    }

    /// Moves `p` out of the body and the floor until it is at least `distance` from them (a few
    /// steps along the normal), for first positions that start too close.
    pub fn push_out(&self, p: Vec3, distance: f32) -> Vec3 {
        let mut p = p;
        for _ in 0..8 {
            let o = self.obstacle(p);
            if o.w >= distance || o.truncate() == Vec3::ZERO {
                break;
            }
            // A little more than the gap: the field is not an exact distance.
            p += o.truncate() * ((distance - o.w) * 1.05 + 1.0e-5);
        }
        p
    }

    /// The field as bytes (to send it from a worker): "TSDF", version 1, the size (3 × u32), the
    /// origin, the cell and the floor (5 × f32), then the f16 values, little-endian.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(HEADER + self.values.len() * 2);
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&1u32.to_le_bytes());
        for n in self.size {
            bytes.extend_from_slice(&n.to_le_bytes());
        }
        for v in [
            self.origin.x,
            self.origin.y,
            self.origin.z,
            self.cell,
            self.floor,
        ] {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        for v in &self.values {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        bytes
    }

    /// Reads [`Body::to_bytes`].
    pub fn from_bytes(bytes: &[u8]) -> Result<Body, BodyError> {
        let header = &bytes[..bytes.len().min(HEADER)];
        Body::from_header(header, bytes.len(), |values| {
            values.copy_from_slice(&bytes[HEADER..]);
        })
    }

    /// Reads [`Body::to_bytes`] of `len` bytes from its first [`HEADER`] bytes;
    /// `copy_values` copies the rest (the f16 values, little-endian) into the bytes of the
    /// field's values, which have their length. So a field from JavaScript is copied once,
    /// straight into the values.
    pub fn from_header(
        header: &[u8],
        len: usize,
        copy_values: impl FnOnce(&mut [u8]),
    ) -> Result<Body, BodyError> {
        let error = |what: &str| BodyError(what.to_owned());
        if header.len() < HEADER || &header[..4] != MAGIC {
            return Err(error("not a field"));
        }
        let word = |at: usize| u32::from_le_bytes(header[at..at + 4].try_into().expect("4 bytes"));
        let float = |at: usize| f32::from_bits(word(at));
        if word(4) != 1 {
            return Err(error("unknown version"));
        }
        let size = [word(8), word(12), word(16)];
        let count = size.iter().try_fold(1usize, |count, &n| {
            (n >= 2).then(|| count.checked_mul(n as usize)).flatten()
        });
        let Some(count) =
            count.filter(|c| c.checked_mul(2).and_then(|b| b.checked_add(HEADER)) == Some(len))
        else {
            return Err(error("wrong size"));
        };
        let origin = Vec3::new(float(20), float(24), float(28));
        let cell = float(32);
        let floor = float(36);
        if !(origin.is_finite() && cell.is_finite() && cell > 0.0 && floor.is_finite()) {
            return Err(error("bad grid"));
        }
        let mut values = vec![0u16; count];
        copy_values(bytemuck::cast_slice_mut(&mut values));
        for value in &mut values {
            *value = u16::from_le(*value);
        }
        Ok(Body {
            origin,
            cell,
            size,
            values,
            floor,
        })
    }
}

/// f32 to f16 bits, rounded to nearest (ties to even). Magnitudes below the smallest normal half
/// (2⁻¹⁴) become zero, larger than the largest (65504) the largest.
pub fn f16_bits(value: f32) -> u16 {
    let sign = ((value.to_bits() >> 16) & 0x8000) as u16;
    let a = value.abs();
    // Also NaN.
    if a.is_nan() || a < 6.103_515_6e-5 {
        return sign;
    }
    if a >= 65504.0 {
        return sign | 0x7bff;
    }
    let bits = a.to_bits();
    let exponent = (bits >> 23) as i32 - 127 + 15;
    let mantissa = bits & 0x7f_ffff;
    let mut half = ((exponent as u32) << 10) | (mantissa >> 13);
    let rest = mantissa & 0x1fff;
    if rest > 0x1000 || (rest == 0x1000 && half & 1 == 1) {
        half += 1;
    }
    sign | half as u16
}

/// f16 bits to f32 (exact).
pub fn f32_from_f16(half: u16) -> f32 {
    let sign = ((half & 0x8000) as u32) << 16;
    let exponent = ((half >> 10) & 0x1f) as u32;
    let mantissa = (half & 0x3ff) as u32;
    let magnitude = match exponent {
        0 => mantissa as f32 * (1.0 / 16_777_216.0),
        31 => {
            if mantissa == 0 {
                f32::INFINITY
            } else {
                f32::NAN
            }
        }
        _ => f32::from_bits(((exponent + 112) << 23) | (mantissa << 13)),
    };
    f32::from_bits(sign | magnitude.to_bits())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halves_round_trip_and_round_to_nearest() {
        for v in [
            0.0f32, 1.0, -2.5, 0.000_1, 0.333_25, 1.75, 65504.0, -0.031_25,
        ] {
            let h = f16_bits(v);
            let back = f32_from_f16(h);
            assert!((back - v).abs() <= v.abs() * 4.9e-4, "{v} → {back}");
            assert_eq!(f16_bits(back), h, "{v}");
        }
        assert_eq!(f16_bits(1.0), 0x3c00);
        assert_eq!(f16_bits(-2.0), 0xc000);
        assert_eq!(f16_bits(65504.0), 0x7bff);
        assert_eq!(f16_bits(1.0e6), 0x7bff);
        // Subnormal halves are not made.
        assert_eq!(f16_bits(3.0e-5), 0);
        assert_eq!(f16_bits(-3.0e-5), 0x8000);
        // 1 + 2⁻¹¹ is halfway between 1 and the next half: ties go to even (1).
        assert_eq!(f16_bits(1.0 + 1.0 / 2048.0), 0x3c00);
        assert_eq!(f16_bits(1.0 + 3.0 / 2048.0), 0x3c02);
        assert_eq!(f32_from_f16(0x0001), 1.0 / 16_777_216.0);
    }

    fn sphere() -> Body {
        // A ball of radius 0.1 m at (0, 0.5, 0), on a 2 cm grid.
        Body::from_distance(
            |p| (p - DVec3::new(0.0, 0.5, 0.0)).length() - 0.1,
            DVec3::new(-0.2, 0.3, -0.2),
            DVec3::new(0.2, 0.7, 0.2),
            0.02,
            0.0,
        )
    }

    #[test]
    fn the_field_of_a_ball_is_its_distance_and_its_gradient_points_out() {
        let body = sphere();
        assert_eq!(body.size, [21, 21, 21]);
        let center = Vec3::new(0.0, 0.5, 0.0);
        for direction in [Vec3::X, Vec3::NEG_Y, Vec3::new(0.3, 0.5, -0.8).normalize()] {
            for r in [0.09f32, 0.1, 0.103, 0.12] {
                let p = center + direction * r;
                let s = body.sample(p);
                // Interpolation error: under h² / (8 r) ≈ 0.5 mm, f16 rounding.
                assert!((s.w - (r - 0.1)).abs() < 1.0e-3, "{direction} {r}: {}", s.w);
                let n = s.truncate().normalize();
                assert!(n.dot(direction) > 0.98, "{direction} {r}: {n}");
                let o = body.obstacle(p);
                assert_eq!(o.w, s.w);
                assert!((o.truncate().length() - 1.0).abs() < 1.0e-6);
            }
        }
        // Outside the grid: far.
        assert_eq!(body.sample(Vec3::new(1.0, 0.5, 0.0)).w, FAR);
        // The floor is nearer than the ball below y = 0.2 (the ball is far there).
        let o = body.obstacle(Vec3::new(0.0, 0.01, 0.0));
        assert_eq!(o, Vec4::new(0.0, 1.0, 0.0, 0.01));
    }

    #[test]
    fn the_coarse_pass_keeps_the_exact_values_near_the_surface() {
        let body = sphere();
        let full = |p: DVec3| (p - DVec3::new(0.0, 0.5, 0.0)).length() - 0.1;
        let [nx, ny, nz] = body.size;
        let mut near = 0;
        for k in 0..nz {
            for j in 0..ny {
                for i in 0..nx {
                    let p = body.origin.as_dvec3()
                        + DVec3::new(i as f64, j as f64, k as f64) * body.cell as f64;
                    let exact = full(p);
                    let value = body.node(i, j, k);
                    if exact.abs() < 0.024 {
                        near += 1;
                        assert_eq!(value, f32_from_f16(f16_bits(exact as f32)), "{p}");
                    } else {
                        // Far nodes: the same sign, at least the band less half a coarse cell.
                        assert_eq!(value > 0.0, exact > 0.0, "{p}");
                        assert!(value.abs() > 0.02, "{p}: {value}");
                    }
                }
            }
        }
        assert!(near > 500, "{near}");
    }

    #[test]
    fn push_out_moves_a_point_to_the_contact_distance() {
        let body = sphere();
        let center = Vec3::new(0.0, 0.5, 0.0);
        let p = body.push_out(center + Vec3::new(0.0, 0.0, 0.08), 0.003);
        assert!(body.obstacle(p).w >= 0.003, "{p}");
        assert!((p.z - 0.103).abs() < 1.5e-3, "{p}");
        // A point already far stays.
        let q = center + Vec3::new(0.0, 0.0, 0.15);
        assert_eq!(body.push_out(q, 0.003), q);
    }

    #[test]
    fn the_bytes_read_back() {
        let body = sphere();
        let bytes = body.to_bytes();
        assert_eq!(Body::from_bytes(&bytes).unwrap(), body);
        assert!(Body::from_bytes(&bytes[..bytes.len() - 2]).is_err());
        assert!(Body::from_bytes(b"nothing here, really, not at all...!").is_err());
    }
}
