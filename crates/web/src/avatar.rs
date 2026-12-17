//! The avatar of the project's measurements (ticket 44). The avatar worker
//! (`app/src/viewport/body-worker.ts`) makes it with these functions, off the main thread:
//!
//! - `avatarShape(mannequin)`: the shape (the cross-section factors that give the girths, a few
//!   measurements of the field) and its arrangement points, as bytes (`toile_avatar::Avatar`);
//! - `avatarMesh(shape)`: its mesh as a `.glb` file (surface nets, about 0.1–0.2 s);
//! - `bodyField(shape)`: its collision field for the cloth (ticket 15, about a second).
//!
//! The page gives the mesh and the shape to the 3D canvas (`ViewportCanvas.setAvatar`), then the
//! field (`setBody`). The default measurements need no worker: the bundled `mannequin.glb` is the
//! default mesh, and the canvas makes the default points itself.

use serde::Serialize;
use toile_avatar::{Avatar, Measurement, glb, mannequin};
use toile_engine::{Mannequin, placed_positions};
use toile_sim::Body;
use wasm_bindgen::prelude::*;

use crate::{ViewportCanvas, to_js};

#[wasm_bindgen(typescript_custom_section)]
const AVATAR_TYPES: &'static str = r#"
/** The avatar that a 3D canvas shows (ViewportCanvas.avatarState(), a test hook; ticket 44). Metres; girths in cm, measured on the avatar's field. */
export interface AvatarState {
  mannequin: Mannequin;
  girths: { bust: number; waist: number; hip: number };
  points: { key: string; x: number; y: number; z: number }[];
  /** The middle of each placed piece's vertices (the pieces with a mesh). */
  placed: { piece: PieceId; x: number; y: number; z: number }[];
}

/** The range of each measurement of the mannequin, cm (ticket 44): [min, max]. */
export interface MannequinRanges {
  height: [number, number];
  bust: [number, number];
  waist: [number, number];
  hip: [number, number];
}
"#;

fn avatar_of(shape: &[u8]) -> Result<Avatar, JsError> {
    Avatar::from_bytes(shape).map_err(|e| JsError::new(&e.to_string()))
}

/// The shape and the arrangement points of the mannequin with these measurements, as bytes for
/// `avatarMesh`, `bodyField` and `ViewportCanvas.setAvatar`. Throws an `Error` with the engine's
/// message (`error.mannequinNotValid`) for a measurement out of its range.
#[wasm_bindgen(js_name = avatarShape)]
pub fn avatar_shape(
    #[wasm_bindgen(unchecked_param_type = "Mannequin")] mannequin: JsValue,
) -> Result<Vec<u8>, JsValue> {
    let mannequin: Mannequin = serde_wasm_bindgen::from_value(mannequin)
        .map_err(|e| JsValue::from(JsError::new(&format!("Not measurements: {e}"))))?;
    let measurements = mannequin.measurements();
    if let Err(measurement) = measurements.check() {
        let error = toile_engine::CommandError::MannequinNotValid(measurement);
        return Err(crate::message_error(&error.message()));
    }
    Ok(Avatar::new(measurements).to_bytes())
}

/// The mesh of the mannequin of `shape` (the bytes of `avatarShape`), as a `.glb` file.
#[wasm_bindgen(js_name = avatarMesh)]
pub fn avatar_mesh(shape: &[u8]) -> Result<Vec<u8>, JsError> {
    let avatar = avatar_of(shape)?;
    Ok(glb::write(
        &avatar.shape().generate(),
        mannequin::ASSET_INFO,
    ))
}

/// The avatar's collision field (ticket 15): the signed distance field of the mannequin of
/// `shape` (the bytes of `avatarShape`), or of the default mannequin without it
/// (`toile_sim::Body::mannequin`), as bytes for `ViewportCanvas.setBody`. It takes about a
/// second: the app makes it in a worker.
#[wasm_bindgen(js_name = bodyField)]
pub fn body_field(shape: Option<Vec<u8>>) -> Result<Vec<u8>, JsError> {
    let body = match shape {
        Some(bytes) => Body::of_shape(avatar_of(&bytes)?.shape()),
        None => Body::mannequin(),
    };
    Ok(body.to_bytes())
}

/// The range of each measurement, cm (`toile_avatar::Measurement::range`).
#[wasm_bindgen(js_name = mannequinRanges, unchecked_return_type = "MannequinRanges")]
pub fn mannequin_ranges() -> Result<JsValue, JsError> {
    let ranges: std::collections::BTreeMap<&str, [f64; 2]> = Measurement::ALL
        .iter()
        .map(|m| (m.name(), m.range()))
        .collect();
    to_js(&ranges)
}

/// The default measurements, cm (the mannequin of project files of version 10 or older).
#[wasm_bindgen(js_name = defaultMannequin, unchecked_return_type = "Mannequin")]
pub fn default_mannequin() -> Result<JsValue, JsError> {
    to_js(&Mannequin::default())
}

#[derive(Serialize)]
struct Girths {
    bust: f64,
    waist: f64,
    hip: f64,
}

#[derive(Serialize)]
struct At {
    key: &'static str,
    x: f32,
    y: f32,
    z: f32,
}

#[derive(Serialize)]
struct PlacedAt {
    piece: toile_engine::PieceId,
    x: f32,
    y: f32,
    z: f32,
}

#[derive(Serialize)]
struct AvatarState {
    mannequin: Mannequin,
    girths: Girths,
    points: Vec<At>,
    placed: Vec<PlacedAt>,
}

#[wasm_bindgen]
impl ViewportCanvas {
    /// The avatar that the canvas shows, its girths, its arrangement points and where the placed
    /// pieces are (a test hook, not used by the UI; ticket 44).
    #[wasm_bindgen(js_name = avatarState, unchecked_return_type = "AvatarState")]
    pub fn avatar_state(&self) -> Result<JsValue, JsError> {
        let shape = self.avatar.shape();
        let cm = |y: f64| shape.girth(y) * 100.0;
        let engine = self.engine.borrow();
        let meshes = self.meshes.borrow();
        let placed = engine
            .pieces()
            .filter_map(|piece| {
                let placement = piece.placement()?;
                let point = placement.arrangement_point_on(&self.avatar)?;
                let mesh = meshes.cache.mesh(piece.id())?;
                let positions = placed_positions(&mesh.positions, placement, point);
                let middle = positions.iter().copied().sum::<glam::Vec3>() / positions.len() as f32;
                Some(PlacedAt {
                    piece: piece.id(),
                    x: middle.x,
                    y: middle.y,
                    z: middle.z,
                })
            })
            .collect();
        to_js(&AvatarState {
            mannequin: self.avatar.measurements().into(),
            girths: Girths {
                bust: cm(shape.line_y(Measurement::Bust)),
                waist: cm(shape.line_y(Measurement::Waist)),
                hip: cm(shape.line_y(Measurement::Hip)),
            },
            points: self
                .avatar
                .points()
                .iter()
                .map(|p| At {
                    key: p.key,
                    x: p.position.x,
                    y: p.position.y,
                    z: p.position.z,
                })
                .collect(),
            placed,
        })
    }
}
