//! The fabric library and the pieces' fabrics in the 3D view (ticket 18).
//!
//! - `fabricPresets()`: the presets of the library (`toile_engine::PRESETS`) for the inspector,
//!   with their values in the solver's units. Their names and sources are in the app's catalogs
//!   (ticket 39: `preset.<key>.name`, `.source`, `.assumed`).
//! - `fabricTypes()` and `measureFabric(measurements)` (ticket 26): the fabric types of a measured
//!   fabric, and the physical values and the problems of the user's measurements
//!   (`toile_engine::measure`), for the Measure a fabric dialog.
//! - The cloth and the placed pieces show each piece's fabric color (the `viewport-cloth` token
//!   for a piece without a fabric): `ViewportCanvas::update_cloth_colors` gives the renderer one
//!   part per piece of the cloth in each frame (it changes the GPU only when a color changes).
//! - `labCantilever()`: the cantilever lab test of ticket 25 on the GPU and on the CPU reference,
//!   for the browser test (not used by the UI).

use js_sys::Promise;
use serde::Serialize;
use toile_engine::{
    DEFAULT_PRESET, FABRIC_TYPES, FabricId, FabricMeasurements, FabricProperties, MeasuredValues,
    MeasurementField, PRESETS,
};
use toile_render::{ClothPart, fabric_color};
use toile_sim::gpu::GpuCloth;
use toile_sim::lab::Cantilever;
use toile_sim::{CpuSolver, Fabric, SimParams};
use wasm_bindgen::prelude::*;

use crate::look::Worn;
use crate::{ViewportCanvas, to_js};

#[wasm_bindgen(typescript_custom_section)]
const FABRIC_TYPES: &'static str = r##"
/** A fabric of the library (ticket 18). Returned by fabricPresets(). */
export interface FabricPreset {
  /** The key that addFabric takes. The app's catalogs have its name (`preset.<key>.name`), where its values come from (`preset.<key>.source`) and which values are assumed (`preset.<key>.assumed`). */
  key: string;
  /** The key of its fabric type (fabricTypes(), ticket 45): the library shows it under that type's heading (`fabricTypeHeading.<key>` in the catalogs), in the types' order. */
  family: string;
  /** A typical color, sRGB "#rrggbb". */
  color: string;
  /** The values in the solver's units (bending in µN·m). */
  properties: FabricProperties;
  /** The bending lengths along the warp and the weft, mm. */
  bendingLength: [number, number];
  /** The measured drape coefficient (%), if the source gives one. */
  drape: number | null;
}

/** A type of fabric for a measured fabric (ticket 26). Returned by fabricTypes(). */
export interface FabricType {
  /** The key that FabricMeasurements.fabricType takes. The app's catalogs have its name (`fabricType.<key>`). */
  key: string;
  /** The library preset with the typical values. */
  preset: string;
  /** Typical values: thickness, mm, and friction. */
  thickness: number;
  friction: number;
  /** A typical color, sRGB "#rrggbb" (the color of the measured fabric). */
  color: string;
}

/** A measurement of FabricMeasurements by its field name ("stretchWarp.mass" is "stretchWarpMass"). */
export type MeasurementField =
  | "date" | "fabricType" | "square" | "overhangWarp" | "overhangWeft"
  | "stretchWarpMass" | "stretchWarpLength" | "stretchWeftMass" | "stretchWeftLength" | "biasMass" | "biasLength";

/** A message for the user (ticket 39): a key of the app's catalogs and the values of its text. A value is a number, a text, or the text of another key. */
export interface EngineMessage {
  key: string;
  values: Record<string, number | string | { key: string }>;
}

/** A measurement that is missing or not valid. `message` is for the user. */
export interface MeasurementProblem {
  field: MeasurementField;
  /** True if the value is not typed (0). */
  missing: boolean;
  message: EngineMessage;
}

/** The physical values of FabricMeasurements (ticket 26), in the units of FabricProperties; null if a measurement that a value needs is missing or not valid. Returned by measureFabric(). */
export interface MeasuredValues {
  /** g/m². */
  density: number | null;
  /** mm (half the overhang). */
  bendingLengthWarp: number | null;
  bendingLengthWeft: number | null;
  /** µN·m. */
  bendWarp: number | null;
  bendWeft: number | null;
  /** The load of each hanging test, N/m, and its strain (0.03 for 3 %). */
  loadWarp: number | null;
  loadWeft: number | null;
  loadBias: number | null;
  strainWarp: number | null;
  strainWeft: number | null;
  strainBias: number | null;
  /** N/m. */
  stretchWarp: number | null;
  stretchWeft: number | null;
  shear: number | null;
  /** In the order of the fields. addMeasuredFabric refuses the measurements if there is one. */
  problems: MeasurementProblem[];
}

/** Returned by ViewportCanvas.labCantilever() (browser test only). Angles in degrees below the horizontal. */
export interface LabCantilever {
  preset: string;
  /** The bending length and the mesh edge, mm. */
  bendingLength: number;
  edge: number;
  vertices: number;
  frames: number;
  /** The rest angle of the elastica (ASTM D1388: 41.5°). */
  expected: number;
  /** From a start bent less and a start bent more than the rest shape. */
  gpu: [number, number];
  cpu: [number, number];
}
"##;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PresetInfo {
    key: &'static str,
    family: &'static str,
    color: &'static str,
    properties: FabricProperties,
    bending_length: (f64, f64),
    drape: Option<f64>,
}

/// The presets of the fabric library, in the library's order (lightest first).
#[wasm_bindgen(js_name = fabricPresets, unchecked_return_type = "FabricPreset[]")]
pub fn fabric_presets() -> Result<JsValue, JsError> {
    let list: Vec<PresetInfo> = PRESETS
        .iter()
        .map(|preset| {
            let properties = preset.properties();
            PresetInfo {
                key: preset.key,
                family: preset.family.key,
                color: preset.color,
                properties,
                bending_length: properties.bending_lengths(),
                drape: preset.drape,
            }
        })
        .collect();
    to_js(&list)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct FabricTypeInfo {
    key: &'static str,
    preset: &'static str,
    thickness: f64,
    friction: f64,
    color: &'static str,
}

/// The fabric types of a measured fabric (ticket 26), in UI order.
#[wasm_bindgen(js_name = fabricTypes, unchecked_return_type = "FabricType[]")]
pub fn fabric_types() -> Result<JsValue, JsError> {
    let list: Vec<FabricTypeInfo> = FABRIC_TYPES
        .iter()
        .map(|t| {
            let preset = t.preset();
            FabricTypeInfo {
                key: t.key,
                preset: t.preset,
                thickness: preset.thickness,
                friction: preset.friction,
                color: preset.color,
            }
        })
        .collect();
    to_js(&list)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Problem {
    field: MeasurementField,
    missing: bool,
    message: toile_engine::Message,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Measured {
    #[serde(flatten)]
    values: MeasuredValues,
    problems: Vec<Problem>,
}

/// The physical values of the user's measurements and their problems (ticket 26), as the engine
/// computes them for `addMeasuredFabric`. Throws if `measurements` is not a FabricMeasurements.
#[wasm_bindgen(js_name = measureFabric, unchecked_return_type = "MeasuredValues")]
pub fn measure_fabric(
    #[wasm_bindgen(unchecked_param_type = "FabricMeasurements")] measurements: JsValue,
) -> Result<JsValue, JsError> {
    let measurements: FabricMeasurements = serde_wasm_bindgen::from_value(measurements)
        .map_err(|e| JsError::new(&format!("The measurements are not valid: {e}")))?;
    let values = measurements.values();
    let problems = values
        .problems
        .iter()
        .map(|p| Problem {
            field: p.field,
            missing: p.problem == toile_engine::measure::Problem::Missing,
            message: p.message(),
        })
        .collect();
    to_js(&Measured { values, problems })
}

/// The key of the preset that a piece without a fabric has.
#[wasm_bindgen(js_name = defaultFabricPreset)]
pub fn default_fabric_preset() -> String {
    DEFAULT_PRESET.to_owned()
}

/// The color of a fabric of the project in the 3D view (linear), or `None` (the palette's cloth
/// color: a piece without a fabric).
pub(crate) fn color_of(
    engine: &toile_engine::Engine,
    fabric: Option<FabricId>,
) -> Option<[f32; 4]> {
    let fabric = engine.fabrics().iter().find(|f| Some(f.id) == fabric)?;
    toile_engine::fabric::color_bytes(&fabric.color).map(fabric_color)
}

/// The results of the GPU runs, read back.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct LabResult {
    preset: String,
    bending_length: f64,
    edge: f64,
    vertices: usize,
    frames: u32,
    expected: f64,
    gpu: [f64; 2],
    cpu: [f64; 2],
}

impl ViewportCanvas {
    /// Gives each piece of the cloth its fabric's color, look, print and logos (v2 ticket 11).
    /// Call it before each draw.
    pub(crate) fn update_cloth_colors(&mut self) {
        self.dress_cloth(&[], self.placed.marks_cloth);
    }

    /// The same, with the fabric and the print that `worn` gives a piece (a colorway of a mockup,
    /// v2 ticket 10) in place of its own. `mark`: the selected pieces are marked (v2 ticket 08).
    pub(crate) fn dress_cloth(&mut self, worn: &[Worn], mark: bool) {
        let Some(setup) = self.sim.cloth_setup() else {
            return;
        };
        let engine = self.engine.borrow();
        // Prints, logos and stitches where the pieces of the size on the avatar are (v2 ticket 33).
        let core = engine.sized();
        // The seam covers come after the cloth's triangles, by piece.
        let cloth = setup.triangles.len() as u32 * 3;
        let covered = |index: u32| {
            let at = |i: u32| cloth + 3 * setup.covers.partition_point(|c| c.0 < i) as u32;
            at(index)..at(index + 1)
        };
        let parts: Vec<ClothPart> = setup
            .pieces
            .iter()
            .zip(0..)
            .flat_map(|(piece, index)| {
                let worn = worn.iter().find(|w| w.piece == piece.piece);
                let mut surface = crate::look::worn_surface(core, piece.piece, worn);
                // The view has no shadow maps: a shade where a pressed fold lies (v2 ticket 24).
                surface.shades = crate::look::pleat_shades(core, piece.piece);
                let part = ClothPart {
                    indices: piece.triangles.start * 3..piece.triangles.end * 3,
                    surface,
                    selected: mark && self.placed.is_selected(piece.piece),
                };
                let cover = covered(index);
                let cover = (!cover.is_empty()).then(|| ClothPart {
                    indices: cover,
                    ..part.clone()
                });
                [Some(part), cover].into_iter().flatten()
            })
            .collect();
        drop(engine);
        self.renderer
            .set_cloth_parts(&self.gpu.device, &parts, &self.palette);
    }
}

#[wasm_bindgen]
impl ViewportCanvas {
    // ---- For tests only (the browser test's GPU check of the lab); not used by the UI.

    /// The cantilever lab test of ticket 25 (`toile_sim::lab::Cantilever`) for the preset `key`,
    /// a strip along the warp (`warp`) or the weft, at the lab's mesh edge (`Cantilever::edge`):
    /// `frames` frames on the GPU and on the CPU reference, from a start bent less and a start
    /// bent more than the rest shape. Resolves to a `LabCantilever`. Does not touch the cloth.
    #[wasm_bindgen(js_name = labCantilever, unchecked_return_type = "Promise<LabCantilever>")]
    pub fn lab_cantilever(
        &mut self,
        key: &str,
        warp: bool,
        frames: u32,
    ) -> Result<Promise, JsError> {
        let fabric = Fabric::preset(key)
            .ok_or_else(|| JsError::new(&format!("No fabric preset \"{key}\"")))?;
        let c = Cantilever::bending_length(&fabric, warp);
        let edge = Cantilever::edge(&fabric, warp);
        let strip = Cantilever::new(fabric, warp, edge);
        let params = SimParams::INTERACTIVE;
        let device = self.gpu.device.clone();
        let queue = self.gpu.queue.clone();
        let pipelines = self.sim.pipelines(&device)?;
        let mut cpu = [0.0; 2];
        let mut cloths = Vec::new();
        let mut reads = Vec::new();
        let mut slots = Vec::new();
        for (i, factor) in [0.7, 1.4].into_iter().enumerate() {
            let setup = strip.setup(factor);
            slots.push(setup.pieces[0].slots.clone());
            let mut solver = CpuSolver::new(setup.clone(), params);
            for _ in 0..frames {
                solver.frame();
            }
            cpu[i] = strip.angle(&solver.x, &slots[i]);
            let mut cloth = GpuCloth::new(&device, pipelines, setup, params)
                .map_err(|e| JsError::new(&e.to_string()))?;
            cloth.reset(&device, &queue);
            cloth.step(&device, &queue, frames);
            reads.push(cloth.read_positions(&device, &queue));
            cloths.push(cloth);
        }
        let vertices = strip.mesh.vertex_count();
        let preset = key.to_owned();
        Ok(wasm_bindgen_futures::future_to_promise(async move {
            // The strips' buffers stay until the reads are back.
            let _cloths = cloths;
            let mut gpu = [0.0; 2];
            for (i, read) in reads.into_iter().enumerate() {
                let bytes = read
                    .await
                    .map_err(|e| JsError::new(&format!("Cannot read the strip: {e}")))?;
                let x = toile_sim::gpu::vec3_positions(&bytes);
                gpu[i] = strip.angle(&x, &slots[i]);
            }
            to_js(&LabResult {
                preset,
                bending_length: c,
                edge,
                vertices,
                frames,
                expected: Cantilever::expected(),
                gpu,
                cpu,
            })
            .map_err(JsValue::from)
        }))
    }
}
