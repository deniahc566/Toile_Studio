//! The avatar of the project's measurements (ticket 44). The avatar worker
//! (`app/src/viewport/body-worker.ts`) makes it with these functions, off the main thread:
//!
//! - `avatarShape(mannequin)`: the shape (the cross-section factors that give the girths, a few
//!   measurements of the field) and its arrangement points, as bytes (`toile_avatar::Avatar`);
//! - `avatarMesh(shape)`: its mesh as a `.glb` file (surface nets, about 0.1–0.2 s);
//! - `bodyField(shape)`: its collision field for the cloth (ticket 15, about a second).
//!
//! The Model tab (v2 ticket 02) reads what the body measures (`avatarMeasured(shape)`), links the
//! details (`changeBody`, `resetBodyDetail`) and the plausible ranges of a body (`bodyRanges`).
//!
//! The page gives the mesh and the shape to the 3D canvas (`ViewportCanvas.setAvatar`), then the
//! field (`setBody`). The default avatar is data like the others, but needs no worker: its mesh is
//! the bundled `mannequin.glb` and its shape `defaultAvatarShape()` (the bundled bytes).

use serde::Serialize;
use toile_avatar::{Avatar, BodyKind, Measurement, Measurements, glb, mannequin};
use toile_engine::body::{change_body, reset_detail};
use toile_sim::Body;
use wasm_bindgen::prelude::*;

use crate::{ViewportCanvas, to_js};

#[wasm_bindgen(typescript_custom_section)]
const AVATAR_TYPES: &'static str = r#"
/** The avatar that a 3D canvas shows (ViewportCanvas.avatarState(), a test hook; ticket 44). Metres; girths in cm, measured on the avatar's field. */
export interface AvatarState {
  mannequin: Mannequin;
  girths: { bust: number; waist: number; hip: number };
  /** Every measurement as the avatar's body measures it (v2 ticket 02). */
  measured: Mannequin;
  points: { key: string; x: number; y: number; z: number }[];
  /** The middle of each placed piece's vertices (the pieces with a mesh). */
  placed: { piece: PieceId; x: number; y: number; z: number }[];
}

/** The range of each measurement of the mannequin, cm (ticket 44): [min, max]. */
export type MannequinRanges = Record<MeasurementName, [number, number]>;
"#;

pub(crate) fn avatar_of(shape: &[u8]) -> Result<Avatar, JsError> {
    Avatar::from_bytes(shape).map_err(|e| JsError::new(&e.to_string()))
}

/// The shape and the arrangement points of the mannequin with these measurements, as bytes for
/// `avatarMesh`, `bodyField` and `ViewportCanvas.setAvatar`. Throws an `Error` with the engine's
/// message (`error.mannequinNotValid`) for a measurement out of its range.
#[wasm_bindgen(js_name = avatarShape)]
pub fn avatar_shape(
    #[wasm_bindgen(unchecked_param_type = "Mannequin")] mannequin: JsValue,
) -> Result<Vec<u8>, JsValue> {
    let measurements: Measurements = serde_wasm_bindgen::from_value(mannequin)
        .map_err(|e| JsValue::from(JsError::new(&format!("Not measurements: {e}"))))?;
    toile_engine::check_mannequin(&measurements)
        .map_err(|error| crate::message_error(&error.message()))?;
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
/// `shape` (the bytes of `avatarShape` or `defaultAvatarShape`), as bytes for
/// `ViewportCanvas.setBody`. It takes 0.1–1 s: the app makes it in a worker.
#[wasm_bindgen(js_name = bodyField)]
pub fn body_field(shape: &[u8]) -> Result<Vec<u8>, JsError> {
    Ok(Body::of_shape(avatar_of(shape)?.shape()).to_bytes())
}

/// The shape and the points of the default mannequin (`toile_avatar::SAMPLE_AVATAR`): with the
/// bundled `mannequin.glb`, the default avatar for `ViewportCanvas.setAvatar`.
#[wasm_bindgen(js_name = defaultAvatarShape)]
pub fn default_avatar_shape() -> Vec<u8> {
    toile_avatar::model::SAMPLE_AVATAR.to_vec()
}

/// What the body of `shape` (the bytes of `avatarShape` or `defaultAvatarShape`) measures, cm
/// (`toile_avatar::Shape::measure`, kept in the bytes): the Model tab shows it beside each value.
#[wasm_bindgen(js_name = avatarMeasured, unchecked_return_type = "Mannequin")]
pub fn avatar_measured(shape: &[u8]) -> Result<JsValue, JsError> {
    to_js(&avatar_of(shape)?.measured())
}

fn measurements_of(mannequin: JsValue) -> Result<Measurements, JsError> {
    serde_wasm_bindgen::from_value(mannequin)
        .map_err(|e| JsError::new(&format!("Not measurements: {e}")))
}

fn measurement_of(name: &str) -> Result<Measurement, JsError> {
    Measurement::from_name(name).ok_or_else(|| JsError::new(&format!("No measurement '{name}'")))
}

/// The body with one measurement changed, linked (v2 ticket 02, `toile_engine::body`): a main
/// measurement moves the details that are not set; a detail is set. Not checked: the command
/// that takes it checks it.
#[wasm_bindgen(js_name = changeBody, unchecked_return_type = "Mannequin")]
pub fn change_body_js(
    #[wasm_bindgen(unchecked_param_type = "Mannequin")] mannequin: JsValue,
    #[wasm_bindgen(unchecked_param_type = "MeasurementName")] name: &str,
    value: f64,
) -> Result<JsValue, JsError> {
    let body = measurements_of(mannequin)?;
    to_js(&change_body(&body, measurement_of(name)?, value))
}

/// The body with a detail back to its linked value, not set (v2 ticket 02).
#[wasm_bindgen(js_name = resetBodyDetail, unchecked_return_type = "Mannequin")]
pub fn reset_body_detail(
    #[wasm_bindgen(unchecked_param_type = "Mannequin")] mannequin: JsValue,
    #[wasm_bindgen(unchecked_param_type = "MeasurementName")] name: &str,
) -> Result<JsValue, JsError> {
    let body = measurements_of(mannequin)?;
    to_js(&reset_detail(&body, measurement_of(name)?))
}

/// The plausible range of each measurement for this body, cm (`Measurements::plausible`: a
/// detail's range follows the main measurements).
#[wasm_bindgen(js_name = bodyRanges, unchecked_return_type = "MannequinRanges")]
pub fn body_ranges(
    #[wasm_bindgen(unchecked_param_type = "Mannequin")] mannequin: JsValue,
) -> Result<JsValue, JsError> {
    let body = measurements_of(mannequin)?;
    let ranges: std::collections::BTreeMap<&str, [f64; 2]> = Measurement::ALL
        .iter()
        .map(|&m| (m.name(), body.plausible(m)))
        .collect();
    to_js(&ranges)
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

/// The default measurements of a kind of body (`"female"`, the default, or `"male"`), cm: the
/// female one is the mannequin of project files of version 10 or older.
#[wasm_bindgen(js_name = defaultMannequin, unchecked_return_type = "Mannequin")]
pub fn default_mannequin(
    #[wasm_bindgen(unchecked_param_type = "BodyKind | undefined")] kind: Option<String>,
) -> Result<JsValue, JsError> {
    let kind = match kind.as_deref() {
        None => BodyKind::Female,
        Some(name) => BodyKind::from_name(name)
            .ok_or_else(|| JsError::new(&format!("No body kind '{name}'")))?,
    };
    to_js(&kind.default_body())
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
    mannequin: Measurements,
    girths: Girths,
    measured: Measurements,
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
        let engine = engine.sized();
        let meshes = self.meshes.borrow();
        let placed = engine
            .pieces()
            .filter_map(|piece| {
                let (positions, _) = self.placed_positions_of(&engine, piece, &meshes.cache)?;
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
            mannequin: self.avatar.measurements(),
            measured: self.avatar.measured(),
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
