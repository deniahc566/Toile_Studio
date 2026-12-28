//! The avatar: the body that garments drape on.
//!
//! Units and axes are the glTF ones, and the ones of the whole 3D side of Toile: metres, y up,
//! right-handed, the avatar faces +z and stands on the floor (y = 0). Its left side is +x.
//!
//! - [`Mesh`]: an indexed triangle mesh with smooth vertex normals.
//! - [`glb`]: reads a mesh from glTF binary (`.glb`), and writes one ([`json`]: its JSON reader).
//! - [`scene`]: writes several meshes with materials and UVs as one `.glb` (the garment export,
//!   ticket 20), and the UV mapping from the pattern.
//! - [`arrange`]: the arrangement points (ticket 14): where pieces go on the avatar, and how a
//!   piece is wrapped on a cylinder around a body part.
//! - [`body`]: the body's [`Measurements`] (tickets 44, v2 01 and 02), how the details follow
//!   the main measurements, and their plausible ranges.
//! - [`mannequin`]: the procedural mannequin, a [`Shape`] for a set of [`Measurements`] (ticket
//!   44, v2 ticket 02). `cargo run -p toile-avatar --bin make-mannequin` writes the default one to
//!   `assets/mannequin.glb`, the file that the app loads.
//! - [`Avatar`] (`model.rs`): a shape and its arrangement points, and their bytes (a worker of the
//!   app makes an avatar of other measurements).
//! - [`lod`]: a lighter copy of a mesh, for the live view.
//! - [`person`]: a human body that is drawn in place of the mannequin, fitted to a [`Shape`]
//!   (v2 ticket 22).
//!
//! No web or GPU code: the app gives the `.glb` bytes, the renderer gets a [`Mesh`].

pub mod arrange;
pub mod body;
pub mod glb;
pub mod grid;
pub mod json;
pub mod lod;
pub mod mannequin;
pub mod model;
pub mod person;
pub mod person_mesh;
pub mod refine;
pub mod scene;

pub use body::{BodyKind, Measurement, MeasurementSet, Measurements, OutOfRange};
pub use mannequin::Shape;
pub use model::{Avatar, AvatarError};

use glam::Vec3;

/// The bundled sample avatar (see [`mannequin`]). The app loads the same file as a static asset.
pub const SAMPLE_GLB: &[u8] = include_bytes!("../assets/mannequin.glb");

/// An indexed triangle mesh in metres. Triangles are counter-clockwise seen from outside.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mesh {
    pub positions: Vec<[f32; 3]>,
    /// One unit normal per position.
    pub normals: Vec<[f32; 3]>,
    /// Three per triangle.
    pub indices: Vec<u32>,
}

/// An axis-aligned box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub min: Vec3,
    pub max: Vec3,
}

impl Bounds {
    pub fn size(&self) -> Vec3 {
        self.max - self.min
    }

    pub fn center(&self) -> Vec3 {
        (self.min + self.max) * 0.5
    }
}

impl Mesh {
    pub fn vertex_count(&self) -> usize {
        self.positions.len()
    }

    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    /// The box around all positions, or `None` for an empty mesh.
    pub fn bounds(&self) -> Option<Bounds> {
        let mut points = self.positions.iter().map(|p| Vec3::from_array(*p));
        let first = points.next()?;
        let (min, max) = points.fold((first, first), |(min, max), p| (min.min(p), max.max(p)));
        Some(Bounds { min, max })
    }

    /// Smooth normals from the triangles (area-weighted), for meshes that come without normals.
    pub fn compute_normals(&mut self) {
        let mut sums = vec![Vec3::ZERO; self.positions.len()];
        for triangle in self.indices.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|i| triangle[i] as usize);
            let [pa, pb, pc] = [a, b, c].map(|i| Vec3::from_array(self.positions[i]));
            let normal = (pb - pa).cross(pc - pa);
            for i in [a, b, c] {
                sums[i] += normal;
            }
        }
        self.normals = sums
            .into_iter()
            .map(|n| n.try_normalize().unwrap_or(Vec3::Y).to_array())
            .collect();
    }

    /// Checks the invariants that the renderer and the later tools rely on.
    pub fn validate(&self) -> Result<(), String> {
        if self.normals.len() != self.positions.len() {
            return Err(format!(
                "{} normals for {} positions",
                self.normals.len(),
                self.positions.len()
            ));
        }
        if !self.indices.len().is_multiple_of(3) {
            return Err(format!(
                "{} indices is not whole triangles",
                self.indices.len()
            ));
        }
        let count = self.positions.len() as u64;
        if let Some(bad) = self.indices.iter().find(|&&i| u64::from(i) >= count) {
            return Err(format!("index {bad} is out of range ({count} vertices)"));
        }
        if !self
            .positions
            .iter()
            .chain(&self.normals)
            .flatten()
            .all(|v| v.is_finite())
        {
            return Err("a position or normal is not finite".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_and_normals_of_a_triangle() {
        let mut mesh = Mesh {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 2.0, 0.0]],
            normals: vec![],
            indices: vec![0, 1, 2],
        };
        assert!(mesh.validate().is_err());
        mesh.compute_normals();
        assert_eq!(mesh.normals, vec![[0.0, 0.0, 1.0]; 3]);
        mesh.validate().unwrap();
        let bounds = mesh.bounds().unwrap();
        assert_eq!(bounds.min, Vec3::ZERO);
        assert_eq!(bounds.size(), Vec3::new(1.0, 2.0, 0.0));
        assert_eq!(Mesh::default().bounds(), None);
    }

    #[test]
    fn validate_finds_bad_indices() {
        let mesh = Mesh {
            positions: vec![[0.0; 3]; 2],
            normals: vec![[0.0, 1.0, 0.0]; 2],
            indices: vec![0, 1, 2],
        };
        assert_eq!(
            mesh.validate(),
            Err("index 2 is out of range (2 vertices)".into())
        );
    }
}
