//! A glTF binary (`.glb`) with several meshes, one material each, for the garment export
//! (ticket 20). A small writer like [`crate::glb::write`], no `gltf` crate (about 500 KB of
//! WebAssembly); the tests check its files against the `gltf` crate, and the app's browser test
//! runs the Khronos glTF Validator on a real export.
//!
//! Units and axes are those of the rest of the 3D side: metres, y up, right-handed.
//!
//! **UVs** ([`grain_uv`]): a point of the pattern (mm, y down) goes to `u = p · weft`,
//! `v = p · warp`, both divided by 1000: u runs along the weft, v along the warp, and one UV unit
//! is one metre of fabric. With a grainline at 0° (warp pointing down the pattern, `weft = +x`)
//! the UV is the pattern in metres, and in glTF's texture space (v down) the image is not flipped.
//! A texture then repeats every metre of fabric; use a repeating sampler.

use crate::glb::{AssetInfo, container, json_f32, json_string};
use glam::Vec3;

/// The warp and the weft of a grainline angle `a` (radians) in the pattern plane (mm, y down):
/// warp = (−sin a, cos a), weft = (cos a, sin a). The same as `Grainline::warp` / `weft` in the
/// engine.
pub fn grain_axes(angle: f64) -> ([f64; 2], [f64; 2]) {
    ([-angle.sin(), angle.cos()], [angle.cos(), angle.sin()])
}

/// The UV of a pattern point `pattern` (mm) for the unit vectors `warp` and `weft` of the piece's
/// grain: `(p · weft, p · warp) / 1000`, so that one UV unit is one metre of fabric.
pub fn grain_uv(pattern: [f32; 2], warp: [f64; 2], weft: [f64; 2]) -> [f32; 2] {
    let (x, y) = (f64::from(pattern[0]), f64::from(pattern[1]));
    [
        ((x * weft[0] + y * weft[1]) / 1000.0) as f32,
        ((x * warp[0] + y * warp[1]) / 1000.0) as f32,
    ]
}

/// The linear value of an sRGB component (0–1), the transfer function of IEC 61966-2-1.
pub fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Smooth normals (area-weighted) of an indexed triangle mesh. A vertex that no triangle uses, or
/// whose triangles have no area, gets +z (a glTF normal must have length 1).
pub fn smooth_normals(positions: &[[f32; 3]], indices: &[u32]) -> Vec<[f32; 3]> {
    let mut normals = Vec::new();
    smooth_normals_into(positions, indices, &mut normals);
    normals
}

/// [`smooth_normals`] into `normals` (its room is kept: a cloth's normals in each frame).
pub fn smooth_normals_into(positions: &[[f32; 3]], indices: &[u32], normals: &mut Vec<[f32; 3]>) {
    normals.clear();
    normals.resize(positions.len(), [0.0; 3]);
    for t in indices.chunks_exact(3) {
        let p = |i: u32| Vec3::from_array(positions[i as usize]);
        let n = (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0]));
        for &i in t {
            let sum = &mut normals[i as usize];
            *sum = (Vec3::from_array(*sum) + n).to_array();
        }
    }
    for sum in normals.iter_mut() {
        let n = Vec3::from_array(*sum).normalize_or_zero();
        *sum = if n == Vec3::ZERO { Vec3::Z } else { n }.to_array();
    }
}

/// The normals of a mesh that is folded sharply at the edges `creases`, for a file: a vertex on a
/// fold has one normal for each side of it, so it is in the mesh once for each.
#[derive(Debug, Clone, PartialEq)]
pub struct SplitNormals {
    /// The vertex after the last of the mesh, `k` places on, is a copy of vertex `copies[k]`.
    pub copies: Vec<u32>,
    /// The mesh's triangles, with the copies on their sides.
    pub indices: Vec<u32>,
    /// One for each vertex, then one for each copy.
    pub normals: Vec<[f32; 3]>,
}

impl SplitNormals {
    /// Appends each copy's value to `values`, one per vertex of the mesh (a list that has none
    /// stays empty).
    pub fn extend<T: Copy>(&self, values: &mut Vec<T>) {
        for &v in &self.copies {
            if let Some(&value) = values.get(v as usize) {
                values.push(value);
            }
        }
    }
}

/// [`smooth_normals`] that do not cross the edges of `creases`. Without creases: the same
/// normals, no copy, the same triangles.
pub fn split_normals(
    positions: &[[f32; 3]],
    indices: &[u32],
    creases: &[[u32; 2]],
) -> SplitNormals {
    let mut split = SplitNormals {
        copies: Vec::new(),
        indices: indices.to_vec(),
        normals: smooth_normals(positions, indices),
    };
    let edge = |a: u32, b: u32| (a.min(b), a.max(b));
    let cut: std::collections::HashSet<(u32, u32)> =
        creases.iter().map(|&[a, b]| edge(a, b)).collect();
    let mut on: Vec<u32> = creases.iter().flatten().copied().collect();
    on.sort_unstable();
    on.dedup();
    // The triangles at each of them, in their order.
    let mut fans: Vec<Vec<usize>> = vec![Vec::new(); on.len()];
    for (t, triangle) in indices.chunks_exact(3).enumerate() {
        for (k, v) in triangle.iter().enumerate() {
            // (Once, for a triangle that has a vertex twice.)
            if !triangle[..k].contains(v)
                && let Ok(i) = on.binary_search(v)
            {
                fans[i].push(t);
            }
        }
    }
    for (v, around) in on.into_iter().zip(fans) {
        // The sides: the triangles that share an edge at `v` that is no fold.
        let mut side: Vec<usize> = (0..around.len()).collect();
        for i in 0..around.len() {
            for j in i + 1..around.len() {
                let [a, b] = [around[i], around[j]].map(|t| &indices[3 * t..3 * t + 3]);
                let joined = a
                    .iter()
                    .any(|&u| u != v && b.contains(&u) && !cut.contains(&edge(u, v)));
                if joined && side[i] != side[j] {
                    let (from, to) = (side[j], side[i]);
                    side.iter_mut().for_each(|s| {
                        if *s == from {
                            *s = to;
                        }
                    });
                }
            }
        }
        let mut sides = side.clone();
        sides.sort_unstable();
        sides.dedup();
        for (n, &group) in sides.iter().enumerate() {
            let mut sum = Vec3::ZERO;
            for (i, &t) in around.iter().enumerate() {
                if side[i] == group {
                    let p = |k: usize| Vec3::from_array(positions[indices[3 * t + k] as usize]);
                    sum += (p(1) - p(0)).cross(p(2) - p(0));
                }
            }
            let normal = sum.try_normalize().unwrap_or(Vec3::Z).to_array();
            if n == 0 {
                split.normals[v as usize] = normal;
                continue;
            }
            let copy = (positions.len() + split.copies.len()) as u32;
            split.copies.push(v);
            split.normals.push(normal);
            for (i, &t) in around.iter().enumerate() {
                if side[i] == group {
                    for index in &mut split.indices[3 * t..3 * t + 3] {
                        if *index == v {
                            *index = copy;
                        }
                    }
                }
            }
        }
    }
    split
}

/// A metallic-roughness material, double-sided or not.
#[derive(Debug, Clone, PartialEq)]
pub struct Material {
    pub name: String,
    /// `baseColorFactor`: linear RGBA.
    pub base_color: [f32; 4],
    pub double_sided: bool,
    pub roughness: f32,
    /// `baseColorTexture`, if there is one (Toile v2 ticket 11: a print or a logo).
    pub texture: Option<TextureRef>,
    /// `alphaMode` `BLEND` (a logo over its piece), else `OPAQUE`.
    pub blend: bool,
    /// `alphaMode` `MASK` with this `alphaCutoff` (hair, cut out of its texture).
    pub cutoff: Option<f32>,
}

/// A material's base color texture: an image of the scene ([`SceneImage`]), the UV set of the
/// mesh that it uses (`TEXCOORD_0` or `TEXCOORD_1`), and whether it repeats (a print) or is
/// clamped at its edges (a logo).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextureRef {
    pub image: usize,
    pub tex_coord: u32,
    pub repeat: bool,
}

/// An image file in the scene's binary chunk (a PNG or a JPEG, as it is).
#[derive(Debug, Clone, PartialEq)]
pub struct SceneImage {
    pub name: String,
    /// `image/png` or `image/jpeg`.
    pub mime: &'static str,
    pub bytes: Vec<u8>,
}

/// One mesh of the scene, with the index of its material.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneMesh {
    pub name: String,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// `TEXCOORD_0`, if there is one (the avatar has none).
    pub uvs: Option<Vec<[f32; 2]>>,
    /// `TEXCOORD_1`, if there is one (Toile v2 ticket 11: the coordinates of a print). It needs
    /// `uvs`.
    pub uvs1: Option<Vec<[f32; 2]>>,
    /// Three per triangle, counterclockwise seen from the front.
    pub indices: Vec<u32>,
    pub material: usize,
}

/// Writes the meshes, each as one node of the one scene, as a `.glb`, with the images that the
/// materials' textures use. A mesh with no triangle is left out. Positions and normals must have
/// the same length, every index must be below it, and `material` and a texture's `image` must be
/// valid indices (else this panics: the caller builds them).
pub fn write_scene(
    meshes: &[SceneMesh],
    materials: &[Material],
    images: &[SceneImage],
    info: AssetInfo<'_>,
) -> Vec<u8> {
    let mut bin = Vec::new();
    let mut views: Vec<String> = Vec::new();
    let mut accessors: Vec<String> = Vec::new();
    let mut nodes: Vec<String> = Vec::new();
    let mut json_meshes: Vec<String> = Vec::new();

    let mut add = |bytes: &[u8], target: u32, accessor: &dyn Fn(usize) -> String| {
        let offset = bin.len();
        bin.extend_from_slice(bytes);
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }
        views.push(format!(
            r#"{{"buffer":0,"byteOffset":{offset},"byteLength":{},"target":{target}}}"#,
            bytes.len()
        ));
        accessors.push(accessor(views.len() - 1));
        accessors.len() - 1
    };
    const ARRAY_BUFFER: u32 = 34962;
    const ELEMENT_ARRAY_BUFFER: u32 = 34963;

    for mesh in meshes.iter().filter(|m| !m.indices.is_empty()) {
        assert_eq!(mesh.positions.len(), mesh.normals.len());
        assert!(mesh.material < materials.len());
        let count = mesh.positions.len();
        let (min, max) = bounds3(&mesh.positions);
        let (nmin, nmax) = bounds3(&mesh.normals);
        let vec3 =
            |v: [f32; 3]| format!("[{},{},{}]", json_f32(v[0]), json_f32(v[1]), json_f32(v[2]));
        let bytes3 = |values: &[[f32; 3]]| -> Vec<u8> {
            values
                .iter()
                .flatten()
                .flat_map(|v| v.to_le_bytes())
                .collect()
        };
        let position = add(&bytes3(&mesh.positions), ARRAY_BUFFER, &|view| {
            format!(
                r#"{{"bufferView":{view},"componentType":5126,"count":{count},"type":"VEC3","min":{},"max":{}}}"#,
                vec3(min),
                vec3(max)
            )
        });
        let normal = add(&bytes3(&mesh.normals), ARRAY_BUFFER, &|view| {
            format!(
                r#"{{"bufferView":{view},"componentType":5126,"count":{count},"type":"VEC3","min":{},"max":{}}}"#,
                vec3(nmin),
                vec3(nmax)
            )
        });
        let uv = mesh.uvs.as_ref().map(|uvs| {
            assert_eq!(uvs.len(), count);
            let bytes: Vec<u8> = uvs.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
            add(&bytes, ARRAY_BUFFER, &|view| {
                format!(
                    r#"{{"bufferView":{view},"componentType":5126,"count":{count},"type":"VEC2"}}"#
                )
            })
        });
        let uv1 = mesh.uvs1.as_ref().map(|uvs| {
            assert_eq!(uvs.len(), count);
            assert!(mesh.uvs.is_some(), "TEXCOORD_1 needs TEXCOORD_0");
            let bytes: Vec<u8> = uvs.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
            add(&bytes, ARRAY_BUFFER, &|view| {
                format!(
                    r#"{{"bufferView":{view},"componentType":5126,"count":{count},"type":"VEC2"}}"#
                )
            })
        });
        let index_bytes: Vec<u8> = mesh.indices.iter().flat_map(|i| i.to_le_bytes()).collect();
        let indices = add(&index_bytes, ELEMENT_ARRAY_BUFFER, &|view| {
            format!(
                r#"{{"bufferView":{view},"componentType":5125,"count":{},"type":"SCALAR"}}"#,
                mesh.indices.len()
            )
        });
        let texcoord = uv.map_or(String::new(), |uv| format!(r#","TEXCOORD_0":{uv}"#))
            + &uv1.map_or(String::new(), |uv| format!(r#","TEXCOORD_1":{uv}"#));
        json_meshes.push(format!(
            r#"{{"name":{},"primitives":[{{"attributes":{{"POSITION":{position},"NORMAL":{normal}{texcoord}}},"indices":{indices},"material":{},"mode":4}}]}}"#,
            json_string(&mesh.name),
            mesh.material
        ));
        nodes.push(format!(
            r#"{{"name":{},"mesh":{}}}"#,
            json_string(&mesh.name),
            json_meshes.len() - 1
        ));
    }

    // The images (a buffer view each, no target), and a texture for each pair of an image and a
    // sampler (0: repeat, 1: clamp) that a material uses.
    let mut json_images = Vec::new();
    for image in images {
        let offset = bin.len();
        bin.extend_from_slice(&image.bytes);
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }
        views.push(format!(
            r#"{{"buffer":0,"byteOffset":{offset},"byteLength":{}}}"#,
            image.bytes.len()
        ));
        json_images.push(format!(
            r#"{{"name":{},"bufferView":{},"mimeType":{}}}"#,
            json_string(&image.name),
            views.len() - 1,
            json_string(image.mime)
        ));
    }
    let mut textures: Vec<(usize, usize)> = Vec::new();
    let json_materials: Vec<String> = materials
        .iter()
        .map(|m| {
            let texture = m.texture.map_or(String::new(), |t| {
                assert!(t.image < images.len());
                let key = (t.image, usize::from(!t.repeat));
                let index = textures.iter().position(|&k| k == key).unwrap_or_else(|| {
                    textures.push(key);
                    textures.len() - 1
                });
                format!(
                    r#","baseColorTexture":{{"index":{index},"texCoord":{}}}"#,
                    t.tex_coord
                )
            });
            format!(
                r#"{{"name":{},"doubleSided":{},{}"pbrMetallicRoughness":{{"baseColorFactor":[{},{},{},{}]{texture},"metallicFactor":0,"roughnessFactor":{}}}}}"#,
                json_string(&m.name),
                m.double_sided,
                match m.cutoff {
                    Some(cutoff) => format!(
                        r#""alphaMode":"MASK","alphaCutoff":{},"#,
                        json_f32(cutoff)
                    ),
                    None if m.blend => r#""alphaMode":"BLEND","#.into(),
                    None => String::new(),
                },
                json_f32(m.base_color[0]),
                json_f32(m.base_color[1]),
                json_f32(m.base_color[2]),
                json_f32(m.base_color[3]),
                json_f32(m.roughness)
            )
        })
        .collect();
    // glTF arrays have one item or more: the image arrays only when there are textures.
    let image_arrays = if textures.is_empty() {
        String::new()
    } else {
        let json_textures: Vec<String> = textures
            .iter()
            .map(|&(source, sampler)| format!(r#"{{"sampler":{sampler},"source":{source}}}"#))
            .collect();
        format!(
            r#""images":[{}],"textures":[{}],"samplers":[{{"magFilter":9729,"minFilter":9987,"wrapS":10497,"wrapT":10497}},{{"magFilter":9729,"minFilter":9987,"wrapS":33071,"wrapT":33071}}],"#,
            json_images.join(","),
            json_textures.join(",")
        )
    };
    let scene_nodes: Vec<String> = (0..nodes.len()).map(|i| i.to_string()).collect();
    let json = format!(
        concat!(
            r#"{{"asset":{{"version":"2.0","generator":{generator},"copyright":{copyright}}},"#,
            r#""scene":0,"scenes":[{{"nodes":[{scene_nodes}]}}],"nodes":[{nodes}],"#,
            r#""meshes":[{meshes}],"materials":[{materials}],{image_arrays}"accessors":[{accessors}],"#,
            r#""bufferViews":[{views}],"buffers":[{{"byteLength":{bin_length}}}]}}"#
        ),
        generator = json_string(info.generator),
        copyright = json_string(info.copyright),
        scene_nodes = scene_nodes.join(","),
        nodes = nodes.join(","),
        meshes = json_meshes.join(","),
        materials = json_materials.join(","),
        image_arrays = image_arrays,
        accessors = accessors.join(","),
        views = views.join(","),
        bin_length = bin.len(),
    );
    container(json.as_bytes(), &bin)
}

fn bounds3(values: &[[f32; 3]]) -> ([f32; 3], [f32; 3]) {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for v in values {
        for k in 0..3 {
            min[k] = min[k].min(v[k]);
            max[k] = max[k].max(v[k]);
        }
    }
    if values.is_empty() {
        ([0.0; 3], [0.0; 3])
    } else {
        (min, max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fold_has_a_normal_for_each_side() {
        // Two triangles at a right angle on the edge 0-1.
        let positions = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
        ];
        let indices = [0, 1, 2, 1, 0, 3];
        let smooth = split_normals(&positions, &indices, &[]);
        assert!(smooth.copies.is_empty());
        assert_eq!(smooth.indices, indices);
        assert_eq!(smooth.normals, smooth_normals(&positions, &indices));
        let split = split_normals(&positions, &indices, &[[1, 0]]);
        assert_eq!(split.copies, [0, 1]);
        // The second triangle takes the copies; the first keeps the vertices.
        assert_eq!(split.indices, [0, 1, 2, 5, 4, 3]);
        let [up, side] = [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0]];
        assert_eq!(split.normals, [up, up, up, side, side, side]);
    }
}
