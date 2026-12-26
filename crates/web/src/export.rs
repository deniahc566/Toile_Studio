//! Export the draped garment as a glTF binary (`.glb`, ticket 20): `ViewportCanvas.exportGlb`.
//!
//! The file (metres, y up, the avatar faces +z, like the 3D view):
//! - one mesh and one node per piece, named after the piece: POSITION, NORMAL (smooth, per piece,
//!   area-weighted), TEXCOORD_0 and indices. With a cloth the positions are the solver's current
//!   positions (read back from the GPU, or from the cloth worker without WebGPU: ticket 41), else
//!   the placed pieces (`placed_positions`). The two sides of a seam
//!   are different vertices (not welded), as in the simulation.
//! - UVs from the pattern: `u = p · weft`, `v = p · warp` of the piece's grainline, in metres
//!   (`toile_avatar::scene::grain_uv`; one UV unit is one metre of fabric). On the mirrored half
//!   of a folded piece (ticket 36) a point has the UV of its mirror image on the drawn half
//!   ([`pattern_uv`]): the fabric is mirrored there, as the cloth's warp in the simulation
//!   (`toile_sim::mirrored_grain`), and the two halves meet at the fold line.
//! - one material per piece: the fabric's color (sRGB `#rrggbb` as `baseColorFactor` in linear
//!   RGB; the default fabric uses its preset's color), double-sided, not metallic.
//! - with the avatar: one more mesh "Avatar", one-sided, no UVs, mid gray.
//! - v2 ticket 11: a piece with a print has TEXCOORD_1, the print's coordinates
//!   (`toile_render::look::print_map`), and its material has the print's image as
//!   `baseColorTexture` (texCoord 1, repeat) with a white factor; its roughness comes from the
//!   fabric's look. Each logo is one more mesh "<piece> logo <n>": the piece's triangles cut to
//!   the logo's rectangle, lifted 0.5 mm along the normal on both sides, with the logo's image
//!   (texCoord 0, clamped, `alphaMode` `BLEND`). The images are the project's files as they are
//!   (PNG or JPEG) in the binary chunk. A print's transparent parts are not transparent in the
//!   file (the material is opaque): only the 3D view shows the fabric under them.
//! - v2 ticket 17: buttons, zippers and topstitch are meshes of their own, per piece
//!   (`export_trims.rs`).
//!
//! A folded piece is its full shape (`Piece::geometry()`: the mesh is the full outline), so the
//! export has both halves, with the mirrored UVs on the mirrored half. The writer is in Rust
//! (`toile_avatar::scene`, about 250 lines) so the same code is tested natively and runs in the
//! page; no JavaScript library and no `gltf` crate.

use std::collections::HashMap;

use glam::Vec3;
use js_sys::{Promise, Uint8Array};
use toile_avatar::glb::AssetInfo;
use toile_avatar::person::Material as PersonPart;
use toile_avatar::person_mesh::PersonMesh;
use toile_avatar::scene::{
    Material, SceneImage, SceneMesh, TextureRef, split_normals, srgb_to_linear, write_scene,
};
use toile_engine::fabric::color_bytes;
use toile_engine::{DEFAULT_PRESET, Mirror, PieceId, preset};
use toile_render::PersonVertex;
use toile_render::TrimSource;
use toile_render::look::{FabricLook, Stitching, TextureMap};
use toile_render::trim::TrimRun;
use toile_sim::ClothSetup;
use wasm_bindgen::prelude::*;

use crate::ViewportCanvas;
use crate::trims::{PieceGeometry, batches as trim_batches};

/// The edges of `setup`'s fold lines that are in a piece, with the piece's vertex numbers
/// (`local`: the vertex of each of its slots).
pub(crate) fn local_creases(setup: &ClothSetup, local: &HashMap<u32, u32>) -> Vec<[u32; 2]> {
    setup
        .crease_edges()
        .filter_map(|[a, b]| Some([*local.get(&a)?, *local.get(&b)?]))
        .collect()
}

/// One piece to write: its first data, before the positions are known.
struct Part {
    id: PieceId,
    name: String,
    /// The fabric's name and sRGB color.
    fabric: String,
    color: [u8; 3],
    /// Pattern x, y (mm) per mesh vertex.
    pattern: Vec<[f32; 2]>,
    warp: [f64; 2],
    weft: [f64; 2],
    /// The fold line that mirrors its UV (`look::uv_mirror`), or `None`.
    mirror: Option<Mirror>,
    indices: Vec<u32>,
    /// The edges of the mesh that are fold lines in the cloth (v2 ticket 23).
    creases: Vec<[u32; 2]>,
    /// Where the positions come from.
    source: Source,
    /// The look of its fabric, its print and its logos (v2 ticket 11).
    look: FabricLook,
    print: Option<TextureMap>,
    logos: Vec<TextureMap>,
    /// Its trims (v2 ticket 17): buttons and zippers on its mesh, its topstitch, and whether its
    /// placement turns its other side out.
    runs: Vec<TrimRun>,
    stitching: Vec<Stitching>,
    flip: bool,
}

enum Source {
    /// The placed piece's positions (no cloth), metres.
    Placed(Vec<[f32; 3]>),
    /// The cloth's slot of each mesh vertex.
    Slots(Vec<u32>),
    /// The slot of each mesh vertex in the garment under the cloth (v2 ticket 34).
    Under(Vec<u32>),
}

#[wasm_bindgen]
impl ViewportCanvas {
    /// The draped garment as a `.glb` file (see `export.rs`): the cloth's current positions, or
    /// the placed pieces if there is no cloth; with `avatar` (the bytes of the avatar's `.glb`),
    /// the avatar too. With `person` (the files of its skin, its eyes-brows-lashes and its hair,
    /// each a PNG or a JPEG) and a person on the canvas, the person is in the file in place of
    /// the mannequin. `default_fabric` names the material of a piece without a fabric (the
    /// default preset's name in the language of the user, ticket 39). Rejects with an `Error` if
    /// no piece is placed and there is no avatar.
    #[wasm_bindgen(js_name = exportGlb, unchecked_return_type = "Promise<Uint8Array>")]
    pub fn export_glb(
        &self,
        avatar: Option<Vec<u8>>,
        default_fabric: String,
        person: Option<PersonFiles>,
    ) -> Result<Promise, JsError> {
        let avatar = avatar
            .map(|bytes| toile_avatar::glb::read(&bytes).map_err(|e| JsError::new(&e.to_string())))
            .transpose()?;
        let person = avatar
            .is_some()
            .then(|| self.person.clone().zip(person))
            .flatten();
        let mut parts = self.export_parts(&default_fabric);
        let images = self.export_images(&parts);
        if parts.is_empty() && avatar.is_none() {
            return Err(JsError::new("No piece is placed on the avatar."));
        }
        let read = self
            .sim
            .cloth
            .as_ref()
            .map(|cloth| cloth.read_positions(&self.gpu));
        // As drawn (v2 ticket 24).
        // The setup without its body: what draws the lifts.
        let setup = (self.sim.cloth.as_ref())
            .map(|cloth| crate::drapes::trimmed(cloth.setup()))
            .unwrap_or_default();
        let palette_avatar = self.palette.avatar;
        let under = self.sim.under.clone();
        Ok(wasm_bindgen_futures::future_to_promise(async move {
            let cloth: Vec<[f32; 3]> = match read {
                Some(read) => {
                    let bytes = read
                        .await
                        .map_err(|e| JsError::new(&format!("Cannot read the cloth: {e}")))?;
                    setup
                        .drawn(&toile_sim::gpu::vec3_positions(&bytes))
                        .into_iter()
                        .map(|p| p.to_array())
                        .collect()
                }
                None => Vec::new(),
            };
            // The garment under the cloth, drawn below it where the two meet.
            if let Some(under) = &under {
                let outer: Vec<Vec3> = cloth.iter().map(|&p| Vec3::from(p)).collect();
                let covered =
                    (outer.len() == setup.positions.len()).then(|| under.covered(&setup, &outer));
                let drawn = covered.as_ref().map_or(&under.positions, |c| &c.positions);
                for part in &mut parts {
                    let Source::Under(slots) = &part.source else {
                        continue;
                    };
                    let of = |&s: &u32| drawn[s as usize].to_array();
                    part.source = Source::Placed(slots.iter().map(of).collect());
                    // Without what nobody can see.
                    if let Some(covered) = &covered {
                        under.hide(part.id, covered, &mut part.indices);
                        // Nor the buttons and zippers there (v2 ticket 35).
                        if let Some((_, hidden)) = under.trim_mesh(part.id, Some(covered)) {
                            part.runs = std::mem::take(&mut part.runs)
                                .into_iter()
                                .flat_map(|run| crate::trims::uncovered(run, &hidden))
                                .collect();
                        }
                    }
                }
                // A piece that is hidden whole has no mesh to write.
                parts.retain(|part| !part.indices.is_empty());
            }
            let avatar = match person {
                Some((fitted, files)) => Some(Avatar::Person(fitted, files)),
                None => avatar.map(Avatar::Mannequin),
            };
            let glb = build_glb(parts, images, &cloth, avatar, palette_avatar)
                .map_err(|message| JsError::new(&message))?;
            Ok(Uint8Array::from(&glb[..]).into())
        }))
    }
}

impl ViewportCanvas {
    /// The pieces of the export: the pieces of the cloth, then the other placed pieces that have
    /// a mesh.
    fn export_parts(&self, default_fabric: &str) -> Vec<Part> {
        let engine = self.engine.borrow();
        let engine = engine.sized();
        let meshes = self.meshes.borrow();
        let setup = self.sim.cloth_setup();
        let under = self.sim.under.as_deref();
        let mut parts = Vec::new();
        // With the pieces of the garment under the cloth (v2 ticket 34).
        let worn_under =
            (under.iter().flat_map(|u| &u.setup.pieces)).filter_map(|p| engine.piece(p.piece));
        for piece in engine.pieces().chain(worn_under) {
            let id = piece.id();
            let below = under.and_then(|u| {
                let slots = u.setup.pieces.iter().find(|p| p.piece == id)?;
                Some((&u.setup, slots))
            });
            let in_cloth = setup.and_then(|s| s.pieces.iter().find(|p| p.piece == id));
            let mut creases = Vec::new();
            let in_cloth = setup.zip(in_cloth);
            let (source, pattern, indices) = if let Some((setup, slots)) = in_cloth.or(below) {
                let mut local = HashMap::new();
                for (vertex, &slot) in slots.slots.iter().enumerate() {
                    local.insert(slot, vertex as u32);
                }
                let range = slots.triangles.start as usize..slots.triangles.end as usize;
                let indices = setup.triangles[range]
                    .iter()
                    .flat_map(|t| [t.v[0], t.v[1], t.v[2]])
                    .map(|slot| local[&slot])
                    .collect();
                let pattern = slots
                    .slots
                    .iter()
                    .map(|&s| setup.pattern[s as usize])
                    .collect();
                creases = local_creases(setup, &local);
                let source = if below.is_some() {
                    Source::Under(slots.slots.clone())
                } else {
                    Source::Slots(slots.slots.clone())
                };
                (source, pattern, indices)
            } else {
                let Some((positions, mesh)) =
                    self.placed_positions_of(engine, piece, &meshes.cache)
                else {
                    continue;
                };
                (
                    Source::Placed(positions.iter().map(|v| v.to_array()).collect()),
                    mesh.positions
                        .iter()
                        .map(|p| [p.x as f32, p.y as f32])
                        .collect(),
                    mesh.triangles.iter().flatten().copied().collect(),
                )
            };
            let (fabric, color) = fabric_name_and_color(engine, id, default_fabric);
            let look = crate::look::piece_look(engine, piece);
            let print = crate::look::piece_print(engine, piece);
            let logos = crate::look::piece_logos(engine, piece);
            let grain = piece.grainline();
            parts.push(Part {
                id,
                name: piece.name().to_string(),
                fabric,
                color,
                pattern,
                warp: [grain.warp().x, grain.warp().y],
                weft: [grain.weft().x, grain.weft().y],
                mirror: crate::look::uv_mirror(piece),
                indices,
                creases,
                source,
                look,
                print,
                logos,
                runs: Vec::new(),
                stitching: crate::look::piece_stitches(engine, id),
                flip: piece.placement().is_some_and(|p| p.flip),
            });
        }
        // The buttons and zippers on the meshes of the parts.
        let geometry = parts
            .iter()
            .enumerate()
            .map(|(index, part)| {
                (
                    part.id,
                    PieceGeometry {
                        source: TrimSource::Piece(index),
                        pattern: part.pattern.clone(),
                        triangles: part
                            .indices
                            .chunks_exact(3)
                            .map(|t| [t[0], t[1], t[2]])
                            .collect(),
                        flip: part.flip,
                        covered: Vec::new(),
                    },
                )
            })
            .collect();
        for batch in trim_batches(engine, &geometry) {
            if let TrimSource::Piece(index) = batch.source {
                parts[index].runs = batch.runs;
            }
        }
        parts
    }

    /// The images that the parts' prints and logos show, by image ID.
    fn export_images(&self, parts: &[Part]) -> Vec<(u64, SceneImage)> {
        let engine = self.engine.borrow();
        let engine = engine.sized();
        let mut images: Vec<(u64, SceneImage)> = Vec::new();
        let used = parts
            .iter()
            .flat_map(|part| part.print.iter().chain(&part.logos))
            .map(|map| map.image);
        for id in used {
            if images.iter().any(|(i, _)| *i == id) {
                continue;
            }
            if let Some(image) = engine.image(toile_engine::ImageId(id)) {
                images.push((
                    id,
                    SceneImage {
                        name: image.name.clone(),
                        mime: image.format.mime(),
                        bytes: image.data.as_slice().to_vec(),
                    },
                ));
            }
        }
        images
    }
}

/// The fabric's name and sRGB color of a piece; the default fabric is its preset (named
/// `default_name`), in the preset's typical color.
fn fabric_name_and_color(
    engine: &toile_engine::Engine,
    id: PieceId,
    default_name: &str,
) -> (String, [u8; 3]) {
    let fabric = engine
        .piece(id)
        .and_then(|piece| piece.fabric())
        .and_then(|fabric| engine.fabrics().iter().find(|f| f.id == fabric));
    if let Some(color) = fabric.and_then(|f| color_bytes(&f.color)) {
        return (fabric.expect("has a color").name.clone(), color);
    }
    let preset = preset(DEFAULT_PRESET).expect("the default preset");
    (
        default_name.to_owned(),
        color_bytes(preset.color).unwrap_or([0xe8, 0xdc, 0xc8]),
    )
}

/// The UV of a pattern point (mm) of a piece with this grain ([`grain_uv`]); on the mirrored half
/// of a folded piece (`mirror`: positive there, `Piece::image_mirror`), the UV of its mirror image.
fn pattern_uv(p: [f32; 2], warp: [f64; 2], weft: [f64; 2], mirror: Option<&Mirror>) -> [f32; 2] {
    crate::look::grain_uv_of(p, warp, weft, mirror)
}

/// The glTF roughness of a fabric's look: shinier fabrics are smoother.
fn roughness(look: &FabricLook) -> f32 {
    (0.95 - look.specular - 0.35 * look.sheen).clamp(0.35, 0.95)
}

/// A vertex of a logo's mesh.
#[derive(Debug, Clone, Copy, PartialEq)]
struct LogoVertex {
    position: [f32; 3],
    normal: [f32; 3],
    st: [f32; 2],
}

impl LogoVertex {
    fn lerp(a: &Self, b: &Self, t: f32) -> Self {
        let mix3 = |x: [f32; 3], y: [f32; 3]| std::array::from_fn(|k| x[k] + (y[k] - x[k]) * t);
        Self {
            position: mix3(a.position, b.position),
            normal: mix3(a.normal, b.normal),
            st: [
                a.st[0] + (b.st[0] - a.st[0]) * t,
                a.st[1] + (b.st[1] - a.st[1]) * t,
            ],
        }
    }
}

/// A polygon cut to the side of `st[axis] = bound` where `inside` (Sutherland–Hodgman).
fn clip(polygon: &[LogoVertex], axis: usize, bound: f32, below: bool) -> Vec<LogoVertex> {
    let inside = |v: &LogoVertex| {
        if below {
            v.st[axis] <= bound
        } else {
            v.st[axis] >= bound
        }
    };
    let mut out = Vec::new();
    for (i, a) in polygon.iter().enumerate() {
        let b = &polygon[(i + 1) % polygon.len()];
        if inside(a) {
            out.push(*a);
        }
        if inside(a) != inside(b) {
            let t = (bound - a.st[axis]) / (b.st[axis] - a.st[axis]);
            out.push(LogoVertex::lerp(a, b, t));
        }
    }
    out
}

/// The mesh of a logo: the triangles of the piece cut to the logo's rectangle (texture
/// coordinates 0 to 1), lifted `lift` m along the normal on both sides (two layers).
fn logo_mesh(
    positions: &[[f32; 3]],
    normals: &[[f32; 3]],
    uvs: &[[f32; 4]],
    indices: &[u32],
    map: &TextureMap,
    lift: f32,
) -> (Vec<LogoVertex>, Vec<u32>) {
    let mut vertices = Vec::new();
    let mut out = Vec::new();
    for t in indices.chunks_exact(3) {
        let triangle: Vec<LogoVertex> = t
            .iter()
            .map(|&i| LogoVertex {
                position: positions[i as usize],
                normal: normals[i as usize],
                st: map.apply(uvs[i as usize]),
            })
            .collect();
        let s: Vec<f32> = triangle.iter().map(|v| v.st[0]).collect();
        let tt: Vec<f32> = triangle.iter().map(|v| v.st[1]).collect();
        let outside = s.iter().all(|&v| v < 0.0)
            || s.iter().all(|&v| v > 1.0)
            || tt.iter().all(|&v| v < 0.0)
            || tt.iter().all(|&v| v > 1.0);
        if outside {
            continue;
        }
        let mut polygon = triangle;
        for (axis, bound, below) in [
            (0, 0.0, false),
            (0, 1.0, true),
            (1, 0.0, false),
            (1, 1.0, true),
        ] {
            polygon = clip(&polygon, axis, bound, below);
            if polygon.len() < 3 {
                break;
            }
        }
        if polygon.len() < 3 {
            continue;
        }
        for side in [1.0f32, -1.0] {
            let first = vertices.len() as u32;
            for v in &polygon {
                let n = v.normal;
                let mut v = *v;
                v.position = std::array::from_fn(|k| v.position[k] + n[k] * lift * side);
                vertices.push(v);
            }
            for k in 1..polygon.len() as u32 - 1 {
                out.extend_from_slice(&[first, first + k, first + k + 1]);
            }
        }
    }
    (vertices, out)
}

/// The image files of a person's textures, for a glTF file: the skin with the base layer as it
/// looks (a JPEG; the app makes it in the chosen tone), the eyes-brows-lashes and the hair (PNG).
#[wasm_bindgen]
pub struct PersonFiles {
    skin: Vec<u8>,
    detail: Vec<u8>,
    hair: Vec<u8>,
}

#[wasm_bindgen]
impl PersonFiles {
    #[wasm_bindgen(constructor)]
    pub fn new(skin: Vec<u8>, detail: Vec<u8>, hair: Vec<u8>) -> PersonFiles {
        PersonFiles { skin, detail, hair }
    }
}

/// What stands in the file as the avatar.
enum Avatar {
    Mannequin(toile_avatar::Mesh),
    Person(PersonMesh, PersonFiles),
}

/// The person's surfaces, each a mesh named "Avatar …", with all its triangles.
fn add_person(
    meshes: &mut Vec<SceneMesh>,
    materials: &mut Vec<Material>,
    images: &mut Vec<SceneImage>,
    fitted: PersonMesh,
    files: PersonFiles,
) {
    let first = images.len();
    for (name, mime, bytes) in [
        ("Person skin", "image/jpeg", files.skin),
        ("Person details", "image/png", files.detail),
        ("Person hair", "image/png", files.hair),
    ] {
        images.push(SceneImage {
            name: name.into(),
            mime,
            bytes,
        });
    }
    let texture = |image: usize| {
        Some(TextureRef {
            image: first + image,
            tex_coord: 0,
            repeat: false,
        })
    };
    for surface in fitted.surfaces {
        let (name, image, roughness, double_sided) = match surface.material {
            PersonPart::Skin => ("Avatar skin", Some(0), 0.55, false),
            PersonPart::Eyes => ("Avatar eyes", Some(1), 0.2, false),
            PersonPart::Brows => ("Avatar brows", Some(1), 0.8, true),
            PersonPart::Lashes => ("Avatar lashes", Some(1), 0.8, true),
            PersonPart::Hair => ("Avatar hair", Some(2), 0.6, true),
            PersonPart::Shoes => ("Avatar shoes", None, 0.35, true),
        };
        let [r, g, b] = surface.color.map(|c| srgb_to_linear(f32::from(c) / 255.0));
        materials.push(Material {
            name: name.into(),
            base_color: if image.is_some() {
                [1.0; 4]
            } else {
                [r, g, b, 1.0]
            },
            double_sided,
            roughness,
            texture: image.and_then(texture),
            blend: matches!(surface.material, PersonPart::Brows | PersonPart::Lashes),
            cutoff: (surface.material == PersonPart::Hair).then_some(0.5),
        });
        let vertices: &[PersonVertex] = bytemuck::cast_slice(&surface.vertices);
        meshes.push(SceneMesh {
            name: name.into(),
            positions: vertices.iter().map(|v| v.position).collect(),
            normals: vertices.iter().map(|v| v.normal).collect(),
            uvs: image.map(|_| vertices.iter().map(|v| [v.uv[0], 1.0 - v.uv[1]]).collect()),
            uvs1: None,
            indices: surface.indices,
            material: materials.len() - 1,
        });
    }
}

/// Builds the file from the parts and the cloth's positions (empty without a cloth).
fn build_glb(
    parts: Vec<Part>,
    images: Vec<(u64, SceneImage)>,
    cloth: &[[f32; 3]],
    avatar: Option<Avatar>,
    avatar_color: [f32; 4],
) -> Result<Vec<u8>, String> {
    let mut meshes = Vec::new();
    let mut materials = Vec::new();
    for part in parts {
        let positions: Vec<[f32; 3]> = match &part.source {
            Source::Placed(positions) => positions.clone(),
            // Made into placed positions before (`export_glb`).
            Source::Under(_) => Vec::new(),
            Source::Slots(slots) => slots
                .iter()
                .map(|&s| cloth.get(s as usize).copied())
                .collect::<Option<_>>()
                .ok_or("The cloth changed while it was read. Try again.")?,
        };
        if positions.iter().flatten().any(|v| !v.is_finite()) {
            return Err("The cloth has a position that is not a number.".into());
        }
        let uvs4: Vec<[f32; 4]> = part
            .pattern
            .iter()
            .map(|&p| {
                let [u, v] = pattern_uv(p, part.warp, part.weft, part.mirror.as_ref());
                [u, v, p[0], p[1]]
            })
            .collect();
        let image_index = |map: &TextureMap| images.iter().position(|(id, _)| *id == map.image);
        let print = part
            .print
            .as_ref()
            .and_then(|map| Some((map, image_index(map)?)));
        let color = [
            srgb_to_linear(f32::from(part.color[0]) / 255.0),
            srgb_to_linear(f32::from(part.color[1]) / 255.0),
            srgb_to_linear(f32::from(part.color[2]) / 255.0),
            1.0,
        ];
        materials.push(Material {
            name: format!("{} ({})", part.fabric, part.name),
            base_color: if print.is_some() { [1.0; 4] } else { color },
            double_sided: true,
            roughness: roughness(&part.look),
            texture: print.map(|(_, image)| TextureRef {
                image,
                tex_coord: 1,
                repeat: true,
            }),
            blend: false,
            cutoff: None,
        });
        let piece_material = materials.len() - 1;
        // A vertex on a fold line is written once for each side, with its normal (v2 ticket 23);
        // the trims below are placed on the mesh without the copies.
        let split = split_normals(&positions, &part.indices, &part.creases);
        let (mut positions, mut uvs4) = (positions, uvs4);
        let vertices = positions.len();
        split.extend(&mut positions);
        split.extend(&mut uvs4);
        let normals = split.normals;
        let mut logos = Vec::new();
        for (n, map) in part.logos.iter().enumerate() {
            let Some(image) = image_index(map) else {
                continue;
            };
            let (vertices, indices) =
                logo_mesh(&positions, &normals, &uvs4, &split.indices, map, 0.0005);
            if indices.is_empty() {
                continue;
            }
            materials.push(Material {
                name: format!("{} logo {}", part.name, n + 1),
                base_color: [1.0; 4],
                double_sided: true,
                roughness: roughness(&part.look),
                texture: Some(TextureRef {
                    image,
                    tex_coord: 0,
                    repeat: false,
                }),
                blend: true,
                cutoff: None,
            });
            logos.push(SceneMesh {
                name: format!("{} logo {}", part.name, n + 1),
                positions: vertices.iter().map(|v| v.position).collect(),
                normals: vertices.iter().map(|v| v.normal).collect(),
                uvs: Some(vertices.iter().map(|v| v.st).collect()),
                uvs1: None,
                indices,
                material: materials.len() - 1,
            });
        }
        // The piece, then its logos over it, then its trims (v2 ticket 17).
        let mut trims = Vec::new();
        crate::export_trims::add_trims(
            &mut trims,
            &mut materials,
            &part.name,
            &part.runs,
            &part.stitching,
            &positions[..vertices],
            &part.pattern,
            &part.indices,
            part.flip,
        );
        meshes.push(SceneMesh {
            name: part.name,
            uvs1: print.map(|(map, _)| uvs4.iter().map(|&uv| map.apply(uv)).collect()),
            uvs: Some(uvs4.iter().map(|uv| [uv[0], uv[1]]).collect()),
            normals,
            positions,
            indices: split.indices,
            material: piece_material,
        });
        meshes.append(&mut logos);
        meshes.append(&mut trims);
    }
    let mut images: Vec<SceneImage> = images.into_iter().map(|(_, image)| image).collect();
    let avatar = match avatar {
        Some(Avatar::Person(fitted, files)) => {
            add_person(&mut meshes, &mut materials, &mut images, fitted, files);
            None
        }
        Some(Avatar::Mannequin(mesh)) => Some(mesh),
        None => None,
    };
    if let Some(avatar) = avatar {
        materials.push(Material {
            name: "Avatar".into(),
            base_color: avatar_color,
            double_sided: false,
            roughness: 1.0,
            texture: None,
            blend: false,
            cutoff: None,
        });
        meshes.push(SceneMesh {
            name: "Avatar".into(),
            positions: avatar.positions,
            normals: avatar.normals,
            uvs: None,
            uvs1: None,
            indices: avatar.indices,
            material: materials.len() - 1,
        });
    }
    Ok(write_scene(
        &meshes,
        &materials,
        &images,
        AssetInfo {
            generator: "Toile",
            copyright: "",
            name: "",
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use toile_avatar::scene::{grain_axes, grain_uv};
    use toile_engine::geometry::Point;
    use toile_engine::{Command, Engine};

    /// Ticket 36: a folded piece on the bias. The mirrored half has the UVs of its mirror image:
    /// the v axis (the warp) on it is the mirror image of the grainline's, and the two halves
    /// meet at the fold line.
    #[test]
    fn the_uvs_of_the_mirrored_half_follow_the_mirrored_warp() {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        // The right half of a 400 × 300 mm rectangle, folded on x = 0, the grainline at 45°.
        let corners = [(0.0, 0.0), (200.0, 0.0), (200.0, 300.0), (0.0, 300.0)];
        engine
            .apply(Command::AddPiece {
                points: corners.iter().map(|&(x, y)| Point::new(x, y)).collect(),
                name: "Piece".into(),
            })
            .unwrap();
        let piece = engine.pieces().next().unwrap();
        let (id, fold) = (piece.id(), piece.outline()[3].start);
        engine.apply(Command::SetFold { segment: fold }).unwrap();
        engine
            .apply(Command::SetGrainAngle {
                piece: id,
                angle: 45.0,
            })
            .unwrap();
        let piece = engine.piece(id).unwrap();
        let mirror = piece.image_mirror().unwrap();
        let (warp, weft) = grain_axes(45f64.to_radians());
        let grain = piece.grainline();
        assert!(
            (grain.warp().x - warp[0]).abs() < 1e-12 && (grain.warp().y - warp[1]).abs() < 1e-12
        );
        let uv = |x: f32, y: f32| pattern_uv([x, y], warp, weft, Some(&mirror));
        // The drawn half as without a fold; the mirrored half as its image.
        assert_eq!(uv(120.0, 80.0), grain_uv([120.0, 80.0], warp, weft));
        assert_eq!(uv(-120.0, 80.0), grain_uv([120.0, 80.0], warp, weft));
        assert_eq!(uv(0.0, 150.0), grain_uv([0.0, 150.0], warp, weft));
        // Without the mirror, the bias would go on across the fold: another UV.
        assert_ne!(
            uv(-120.0, 80.0),
            grain_uv([-120.0, 80.0], warp, weft),
            "mirrored"
        );
        // On the mirrored half v (the warp) grows along the mirror image of the warp: a step
        // along it is one step of v, none of u.
        let image = mirror.vector(Point::new(warp[0], warp[1]));
        let (a, b) = (
            uv(-100.0, 100.0),
            uv(
                (-100.0 + 10.0 * image.x) as f32,
                (100.0 + 10.0 * image.y) as f32,
            ),
        );
        assert!((b[1] - a[1] - 0.01).abs() < 1e-6 && (b[0] - a[0]).abs() < 1e-6);
        // Without a fold nothing is mirrored.
        assert_eq!(
            pattern_uv([-120.0, 80.0], warp, weft, None),
            grain_uv([-120.0, 80.0], warp, weft)
        );
    }

    /// A logo's mesh is the piece cut to the logo's rectangle: every vertex has texture
    /// coordinates from 0 to 1, and the area is the logo's (two layers).
    #[test]
    fn a_logo_mesh_is_cut_to_its_rectangle() {
        // A 200 × 200 mm square in the plane z = 0 (metres), two triangles; UV z, w in mm.
        let positions = [
            [0.0, 0.0, 0.0],
            [0.2, 0.0, 0.0],
            [0.2, 0.2, 0.0],
            [0.0, 0.2, 0.0],
        ];
        let normals = [[0.0, 0.0, 1.0]; 4];
        let uvs = [
            [0.0, 0.0, 0.0, 0.0],
            [0.2, 0.0, 200.0, 0.0],
            [0.2, 0.2, 200.0, 200.0],
            [0.0, 0.2, 0.0, 200.0],
        ];
        let indices = [0, 1, 2, 0, 2, 3];
        let map = toile_render::logo_map(1, [100.0, 100.0], 40.0, 20.0, 30.0);
        let (vertices, out) = logo_mesh(&positions, &normals, &uvs, &indices, &map, 0.0005);
        assert!(!out.is_empty());
        for v in &vertices {
            assert!((-1e-5..=1.0 + 1e-5).contains(&v.st[0]), "{v:?}");
            assert!((-1e-5..=1.0 + 1e-5).contains(&v.st[1]), "{v:?}");
            assert!((v.position[2].abs() - 0.0005).abs() < 1e-7);
        }
        let area: f32 = out
            .chunks_exact(3)
            .map(|t| {
                let p = |i: u32| vertices[i as usize].position;
                let (a, b, c) = (p(t[0]), p(t[1]), p(t[2]));
                let u = [b[0] - a[0], b[1] - a[1]];
                let v = [c[0] - a[0], c[1] - a[1]];
                (u[0] * v[1] - u[1] * v[0]).abs() / 2.0
            })
            .sum();
        // 40 × 20 mm, two layers.
        assert!((area - 2.0 * 0.04 * 0.02).abs() < 1e-7, "{area}");
    }

    #[test]
    fn a_shiny_look_is_smoother() {
        let satin = toile_render::look::preset_look("silk-satin").unwrap();
        let denim = toile_render::look::preset_look("denim").unwrap();
        assert!(roughness(&satin) < roughness(&denim));
    }
}
