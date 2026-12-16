//! The cloth simulation in the 3D view (ticket 13): the GPU solver of toile-sim on the shared
//! device; the viewport draws the solver's position and normal buffers as they are.
//!
//! JavaScript runs the loop (app/src/viewport/simulation.svelte.ts): in each animation frame
//! `stepCloth()` (one frame of simulated time, only if the GPU finished the last one), then
//! `clothMotion()` (a motion reading comes back every few frames, without waiting) until it says
//! `atRest`. `clothSync(engine)` says when the meshes changed and `buildCloth(engine)` must run
//! again. The cloth state is not part of the project: nothing here is saved or undone.

use js_sys::{Float32Array, Promise};
use serde::Serialize;
use toile_engine::PieceId;
use toile_mesher::MeshState;
use toile_render::MeshBuffers;
use toile_sim::gpu::{ClothPipelines, GpuCloth, Motion, RestWatch};
use toile_sim::{ClothPiece, ClothSetup, CpuSolver, SimParams};
use wasm_bindgen::prelude::*;

use crate::{Engine, ViewportCanvas, to_js};

#[wasm_bindgen(typescript_custom_section)]
const SIMULATION_TYPES: &'static str = r#"
/** The cloth after ViewportCanvas.buildCloth(). */
export interface ClothInfo {
  /** Simulated vertices and triangles (0: no piece has a mesh yet). */
  vertices: number;
  triangles: number;
  /** Graph colours: GPU dispatches per iteration. */
  colors: number;
  /** Pieces in the cloth. */
  pieces: number;
  /** Pieces left out because their mesh is being made, or cannot be made. */
  meshing: number;
  failed: number;
}

/** "current": the cloth is built from the current meshes. "rebuild": call buildCloth(). "meshing": wait, a mesh is being made. */
export type ClothSync = "current" | "rebuild" | "meshing";

/** Returned by ViewportCanvas.clothMotion(). */
export interface ClothMotion {
  /** Frames simulated since the start or the last reset. */
  frames: number;
  /** The last motion reading, m/s (null before the first). */
  rmsSpeed: number | null;
  maxSpeed: number | null;
  /** The cloth stays still: stop calling stepCloth(). */
  atRest: boolean;
}
"#;

/// The simulation state of one 3D canvas.
#[derive(Debug, Default)]
pub(crate) struct Simulation {
    pipelines: Option<ClothPipelines>,
    cloth: Option<GpuCloth>,
    rest: RestWatch,
    at_rest: bool,
    last: Option<Motion>,
    /// The pieces and mesh generations of the cloth.
    built_from: Vec<(PieceId, u64)>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ClothInfo {
    vertices: usize,
    triangles: usize,
    colors: usize,
    pieces: usize,
    meshing: usize,
    failed: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ClothMotion {
    frames: u64,
    rms_speed: Option<f32>,
    max_speed: Option<f32>,
    at_rest: bool,
}

/// The pieces with a current mesh (piece, generation), and the counts of the others.
fn current_pieces(engine: &Engine) -> (Vec<(PieceId, u64)>, usize, usize) {
    let core = engine.core.borrow();
    let mut meshes = engine.meshes.borrow_mut();
    meshes.sync(&core);
    let cache = &meshes.cache;
    let (mut list, mut meshing, mut failed) = (Vec::new(), 0, 0);
    for piece in core.pieces() {
        let id = piece.id();
        if cache.current_mesh(id).is_some() {
            list.push((id, cache.generation(id)));
        } else if cache.state(id) == Some(MeshState::Failed) {
            failed += 1;
        } else {
            meshing += 1;
        }
    }
    (list, meshing, failed)
}

#[wasm_bindgen]
impl ViewportCanvas {
    /// Builds the cloth from the pieces' current meshes and shows it at its first position
    /// (hanging in front of the avatar from its two top corners). Pieces without a current mesh
    /// are left out. Throws an `Error` whose message is for the user if this GPU cannot run the
    /// solver.
    #[wasm_bindgen(js_name = buildCloth, unchecked_return_type = "ClothInfo")]
    pub fn build_cloth(&mut self, engine: &Engine) -> Result<JsValue, JsError> {
        let (_, meshing, failed) = current_pieces(engine);
        let core = engine.core.borrow();
        let meshes = engine.meshes.borrow();
        let cache = &meshes.cache;
        let pieces: Vec<ClothPiece<'_>> = core
            .pieces()
            .filter_map(|piece| {
                let mesh = cache.current_mesh(piece.id())?;
                Some(ClothPiece::hanging(
                    piece,
                    mesh,
                    cache.generation(piece.id()),
                ))
            })
            .collect();
        let built_from: Vec<(PieceId, u64)> =
            pieces.iter().map(|p| (p.piece, p.generation)).collect();
        let setup = ClothSetup::build(&pieces);
        drop(pieces);
        drop(meshes);
        drop(core);

        self.clear_cloth();
        self.sim.built_from = built_from;
        let info = ClothInfo {
            vertices: setup.vertex_count(),
            triangles: setup.triangle_count(),
            colors: setup.colors.len(),
            pieces: setup.pieces.len(),
            meshing,
            failed,
        };
        if !setup.is_empty() {
            let device = &self.gpu.device;
            if self.sim.pipelines.is_none() {
                self.sim.pipelines =
                    Some(ClothPipelines::new(device).map_err(|e| JsError::new(&e.to_string()))?);
            }
            let pipelines = self.sim.pipelines.as_ref().expect("made above");
            let mut cloth = GpuCloth::new(device, pipelines, setup, SimParams::INTERACTIVE)
                .map_err(|e| JsError::new(&e.to_string()))?;
            cloth.reset(device, &self.gpu.queue);
            self.renderer.set_cloth(
                device,
                Some(MeshBuffers {
                    positions: cloth.positions().clone(),
                    normals: cloth.normals().clone(),
                    indices: cloth.indices().clone(),
                    index_count: cloth.index_count(),
                }),
                self.palette.cloth,
            );
            self.sim.cloth = Some(cloth);
        }
        to_js(&info)
    }

    /// Whether the cloth matches the pieces' meshes (see `ClothSync`).
    #[wasm_bindgen(js_name = clothSync, unchecked_return_type = "ClothSync")]
    pub fn cloth_sync(&self, engine: &Engine) -> String {
        let (list, meshing, _) = current_pieces(engine);
        if meshing > 0 {
            "meshing"
        } else if list != self.sim.built_from {
            "rebuild"
        } else {
            "current"
        }
        .to_owned()
    }

    /// Removes the cloth.
    #[wasm_bindgen(js_name = clearCloth)]
    pub fn clear_cloth(&mut self) {
        self.sim.cloth = None;
        self.sim.built_from.clear();
        self.sim.rest.clear();
        self.sim.at_rest = false;
        self.sim.last = None;
        self.renderer
            .set_cloth(&self.gpu.device, None, self.palette.cloth);
    }

    #[wasm_bindgen(getter, js_name = hasCloth)]
    pub fn has_cloth(&self) -> bool {
        self.sim.cloth.is_some()
    }

    /// Simulates one frame (1/60 s) if the GPU finished the last one; returns true if it did.
    /// Draw with `render()` after it.
    #[wasm_bindgen(js_name = stepCloth)]
    pub fn step_cloth(&mut self) -> bool {
        let Some(cloth) = &mut self.sim.cloth else {
            return false;
        };
        if cloth.busy() {
            return false;
        }
        cloth.step(&self.gpu.device, &self.gpu.queue, 1);
        true
    }

    /// The cloth's frame count and the last motion reading (it picks up a reading that came
    /// back; never waits).
    #[wasm_bindgen(js_name = clothMotion, unchecked_return_type = "ClothMotion")]
    pub fn cloth_motion(&mut self) -> Result<JsValue, JsError> {
        let sim = &mut self.sim;
        let Some(cloth) = &mut sim.cloth else {
            return to_js(&ClothMotion {
                frames: 0,
                rms_speed: None,
                max_speed: None,
                at_rest: false,
            });
        };
        if let Some(motion) = cloth.motion() {
            sim.at_rest = sim.rest.observe(&motion, cloth.params().frame_time);
            sim.last = Some(motion);
        }
        to_js(&ClothMotion {
            frames: cloth.frames(),
            rms_speed: sim.last.map(|m| m.rms_speed),
            max_speed: sim.last.map(|m| m.max_speed),
            at_rest: sim.at_rest,
        })
    }

    /// Simulate again after the cloth came to rest (it stops again when it is still).
    #[wasm_bindgen(js_name = wakeCloth)]
    pub fn wake_cloth(&mut self) {
        self.sim.rest.clear();
        self.sim.at_rest = false;
    }

    /// Puts the cloth back at its first position, still.
    #[wasm_bindgen(js_name = resetCloth)]
    pub fn reset_cloth(&mut self) {
        self.wake_cloth();
        self.sim.last = None;
        if let Some(cloth) = &mut self.sim.cloth {
            cloth.reset(&self.gpu.device, &self.gpu.queue);
        }
    }

    // ---- For tests only (the browser test's GPU vs CPU check and timing); not used by the UI.

    /// Simulates `frames` frames in one submit, whether or not the GPU is busy (tests).
    #[wasm_bindgen(js_name = stepClothFrames)]
    pub fn step_cloth_frames(&mut self, frames: u32) {
        if let Some(cloth) = &mut self.sim.cloth {
            cloth.step(&self.gpu.device, &self.gpu.queue, frames);
        }
    }

    /// Reads the GPU positions back (tests): `vec4` per slot (x, y, z, 1), metres. It resolves
    /// when all the work submitted before is done.
    #[wasm_bindgen(js_name = readClothPositions, unchecked_return_type = "Promise<Float32Array>")]
    pub fn read_cloth_positions(&self) -> Promise {
        let Some(cloth) = &self.sim.cloth else {
            return Promise::resolve(&JsValue::from(Float32Array::new_with_length(0)));
        };
        let read = cloth.read_positions(&self.gpu.device, &self.gpu.queue);
        wasm_bindgen_futures::future_to_promise(async move {
            let bytes = read
                .await
                .map_err(|e| JsError::new(&format!("Cannot read the cloth: {e}")))?;
            let floats: Vec<f32> = bytemuck::pod_collect_to_vec(&bytes);
            Ok(Float32Array::from(&floats[..]).into())
        })
    }

    /// Runs the CPU reference from the cloth's first position for `frames` frames (tests):
    /// positions like `readClothPositions`.
    #[wasm_bindgen(js_name = clothReference)]
    pub fn cloth_reference(&self, frames: u32) -> Float32Array {
        let Some(cloth) = &self.sim.cloth else {
            return Float32Array::new_with_length(0);
        };
        let mut solver = CpuSolver::new(cloth.setup().clone(), *cloth.params());
        for _ in 0..frames {
            solver.frame();
        }
        let floats: Vec<f32> = solver.x.iter().flat_map(|p| [p.x, p.y, p.z, 1.0]).collect();
        Float32Array::from(&floats[..])
    }
}
