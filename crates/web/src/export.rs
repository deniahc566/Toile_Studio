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
//!
//! A folded piece is its full shape (`Piece::geometry()`: the mesh is the full outline), so the
//! export has both halves, with the mirrored UVs on the mirrored half. The writer is in Rust
//! (`toile_avatar::scene`, about 250 lines) so the same code is tested natively and runs in the
//! page; no JavaScript library and no `gltf` crate.

use std::collections::HashMap;

use js_sys::{Promise, Uint8Array};
use toile_avatar::glb::AssetInfo;
use toile_avatar::scene::{
    Material, SceneMesh, grain_uv, smooth_normals, srgb_to_linear, write_scene,
};
use toile_engine::fabric::color_bytes;
use toile_engine::geometry::Point;
use toile_engine::{DEFAULT_PRESET, Mirror, PieceId, placed_positions, preset};
use wasm_bindgen::prelude::*;

use crate::ViewportCanvas;

/// One piece to write: its first data, before the positions are known.
struct Part {
    name: String,
    /// The fabric's name and sRGB color.
    fabric: String,
    color: [u8; 3],
    /// Pattern x, y (mm) per mesh vertex.
    pattern: Vec<[f32; 2]>,
    warp: [f64; 2],
    weft: [f64; 2],
    /// The fold line of a folded piece (`Piece::image_mirror`), or `None`.
    mirror: Option<Mirror>,
    indices: Vec<u32>,
    /// Where the positions come from.
    source: Source,
}

enum Source {
    /// The placed piece's positions (no cloth), metres.
    Placed(Vec<[f32; 3]>),
    /// The cloth's slot of each mesh vertex.
    Slots(Vec<u32>),
}

#[wasm_bindgen]
impl ViewportCanvas {
    /// The draped garment as a `.glb` file (see `export.rs`): the cloth's current positions, or
    /// the placed pieces if there is no cloth; with `avatar` (the bytes of the avatar's `.glb`),
    /// the avatar too. `default_fabric` names the material of a piece without a fabric (the
    /// default preset's name in the language of the user, ticket 39). Rejects with an `Error` if
    /// no piece is placed and there is no avatar.
    #[wasm_bindgen(js_name = exportGlb, unchecked_return_type = "Promise<Uint8Array>")]
    pub fn export_glb(
        &self,
        avatar: Option<Vec<u8>>,
        default_fabric: String,
    ) -> Result<Promise, JsError> {
        let avatar = avatar
            .map(|bytes| toile_avatar::glb::read(&bytes).map_err(|e| JsError::new(&e.to_string())))
            .transpose()?;
        let parts = self.export_parts(&default_fabric);
        if parts.is_empty() && avatar.is_none() {
            return Err(JsError::new("No piece is placed on the avatar."));
        }
        let read = self
            .sim
            .cloth
            .as_ref()
            .map(|cloth| cloth.read_positions(&self.gpu));
        let palette_avatar = self.palette.avatar;
        Ok(wasm_bindgen_futures::future_to_promise(async move {
            let cloth: Vec<[f32; 3]> = match read {
                Some(read) => {
                    let bytes = read
                        .await
                        .map_err(|e| JsError::new(&format!("Cannot read the cloth: {e}")))?;
                    let floats: Vec<f32> = bytemuck::pod_collect_to_vec(&bytes);
                    floats.chunks_exact(4).map(|p| [p[0], p[1], p[2]]).collect()
                }
                None => Vec::new(),
            };
            let glb = build_glb(parts, &cloth, avatar, palette_avatar)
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
        let meshes = self.meshes.borrow();
        let setup = self.sim.cloth_setup();
        let mut parts = Vec::new();
        for piece in engine.pieces() {
            let id = piece.id();
            let in_cloth = setup.and_then(|s| s.pieces.iter().find(|p| p.piece == id));
            let (source, pattern, indices) = if let (Some(setup), Some(slots)) = (setup, in_cloth) {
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
                (Source::Slots(slots.slots.clone()), pattern, indices)
            } else {
                let Some(placement) = piece.placement() else {
                    continue;
                };
                let Some(point) = placement.arrangement_point_on(&self.avatar) else {
                    continue;
                };
                let Some(mesh) = meshes.cache.mesh(id) else {
                    continue;
                };
                let positions = placed_positions(&mesh.positions, placement, point);
                (
                    Source::Placed(positions.iter().map(|v| v.to_array()).collect()),
                    mesh.positions
                        .iter()
                        .map(|p| [p.x as f32, p.y as f32])
                        .collect(),
                    mesh.triangles.iter().flatten().copied().collect(),
                )
            };
            let (fabric, color) = fabric_name_and_color(&engine, id, default_fabric);
            let grain = piece.grainline();
            parts.push(Part {
                name: piece.name().to_string(),
                fabric,
                color,
                pattern,
                warp: [grain.warp().x, grain.warp().y],
                weft: [grain.weft().x, grain.weft().y],
                mirror: piece.image_mirror(),
                indices,
                source,
            });
        }
        parts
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
    let at = Point::new(f64::from(p[0]), f64::from(p[1]));
    let p = match mirror {
        Some(mirror) if mirror.side(at) > 0.0 => {
            let image = mirror.point(at);
            [image.x as f32, image.y as f32]
        }
        _ => p,
    };
    grain_uv(p, warp, weft)
}

/// Builds the file from the parts and the cloth's positions (empty without a cloth).
fn build_glb(
    parts: Vec<Part>,
    cloth: &[[f32; 3]],
    avatar: Option<toile_avatar::Mesh>,
    avatar_color: [f32; 4],
) -> Result<Vec<u8>, String> {
    let mut meshes = Vec::new();
    let mut materials = Vec::new();
    for part in parts {
        let positions: Vec<[f32; 3]> = match &part.source {
            Source::Placed(positions) => positions.clone(),
            Source::Slots(slots) => slots
                .iter()
                .map(|&s| cloth.get(s as usize).copied())
                .collect::<Option<_>>()
                .ok_or("The cloth changed while it was read. Try again.")?,
        };
        if positions.iter().flatten().any(|v| !v.is_finite()) {
            return Err("The cloth has a position that is not a number.".into());
        }
        let uvs = part
            .pattern
            .iter()
            .map(|&p| pattern_uv(p, part.warp, part.weft, part.mirror.as_ref()))
            .collect();
        materials.push(Material {
            name: format!("{} ({})", part.fabric, part.name),
            base_color: [
                srgb_to_linear(f32::from(part.color[0]) / 255.0),
                srgb_to_linear(f32::from(part.color[1]) / 255.0),
                srgb_to_linear(f32::from(part.color[2]) / 255.0),
                1.0,
            ],
            double_sided: true,
            roughness: 0.9,
        });
        meshes.push(SceneMesh {
            name: part.name,
            normals: smooth_normals(&positions, &part.indices),
            positions,
            uvs: Some(uvs),
            indices: part.indices,
            material: materials.len() - 1,
        });
    }
    if let Some(avatar) = avatar {
        materials.push(Material {
            name: "Avatar".into(),
            base_color: avatar_color,
            double_sided: false,
            roughness: 1.0,
        });
        meshes.push(SceneMesh {
            name: "Avatar".into(),
            positions: avatar.positions,
            normals: avatar.normals,
            uvs: None,
            indices: avatar.indices,
            material: materials.len() - 1,
        });
    }
    Ok(write_scene(
        &meshes,
        &materials,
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
    use toile_avatar::scene::grain_axes;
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
}
