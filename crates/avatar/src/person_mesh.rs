//! A person fitted to a shape (v2 ticket 22), as bytes: a small wasm module of its own makes them
//! (`crates/person-web`, loaded with the person's files), and the app's engine draws them
//! (`crates/web/src/person.rs`).

use crate::BodyKind;
use crate::person::{Material, Person};
use crate::refine::refine;

const MAGIC: &[u8; 4] = b"TPFT";

/// The floats of one vertex: position (3), normal (3), texture coordinate (2), occlusion (1) and
/// tangent (3, the hair's), the layout of the renderer's vertex.
pub const VERTEX_FLOATS: usize = 12;

/// One fitted surface of a person.
#[derive(Debug, Clone, PartialEq)]
pub struct MeshSurface {
    pub material: Material,
    pub color: [u8; 3],
    /// [`VERTEX_FLOATS`] floats a vertex.
    pub vertices: Vec<f32>,
    pub indices: Vec<u32>,
    /// The lighter triangles of the live view, over the same vertices; empty: `indices`.
    pub live: Vec<u32>,
}

/// A fitted person: what the canvas draws and what a glTF file gets.
#[derive(Debug, Clone, PartialEq)]
pub struct PersonMesh {
    pub kind: BodyKind,
    pub surfaces: Vec<MeshSurface>,
}

impl PersonMesh {
    /// The person of the file `person` (a `.person`) with the hair of `hair` (a `.hair`), fitted
    /// to the mannequin of `shape` (the bytes of `avatarShape` or `defaultAvatarShape`). An error
    /// for a file that cannot be read or is of the other kind.
    pub fn fit(person: &[u8], hair: &[u8], shape: &[u8]) -> Result<PersonMesh, String> {
        let mut person = Person::from_bytes(person).map_err(|e| e.to_string())?;
        person.set_hair(hair).map_err(|e| e.to_string())?;
        let avatar = crate::Avatar::from_bytes(shape).map_err(|e| e.to_string())?;
        if avatar.measurements().kind != person.kind() {
            return Err("The person is of the other kind.".into());
        }
        let surfaces = person
            .surfaces()
            .iter()
            .zip(person.fit(avatar.shape()))
            .enumerate()
            .map(|(k, (surface, mesh))| {
                let mut vertices = Vec::with_capacity(mesh.positions.len() * VERTEX_FLOATS);
                for i in 0..mesh.positions.len() {
                    vertices.extend(mesh.positions[i]);
                    vertices.extend(mesh.normals[i]);
                    vertices.extend(surface.uvs.get(i).copied().unwrap_or_default());
                    vertices.push(surface.occlusion.get(i).copied().unwrap_or(1.0));
                    vertices.extend(surface.tangents.get(i).copied().unwrap_or_default());
                }
                let (mut indices, live) = (surface.indices.clone(), surface.live.clone());
                // The body is the first surface: its head is split finer.
                if k == 0 {
                    let (point, fine) = (person.render_points(), person.head_points());
                    // The live view keeps its light triangles; their vertices take the
                    // smoothed places.
                    (indices, _) = refine(&mut vertices, point, &fine, &indices, &[]);
                }
                MeshSurface {
                    material: surface.material,
                    color: surface.color,
                    vertices,
                    indices,
                    live,
                }
            })
            .collect();
        Ok(PersonMesh {
            kind: avatar.measurements().kind,
            surfaces,
        })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        let word = |out: &mut Vec<u8>, v: usize| out.extend((v as u32).to_le_bytes());
        word(&mut out, self.kind.code() as usize);
        word(&mut out, self.surfaces.len());
        for s in &self.surfaces {
            let material = Material::ALL
                .iter()
                .position(|&m| m == s.material)
                .expect("every material is in the list");
            word(&mut out, material);
            out.extend([s.color[0], s.color[1], s.color[2], 0]);
            word(&mut out, s.vertices.len());
            word(&mut out, s.indices.len());
            word(&mut out, s.live.len());
            out.extend_from_slice(bytemuck::cast_slice(&s.vertices));
            out.extend_from_slice(bytemuck::cast_slice(&s.indices));
            out.extend_from_slice(bytemuck::cast_slice(&s.live));
        }
        out
    }

    /// `None` for bytes that are not a fitted person.
    pub fn from_bytes(mut bytes: &[u8]) -> Option<PersonMesh> {
        let mut take = |n: usize| {
            let part = bytes.get(..n)?;
            bytes = &bytes[n..];
            Some(part)
        };
        if take(4)? != MAGIC {
            return None;
        }
        let word = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize;
        let kind = BodyKind::from_code(word(take(4)?) as u32)?;
        let count = word(take(4)?);
        let mut surfaces = Vec::new();
        for _ in 0..count {
            let material = *Material::ALL.get(word(take(4)?))?;
            let color = take(4)?;
            let color = [color[0], color[1], color[2]];
            let (nf, ni, nl) = (word(take(4)?), word(take(4)?), word(take(4)?));
            // Three arrays of words: the vertices' floats and the two index lists.
            let mut words = |n: usize| take(n.checked_mul(4)?);
            let (vertices, indices, live) = (words(nf)?, words(ni)?, words(nl)?);
            let vertices: Vec<f32> = bytemuck::pod_collect_to_vec(vertices);
            let indices: Vec<u32> = bytemuck::pod_collect_to_vec(indices);
            let live: Vec<u32> = bytemuck::pod_collect_to_vec(live);
            let count = nf / VERTEX_FLOATS;
            if nf % VERTEX_FLOATS != 0 || indices.iter().chain(&live).any(|&i| i as usize >= count)
            {
                return None;
            }
            surfaces.push(MeshSurface {
                material,
                color,
                vertices,
                indices,
                live,
            });
        }
        bytes.is_empty().then_some(PersonMesh { kind, surfaces })
    }
}

/// Carries the color of the opaque pixels of a cut-out texture (`rgba`, `width` pixels a row) a
/// few pixels out into its transparent ones, so that the filtering at an edge does not mix in
/// black. The alpha stays.
pub fn bleed(width: usize, rgba: &mut [u8]) {
    let (w, h) = (width, rgba.len() / 4 / width.max(1));
    let mut filled: Vec<bool> = rgba.chunks_exact(4).map(|p| p[3] > 8).collect();
    for _ in 0..4 {
        let before = filled.clone();
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                if before[i] {
                    continue;
                }
                let around = [
                    (x > 0).then(|| i - 1),
                    (x + 1 < w).then(|| i + 1),
                    (y > 0).then(|| i - w),
                    (y + 1 < h).then(|| i + w),
                ];
                let mut sum = [0u32; 3];
                let mut n = 0;
                for j in around.into_iter().flatten().filter(|&j| before[j]) {
                    for c in 0..3 {
                        sum[c] += u32::from(rgba[4 * j + c]);
                    }
                    n += 1;
                }
                for (c, total) in sum.iter().enumerate() {
                    if let Some(mean) = total.checked_div(n) {
                        rgba[4 * i + c] = mean as u8;
                        filled[i] = true;
                    }
                }
            }
        }
    }
}
