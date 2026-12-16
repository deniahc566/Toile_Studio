//! glTF binary (`.glb`) in and out, without the `gltf` crate (it adds about 500 KB to the
//! WebAssembly module; this reader adds a few KB). Tests check it against the `gltf` crate.
//!
//! [`read`] takes every triangle primitive of the default scene, with its node transforms, into
//! one [`Mesh`] in scene space (metres, y up). It reads core glTF 2.0 meshes as other tools write
//! them: float positions and normals with any byte stride, u8/u16/u32 indices or none, node
//! matrices or translation/rotation/scale. Missing normals are computed (smooth). Materials, UVs,
//! skins and animations are ignored. Files that need an extension (Draco, quantization) and
//! sparse accessors are errors with a clear message.
//!
//! [`write`] writes one mesh as one node: POSITION and NORMAL (f32), indices (u16 when they fit,
//! else u32). The mannequin generator uses it; the garment export (ticket 20) can grow from it.

use std::fmt;

use glam::{Mat3, Mat4, Quat, Vec3};

use crate::json::{self, Value};
use crate::{Bounds, Mesh};

/// Why a `.glb` cannot be read.
#[derive(Debug, Clone, PartialEq)]
pub enum ReadError {
    /// Not a glTF 2.0 binary file, or its JSON is not valid.
    Format(String),
    /// The file needs glTF extensions that Toile does not read.
    Extensions(Vec<String>),
    /// External buffers (a `.gltf` with `.bin` files, or data URIs) are not supported: the file
    /// must be a `.glb` with one embedded buffer.
    ExternalBuffer,
    /// The file has no triangles.
    NoTriangles,
    /// A mesh's data is not usable (wrong types, out of range).
    BadMesh(String),
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReadError::Format(error) => {
                write!(f, "The file is not a glTF 2.0 binary file: {error}")
            }
            ReadError::Extensions(names) => write!(
                f,
                "The file needs glTF extensions that Toile cannot read: {}.",
                names.join(", ")
            ),
            ReadError::ExternalBuffer => {
                f.write_str("The file uses external buffers. Use a .glb file with embedded data.")
            }
            ReadError::NoTriangles => f.write_str("The file has no triangles."),
            ReadError::BadMesh(message) => write!(f, "A mesh in the file is not valid: {message}"),
        }
    }
}

impl std::error::Error for ReadError {}

const MAGIC: &[u8; 4] = b"glTF";
const CHUNK_JSON: u32 = 0x4E4F_534A;
const CHUNK_BIN: u32 = 0x004E_4942;
const FLOAT: usize = 5126;

fn bad(message: impl Into<String>) -> ReadError {
    ReadError::BadMesh(message.into())
}

/// The JSON and the BIN chunk of a `.glb`.
fn chunks(bytes: &[u8]) -> Result<(&[u8], &[u8]), ReadError> {
    let format = |m: &str| ReadError::Format(m.to_owned());
    let u32_at = |at: usize| -> Option<u32> {
        Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
    };
    if bytes.get(..4) != Some(MAGIC) {
        return Err(format("no glTF header"));
    }
    if u32_at(4) != Some(2) {
        return Err(format("not version 2"));
    }
    let length = u32_at(8).ok_or_else(|| format("short header"))? as usize;
    let bytes = bytes
        .get(..length)
        .ok_or_else(|| format("the file is shorter than its header says"))?;
    let (mut json, mut bin) = (None, &[][..]);
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let size = u32_at(at).unwrap_or(0) as usize;
        let kind = u32_at(at + 4).unwrap_or(0);
        let data = bytes
            .get(at + 8..at + 8 + size)
            .ok_or_else(|| format("a chunk is cut off"))?;
        match kind {
            CHUNK_JSON if json.is_none() => json = Some(data),
            CHUNK_BIN if bin.is_empty() => bin = data,
            _ => {} // unknown chunks are skipped (glTF 2.0 rule)
        }
        at += 8 + size.next_multiple_of(4);
    }
    Ok((json.ok_or_else(|| format("no JSON chunk"))?, bin))
}

/// Reads all triangles of the default scene (or the first scene) of a `.glb`.
pub fn read(bytes: &[u8]) -> Result<Mesh, ReadError> {
    let (json_bytes, bin) = chunks(bytes)?;
    let text = std::str::from_utf8(json_bytes)
        .map_err(|_| ReadError::Format("the JSON is not UTF-8".into()))?;
    let root = json::parse(text).map_err(ReadError::Format)?;
    let version = root
        .get("asset")
        .and_then(|a| a.get("version"))
        .and_then(Value::as_str);
    if !version.is_some_and(|v| v.starts_with("2.")) {
        return Err(ReadError::Format("not glTF 2.0".into()));
    }
    let required: Vec<String> = root
        .get("extensionsRequired")
        .map(Value::items)
        .unwrap_or_default()
        .iter()
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect();
    if !required.is_empty() {
        return Err(ReadError::Extensions(required));
    }
    let list = |key: &str| root.get(key).map(Value::items).unwrap_or_default();
    if list("buffers").iter().any(|b| b.get("uri").is_some()) {
        return Err(ReadError::ExternalBuffer);
    }
    let document = Document {
        accessors: list("accessors"),
        views: list("bufferViews"),
        meshes: list("meshes"),
        nodes: list("nodes"),
        bin,
    };

    // The roots: the default scene's nodes, or else every node that is no node's child.
    let scenes = list("scenes");
    let scene = root
        .get("scene")
        .and_then(Value::as_index)
        .or((!scenes.is_empty()).then_some(0));
    let roots: Vec<usize> = match scene {
        Some(index) => scenes
            .get(index)
            .ok_or_else(|| bad("no such scene"))?
            .get("nodes")
            .map(Value::items)
            .unwrap_or_default()
            .iter()
            .filter_map(Value::as_index)
            .collect(),
        None => {
            let children: Vec<usize> = document
                .nodes
                .iter()
                .flat_map(|n| n.get("children").map(Value::items).unwrap_or_default())
                .filter_map(Value::as_index)
                .collect();
            (0..document.nodes.len())
                .filter(|i| !children.contains(i))
                .collect()
        }
    };

    let mut mesh = Mesh::default();
    let mut stack: Vec<(usize, Mat4, usize)> =
        roots.into_iter().map(|n| (n, Mat4::IDENTITY, 0)).collect();
    while let Some((index, parent, depth)) = stack.pop() {
        // glTF node trees have no cycles; a bad file must not loop forever.
        if depth > 64 {
            return Err(bad("the node tree is too deep"));
        }
        let node = document
            .nodes
            .get(index)
            .ok_or_else(|| bad("no such node"))?;
        let world = parent * node_transform(node)?;
        for child in node.get("children").map(Value::items).unwrap_or_default() {
            let child = child.as_index().ok_or_else(|| bad("bad child index"))?;
            stack.push((child, world, depth + 1));
        }
        let Some(mesh_index) = node.get("mesh").and_then(Value::as_index) else {
            continue;
        };
        let node_mesh = document
            .meshes
            .get(mesh_index)
            .ok_or_else(|| bad("no such mesh"))?;
        for primitive in node_mesh
            .get("primitives")
            .map(Value::items)
            .unwrap_or_default()
        {
            let mode = primitive.get("mode").and_then(Value::as_index).unwrap_or(4);
            if mode == 4 {
                document.add_primitive(&mut mesh, primitive, world)?;
            }
        }
    }
    if mesh.indices.is_empty() {
        return Err(ReadError::NoTriangles);
    }
    mesh.validate().map_err(ReadError::BadMesh)?;
    Ok(mesh)
}

/// A node's local transform: `matrix`, or translation × rotation × scale.
fn node_transform(node: &Value) -> Result<Mat4, ReadError> {
    let numbers = |key: &str, count: usize| -> Result<Option<Vec<f32>>, ReadError> {
        let Some(value) = node.get(key) else {
            return Ok(None);
        };
        let numbers: Vec<f32> = value
            .items()
            .iter()
            .filter_map(Value::as_f64)
            .map(|v| v as f32)
            .collect();
        if numbers.len() != count || !numbers.iter().all(|v| v.is_finite()) {
            return Err(bad(format!("bad node {key}")));
        }
        Ok(Some(numbers))
    };
    if let Some(m) = numbers("matrix", 16)? {
        return Ok(Mat4::from_cols_slice(&m));
    }
    let translation = numbers("translation", 3)?.map_or(Vec3::ZERO, |t| Vec3::from_slice(&t));
    let rotation =
        numbers("rotation", 4)?.map_or(Quat::IDENTITY, |r| Quat::from_slice(&r).normalize());
    let scale = numbers("scale", 3)?.map_or(Vec3::ONE, |s| Vec3::from_slice(&s));
    Ok(Mat4::from_scale_rotation_translation(
        scale,
        rotation,
        translation,
    ))
}

/// The checked bytes of an accessor's elements.
struct Elements<'a> {
    /// The data from the first element on, and the stride; `None` without a buffer view (all
    /// elements are zero).
    data: Option<(&'a [u8], usize)>,
    count: usize,
    /// Bytes per element.
    size: usize,
}

struct Document<'a> {
    accessors: &'a [Value],
    views: &'a [Value],
    meshes: &'a [Value],
    nodes: &'a [Value],
    bin: &'a [u8],
}

impl Document<'_> {
    /// The elements of accessor `index`, checked to be in the buffer, if its type is one of
    /// `types` (name, components) and its component type one of `components`.
    fn elements(
        &self,
        index: usize,
        types: &[(&str, usize)],
        components: &[usize],
    ) -> Result<Elements<'_>, ReadError> {
        let accessor = self
            .accessors
            .get(index)
            .ok_or_else(|| bad("no such accessor"))?;
        if accessor.get("sparse").is_some() {
            return Err(bad("sparse accessors are not supported"));
        }
        let count = accessor
            .get("count")
            .and_then(Value::as_index)
            .ok_or_else(|| bad("accessor without count"))?;
        let kind = accessor.get("type").and_then(Value::as_str).unwrap_or("");
        let component = accessor
            .get("componentType")
            .and_then(Value::as_index)
            .unwrap_or(0);
        let Some(&(_, width)) = types.iter().find(|(name, _)| *name == kind) else {
            return Err(bad(format!("accessor type {kind} is not supported here")));
        };
        if !components.contains(&component) {
            return Err(bad(format!(
                "component type {component} is not supported here"
            )));
        }
        let component_size = match component {
            5120 | 5121 => 1,
            5122 | 5123 => 2,
            _ => 4,
        };
        let size = width * component_size;
        let Some(view_index) = accessor.get("bufferView").and_then(Value::as_index) else {
            return Ok(Elements {
                data: None,
                count,
                size,
            });
        };
        let view = self
            .views
            .get(view_index)
            .ok_or_else(|| bad("no such buffer view"))?;
        if view.get("buffer").and_then(Value::as_index) != Some(0) {
            return Err(bad("buffer views must use the embedded buffer"));
        }
        let view_offset = view
            .get("byteOffset")
            .and_then(Value::as_index)
            .unwrap_or(0);
        let view_length = view
            .get("byteLength")
            .and_then(Value::as_index)
            .ok_or_else(|| bad("buffer view without length"))?;
        let stride = view
            .get("byteStride")
            .and_then(Value::as_index)
            .unwrap_or(size);
        let offset = accessor
            .get("byteOffset")
            .and_then(Value::as_index)
            .unwrap_or(0);
        let view_bytes = view_offset
            .checked_add(view_length)
            .and_then(|end| self.bin.get(view_offset..end))
            .ok_or_else(|| bad("a buffer view is outside the buffer"))?;
        if stride < size {
            return Err(bad("byte stride is smaller than the element"));
        }
        let needed = match count {
            0 => 0,
            n => (n - 1)
                .checked_mul(stride)
                .and_then(|v| v.checked_add(offset + size))
                .ok_or_else(|| bad("accessor too large"))?,
        };
        let data = view_bytes
            .get(offset..)
            .filter(|_| needed <= view_bytes.len())
            .ok_or_else(|| bad("an accessor is outside its buffer view"))?;
        Ok(Elements {
            data: Some((data, stride)),
            count,
            size,
        })
    }

    fn vec3s(&self, index: usize) -> Result<Vec<[f32; 3]>, ReadError> {
        let Elements { data, count, .. } = self.elements(index, &[("VEC3", 3)], &[FLOAT])?;
        let Some((data, stride)) = data else {
            return Ok(vec![[0.0; 3]; count]);
        };
        let float = |at: usize| f32::from_le_bytes(data[at..at + 4].try_into().expect("4 bytes"));
        Ok((0..count)
            .map(|i| {
                let at = i * stride;
                [float(at), float(at + 4), float(at + 8)]
            })
            .collect())
    }

    fn indices(&self, index: usize) -> Result<Vec<u32>, ReadError> {
        let Elements { data, count, size } =
            self.elements(index, &[("SCALAR", 1)], &[5121, 5123, 5125])?;
        let Some((data, stride)) = data else {
            return Ok(vec![0; count]);
        };
        Ok((0..count)
            .map(|i| {
                let at = i * stride;
                match size {
                    1 => u32::from(data[at]),
                    2 => u32::from(u16::from_le_bytes([data[at], data[at + 1]])),
                    _ => u32::from_le_bytes(data[at..at + 4].try_into().expect("4 bytes")),
                }
            })
            .collect())
    }

    fn add_primitive(
        &self,
        mesh: &mut Mesh,
        primitive: &Value,
        world: Mat4,
    ) -> Result<(), ReadError> {
        let attributes = primitive.get("attributes");
        let attribute = |name: &str| {
            attributes
                .and_then(|a| a.get(name))
                .and_then(Value::as_index)
        };
        let positions = self.vec3s(attribute("POSITION").ok_or_else(|| bad("no POSITION"))?)?;
        let count = positions.len();
        let indices = match primitive.get("indices").and_then(Value::as_index) {
            Some(index) => self.indices(index)?,
            None => (0..count as u32).collect(),
        };
        if indices.iter().any(|&i| i as usize >= count) {
            return Err(bad("an index is out of range"));
        }
        let normals = attribute("NORMAL")
            .map(|index| self.vec3s(index))
            .transpose()?;
        let base = mesh.positions.len();
        let first_index = mesh.indices.len();

        // A mirrored transform (negative determinant) turns the triangles inside out.
        let mirrored = world.determinant() < 0.0;
        let normal_matrix = Mat3::from_mat4(world).inverse().transpose();
        mesh.positions.extend(
            positions
                .iter()
                .map(|p| world.transform_point3(Vec3::from_array(*p)).to_array()),
        );
        let offset = |i: u32| i + base as u32;
        for triangle in indices.chunks_exact(3) {
            let [a, b, c] = [triangle[0], triangle[1], triangle[2]].map(offset);
            mesh.indices
                .extend(if mirrored { [a, c, b] } else { [a, b, c] });
        }
        match normals {
            Some(normals) if normals.len() == count => {
                mesh.normals.extend(normals.iter().map(|n| {
                    (normal_matrix * Vec3::from_array(*n))
                        .try_normalize()
                        .unwrap_or(Vec3::Y)
                        .to_array()
                }))
            }
            _ => {
                // Smooth normals for this primitive only.
                let mut part = Mesh {
                    positions: mesh.positions[base..].to_vec(),
                    normals: Vec::new(),
                    indices: mesh.indices[first_index..]
                        .iter()
                        .map(|i| i - base as u32)
                        .collect(),
                };
                part.compute_normals();
                mesh.normals.extend(part.normals);
            }
        }
        Ok(())
    }
}

/// Information about the file for the `asset` object.
#[derive(Debug, Clone, Copy)]
pub struct AssetInfo<'a> {
    pub generator: &'a str,
    pub copyright: &'a str,
    /// The name of the node and the mesh.
    pub name: &'a str,
}

/// Writes `mesh` as a `.glb`: one scene, one node, one mesh with one triangle primitive.
pub fn write(mesh: &Mesh, info: AssetInfo<'_>) -> Vec<u8> {
    let bounds = mesh.bounds().unwrap_or(Bounds {
        min: Vec3::ZERO,
        max: Vec3::ZERO,
    });
    let normal_bounds = Mesh {
        positions: mesh.normals.clone(),
        ..Mesh::default()
    }
    .bounds()
    .unwrap_or(bounds);
    let short = mesh.positions.len() <= usize::from(u16::MAX);

    let mut bin = Vec::new();
    let mut views = Vec::new();
    let mut add_view = |bytes: &[u8], target: u32| {
        let offset = bin.len();
        bin.extend_from_slice(bytes);
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }
        views.push(format!(
            r#"{{"buffer":0,"byteOffset":{offset},"byteLength":{},"target":{target}}}"#,
            bytes.len()
        ));
    };
    const ARRAY_BUFFER: u32 = 34962;
    const ELEMENT_ARRAY_BUFFER: u32 = 34963;
    let floats = |values: &[[f32; 3]]| -> Vec<u8> {
        values
            .iter()
            .flatten()
            .flat_map(|v| v.to_le_bytes())
            .collect()
    };
    add_view(&floats(&mesh.positions), ARRAY_BUFFER);
    add_view(&floats(&mesh.normals), ARRAY_BUFFER);
    let index_bytes: Vec<u8> = if short {
        mesh.indices
            .iter()
            .flat_map(|&i| (i as u16).to_le_bytes())
            .collect()
    } else {
        mesh.indices.iter().flat_map(|i| i.to_le_bytes()).collect()
    };
    add_view(&index_bytes, ELEMENT_ARRAY_BUFFER);

    let vec3 = |v: Vec3| format!("[{},{},{}]", json_f32(v.x), json_f32(v.y), json_f32(v.z));
    let vertices = mesh.positions.len();
    let json = format!(
        concat!(
            r#"{{"asset":{{"version":"2.0","generator":{generator},"copyright":{copyright}}},"#,
            r#""scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{{"name":{name},"mesh":0}}],"#,
            r#""meshes":[{{"name":{name},"primitives":[{{"attributes":{{"POSITION":0,"NORMAL":1}},"indices":2,"mode":4}}]}}],"#,
            r#""accessors":["#,
            r#"{{"bufferView":0,"componentType":5126,"count":{vertices},"type":"VEC3","min":{pmin},"max":{pmax}}},"#,
            r#"{{"bufferView":1,"componentType":5126,"count":{vertices},"type":"VEC3","min":{nmin},"max":{nmax}}},"#,
            r#"{{"bufferView":2,"componentType":{index_type},"count":{indices},"type":"SCALAR"}}],"#,
            r#""bufferViews":[{views}],"buffers":[{{"byteLength":{bin_length}}}]}}"#
        ),
        generator = json_string(info.generator),
        copyright = json_string(info.copyright),
        name = json_string(info.name),
        vertices = vertices,
        pmin = vec3(bounds.min),
        pmax = vec3(bounds.max),
        nmin = vec3(normal_bounds.min),
        nmax = vec3(normal_bounds.max),
        index_type = if short { 5123 } else { 5125 },
        indices = mesh.indices.len(),
        views = views.join(","),
        bin_length = bin.len(),
    );

    container(json.as_bytes(), &bin)
}

/// The GLB container: header, JSON chunk (padded with spaces), BIN chunk (padded with zeros).
pub(crate) fn container(json: &[u8], bin: &[u8]) -> Vec<u8> {
    let json_length = json.len().next_multiple_of(4);
    let bin_length = bin.len().next_multiple_of(4);
    let total = 12 + 8 + json_length + if bin.is_empty() { 0 } else { 8 + bin_length };
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(json_length as u32).to_le_bytes());
    out.extend_from_slice(&CHUNK_JSON.to_le_bytes());
    out.extend_from_slice(json);
    out.resize(20 + json_length, b' ');
    if !bin.is_empty() {
        out.extend_from_slice(&(bin_length as u32).to_le_bytes());
        out.extend_from_slice(&CHUNK_BIN.to_le_bytes());
        out.extend_from_slice(bin);
        out.resize(total, 0);
    }
    out
}

/// The shortest text that reads back as the same f32 (Rust's `Display` gives it).
pub(crate) fn json_f32(v: f32) -> String {
    if v.is_finite() {
        format!("{v}")
    } else {
        "0".into()
    }
}

pub(crate) fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const INFO: AssetInfo<'static> = AssetInfo {
        generator: "test",
        copyright: "none \"quoted\"",
        name: "quad",
    };

    fn quad() -> Mesh {
        let mut mesh = Mesh {
            positions: vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
            ],
            normals: vec![],
            indices: vec![0, 1, 2, 0, 2, 3],
        };
        mesh.compute_normals();
        mesh
    }

    /// The same reading with the `gltf` crate: the reference for this reader.
    fn read_with_gltf_crate(bytes: &[u8]) -> Mesh {
        // Without validation: the varied file has no accessor min and max.
        let gltf = gltf::Gltf::from_slice_without_validation(bytes).unwrap();
        let blob = gltf.blob.as_deref();
        let mut mesh = Mesh::default();
        let scene = gltf
            .default_scene()
            .or_else(|| gltf.scenes().next())
            .unwrap();
        let mut stack: Vec<_> = scene.nodes().map(|n| (n, Mat4::IDENTITY)).collect();
        while let Some((node, parent)) = stack.pop() {
            let world = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
            stack.extend(node.children().map(|child| (child, world)));
            for primitive in node.mesh().iter().flat_map(|m| m.primitives()) {
                if primitive.mode() != gltf::mesh::Mode::Triangles {
                    continue;
                }
                let reader = primitive.reader(|_| blob);
                let base = mesh.positions.len() as u32;
                let positions: Vec<[f32; 3]> = reader.read_positions().unwrap().collect();
                let count = positions.len() as u32;
                mesh.positions.extend(
                    positions
                        .iter()
                        .map(|p| world.transform_point3(Vec3::from_array(*p)).to_array()),
                );
                let indices: Vec<u32> = match reader.read_indices() {
                    Some(i) => i.into_u32().collect(),
                    None => (0..count).collect(),
                };
                let mirrored = world.determinant() < 0.0;
                for t in indices.chunks_exact(3) {
                    let [a, b, c] = [t[0] + base, t[1] + base, t[2] + base];
                    mesh.indices
                        .extend(if mirrored { [a, c, b] } else { [a, b, c] });
                }
                let normal_matrix = Mat3::from_mat4(world).inverse().transpose();
                match reader.read_normals() {
                    Some(normals) => mesh.normals.extend(
                        normals
                            .map(|n| (normal_matrix * Vec3::from_array(n)).normalize().to_array()),
                    ),
                    None => {
                        let first = mesh.indices.len() - indices.len() / 3 * 3;
                        let mut part = Mesh {
                            positions: mesh.positions[base as usize..].to_vec(),
                            normals: vec![],
                            indices: mesh.indices[first..].iter().map(|i| i - base).collect(),
                        };
                        part.compute_normals();
                        mesh.normals.extend(part.normals);
                    }
                }
            }
        }
        mesh
    }

    fn assert_close(a: &Mesh, b: &Mesh) {
        assert_eq!(a.indices, b.indices);
        assert_eq!(a.positions.len(), b.positions.len());
        for (x, y) in a
            .positions
            .iter()
            .zip(&b.positions)
            .chain(a.normals.iter().zip(&b.normals))
        {
            assert!(
                (Vec3::from_array(*x) - Vec3::from_array(*y))
                    .abs()
                    .max_element()
                    < 1e-6,
                "{x:?} {y:?}"
            );
        }
    }

    /// A file as other tools write it: interleaved position + normal (stride 24), u8 indices,
    /// a node tree with a matrix and translation/rotation/scale, a second primitive without
    /// normals and without indices, and a line primitive (skipped).
    fn varied_file() -> Vec<u8> {
        let mut bin = Vec::new();
        let vertices: [[f32; 6]; 4] = [
            [0.0, 0.0, 0.0, 0.0, 0.0, 1.0],
            [1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
            [1.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            [0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        ];
        bin.extend(vertices.iter().flatten().flat_map(|v| v.to_le_bytes())); // 96 bytes
        bin.extend([0u8, 1, 2, 0, 2, 3, 0, 0]); // 6 u8 indices + padding: 104
        let triangle: [[f32; 3]; 3] = [[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]];
        bin.extend(triangle.iter().flatten().flat_map(|v| v.to_le_bytes())); // 36 bytes: 140
        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},"scene":0,
            "scenes":[{{"nodes":[0]}}],
            "nodes":[
              {{"children":[1,2],"matrix":[2,0,0,0, 0,2,0,0, 0,0,2,0, 0.5,0,0,1]}},
              {{"mesh":0,"rotation":[0,0.7071068,0,0.7071068],"translation":[0,1,0]}},
              {{"mesh":1,"scale":[1,1,-1]}}
            ],
            "meshes":[
              {{"primitives":[{{"attributes":{{"POSITION":0,"NORMAL":1}},"indices":2}},
                              {{"attributes":{{"POSITION":0}},"mode":1}}]}},
              {{"primitives":[{{"attributes":{{"POSITION":3}}}}]}}
            ],
            "accessors":[
              {{"bufferView":0,"componentType":5126,"count":4,"type":"VEC3"}},
              {{"bufferView":0,"byteOffset":12,"componentType":5126,"count":4,"type":"VEC3"}},
              {{"bufferView":1,"componentType":5121,"count":6,"type":"SCALAR"}},
              {{"bufferView":2,"componentType":5126,"count":3,"type":"VEC3"}}
            ],
            "bufferViews":[
              {{"buffer":0,"byteLength":96,"byteStride":24}},
              {{"buffer":0,"byteOffset":96,"byteLength":6}},
              {{"buffer":0,"byteOffset":104,"byteLength":36}}
            ],
            "buffers":[{{"byteLength":{}}}]}}"#,
            bin.len()
        );
        container(json.as_bytes(), &bin)
    }

    #[test]
    fn a_written_mesh_reads_back_the_same() {
        let mesh = quad();
        let bytes = write(&mesh, INFO);
        assert_eq!(&bytes[..4], b"glTF");
        assert_eq!(bytes.len() % 4, 0);
        assert_eq!(read(&bytes).unwrap(), mesh);
        // The gltf crate validates the file and reads the same mesh and asset information.
        let gltf = gltf::Gltf::from_slice(&bytes).unwrap();
        assert_eq!(
            gltf.document.as_json().asset.copyright.as_deref(),
            Some(INFO.copyright)
        );
        assert_close(&read_with_gltf_crate(&bytes), &mesh);
    }

    #[test]
    fn reads_what_other_tools_write_like_the_gltf_crate() {
        let bytes = varied_file();
        let mesh = read(&bytes).unwrap();
        let reference = read_with_gltf_crate(&bytes);
        // The nodes are visited in another order: compare as sets of triangles.
        let triangles = |m: &Mesh| {
            let mut list: Vec<String> = m
                .indices
                .chunks_exact(3)
                .map(|t| {
                    let corner = |i: u32| {
                        let (p, n) = (m.positions[i as usize], m.normals[i as usize]);
                        format!(
                            "{:.4},{:.4},{:.4}/{:.3},{:.3},{:.3}",
                            p[0], p[1], p[2], n[0], n[1], n[2]
                        )
                    };
                    format!("{} {} {}", corner(t[0]), corner(t[1]), corner(t[2]))
                })
                .collect();
            list.sort();
            list
        };
        assert_eq!(mesh.triangle_count(), 3);
        assert_eq!(triangles(&mesh), triangles(&reference));
        // The rotated quad: x became -z, then the parent doubled and moved it.
        assert!(
            mesh.positions
                .iter()
                .any(|p| Vec3::from_array(*p).abs_diff_eq(Vec3::new(0.5, 2.0, -2.0), 1e-5))
        );
    }

    #[test]
    fn node_transforms_apply_to_positions_and_normals() {
        // The node with a scale of 0.01 (centimetres) and a mirror on x.
        let bytes = write(&quad(), INFO);
        let (json, bin) = chunks(&bytes).unwrap();
        let json = std::str::from_utf8(json)
            .unwrap()
            .replace(r#""mesh":0}"#, r#""mesh":0,"scale":[-0.01,0.01,0.01]}"#);
        let bytes = container(json.as_bytes(), bin);
        let mesh = read(&bytes).unwrap();
        assert_eq!(mesh.positions[2], [-0.01, 0.01, 0.0]);
        // Mirrored: the winding flips, so the triangles still face their normals.
        assert_eq!(mesh.indices, vec![0, 2, 1, 0, 3, 2]);
        assert_eq!(mesh.normals[0], [0.0, 0.0, 1.0]);
        assert_close(&mesh, &read_with_gltf_crate(&bytes));
    }

    #[test]
    fn bad_files_are_errors() {
        assert!(matches!(read(b"not a glb"), Err(ReadError::Format(_))));
        assert!(read(&write(&Mesh::default(), INFO)).is_err());
        let bytes = write(&quad(), INFO);
        // Cut off.
        assert!(matches!(
            read(&bytes[..bytes.len() - 8]),
            Err(ReadError::Format(_))
        ));
        let (json, bin) = chunks(&bytes).unwrap();
        let json = std::str::from_utf8(json).unwrap();
        let edit =
            |from: &str, to: &str| read(&container(json.replacen(from, to, 1).as_bytes(), bin));
        assert_eq!(
            edit(
                r#""scene":0"#,
                r#""extensionsRequired":["KHR_draco_mesh_compression"],"scene":0"#
            ),
            Err(ReadError::Extensions(vec![
                "KHR_draco_mesh_compression".into()
            ]))
        );
        assert_eq!(
            edit(r#"{"byteLength""#, r#"{"uri":"a.bin","byteLength""#),
            Err(ReadError::ExternalBuffer)
        );
        assert!(matches!(
            edit(r#""count":4"#, r#""count":400"#),
            Err(ReadError::BadMesh(_))
        ));
        assert!(matches!(
            edit(r#""count":6"#, r#""count":6,"sparse":{}"#),
            Err(ReadError::BadMesh(_))
        ));
        assert!(matches!(
            edit(r#""componentType":5126"#, r#""componentType":5123"#),
            Err(ReadError::BadMesh(_))
        ));
        assert!(matches!(
            edit(r#""version":"2.0""#, r#""version":"1.0""#),
            Err(ReadError::Format(_))
        ));
        assert!(matches!(
            edit(r#""nodes":[0]"#, r#""nodes":[7]"#),
            Err(ReadError::BadMesh(_))
        ));
        assert_eq!(
            edit(r#""mode":4"#, r#""mode":0"#),
            Err(ReadError::NoTriangles)
        );
        // A node that is its own child does not loop forever.
        assert!(matches!(
            edit(r#""mesh":0}"#, r#""mesh":0,"children":[0]}"#),
            Err(ReadError::BadMesh(_))
        ));
    }
}
