//! The fit map in the 3D view (ticket 33): `setFitMap(true)` colors the cloth by its strain.
//!
//! The renderer computes the strain on the GPU in each frame it draws (`toile_render::fit_map`:
//! a compute pass on the solver's position buffer, before the render pass), so the map follows
//! the cloth while it runs, rests and is dragged, and nothing is read back. It needs the cloth's
//! rest shape once per cloth: [`ViewportCanvas::update_fit_map`] (in each `render()`) gives it
//! the triangles' inverse rest shapes and each slot's triangles from the cloth's `ClothSetup`
//! after the cloth is built (`ViewportRenderer::set_cloth` drops them), or when the setup's
//! triangles are not the ones it gave.
//!
//! `fitMapScale()` gives the app the levels and the scale of the legend (`toile_render::
//! FIT_SCALE`, the one table). The CPU reference is `toile_sim::strain`; the test hooks below
//! compare the two (`browser-test-fit.mjs`).
//!
//! Without WebGPU (ticket 41) there is no kernel: the cloth is on the CPU, and the page computes
//! the strain of the frame it draws with `toile_sim::strain` (the reference itself, the cloth's
//! slot-to-triangle adjacency made once) and gives it to the renderer
//! (`ViewportRenderer::set_fit_strains`), only when the positions changed.

use glam::{DVec2, DVec3, Vec3};
use js_sys::{Float32Array, Promise};
use serde::Serialize;
use toile_render::{FIT_SCALE, FitClothData, FitTriangle, StrainCloth};
use toile_sim::gpu::{Readback, vec3_positions, vec4_positions};
use toile_sim::lab::{grain, piece, strip};
use toile_sim::strain::{slot_strains, stretch_limit, triangle_adjacency};
use toile_sim::{ClothSetup, Fabric};
use wasm_bindgen::prelude::*;
use wgpu::util::DeviceExt;

use crate::cloth::Cloth;
use crate::{ViewportCanvas, to_js};

#[wasm_bindgen(typescript_custom_section)]
const FIT_MAP_TYPES: &'static str = r#"
/** The fit levels and the color scale of the fit map (ticket 33), in % of strain. Returned by fitMapScale(). */
export interface FitMapScale {
  /** The strain where "tight" starts: below it the cloth fits. */
  tight: number;
  /** The strain where "over" (too tight) starts. */
  over: number;
  /** The strain at the top of the color scale (map-4); 0 % is map-0, the other map colors evenly between. */
  max: number;
  /** For a fabric with a stretch limit (a knit): the same three in % of the limit that is used. */
  knitTight: number;
  knitOver: number;
  knitMax: number;
  /** A knit's value in the strains is this plus its share of the limit. */
  knitOffset: number;
  /** The number of values under the legend's scale. */
  ticks: number;
}

/** What the fit map draws (readClothFit; tests): the strain of each slot, %, and the positions it is of (vec4 per slot, metres). */
export interface ClothFit {
  positions: Float32Array;
  strains: Float32Array;
}

/** The fit map's strain of a test strip on the GPU and on the CPU reference (fitMapStrip; tests). */
export interface FitMapStrip {
  slots: number;
  /** The strain of a uniform stretch: the larger of the warp and the weft stretch, %. */
  expected: number;
  /** The strain of each slot, %. */
  gpu: number[];
  cpu: number[];
}
"#;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct FitMapScale {
    tight: f32,
    over: f32,
    max: f32,
    ticks: u32,
    knit_tight: f32,
    knit_over: f32,
    knit_max: f32,
    knit_offset: f32,
}

#[derive(Debug, Serialize)]
struct FitMapStrip {
    slots: usize,
    expected: f32,
    gpu: Vec<f32>,
    cpu: Vec<f32>,
}

/// The fit levels and the color scale of the fit map (ticket 33), for the legend.
#[wasm_bindgen(js_name = fitMapScale, unchecked_return_type = "FitMapScale")]
pub fn fit_map_scale() -> Result<JsValue, JsError> {
    to_js(&FitMapScale {
        tight: FIT_SCALE.tight,
        over: FIT_SCALE.over,
        max: FIT_SCALE.max,
        ticks: FIT_SCALE.ticks,
        knit_tight: FIT_SCALE.knit_tight,
        knit_over: FIT_SCALE.knit_over,
        knit_max: FIT_SCALE.knit_max,
        knit_offset: toile_sim::strain::KNIT_OFFSET,
    })
}

/// The strain kernel's input for a cloth: its triangles and each slot's triangles.
fn fit_data(setup: &ClothSetup) -> (Vec<FitTriangle>, Vec<u32>) {
    let triangles = setup
        .triangles
        .iter()
        .map(|t| FitTriangle {
            v: [t.v[0], t.v[1], t.v[2], stretch_limit(t).to_bits()],
            dm_inv: t.dm_inv,
        })
        .collect();
    (triangles, triangle_adjacency(setup))
}

/// Which triangles the map's rest shape was made from (their place in memory and count).
pub(crate) type FitSource = (usize, usize);

fn source(setup: &ClothSetup) -> FitSource {
    (setup.triangles.as_ptr() as usize, setup.triangles.len())
}

impl ViewportCanvas {
    /// Gives the renderer the cloth's rest shape for the map if it needs it (call it before each
    /// `render`): after the cloth was built, or if the cloth's triangles changed.
    pub(crate) fn update_fit_map(&mut self) {
        if !self.renderer.fit_map() {
            return;
        }
        if let Some(Cloth::Cpu(cloth)) = &mut self.sim.cloth {
            if let Some(strains) = cloth.new_strains() {
                self.renderer
                    .set_fit_strains(&self.gpu.device, &self.gpu.queue, strains);
            }
            return;
        }
        self.give_fit_cloth();
    }

    /// Gives the renderer the cloth's rest shape if it has none or another one (also when the
    /// map is off). Returns false without a cloth.
    fn give_fit_cloth(&mut self) -> bool {
        let Some(setup) = self.sim.cloth_setup() else {
            return false;
        };
        let now = source(setup);
        if self.renderer.fit_cloth().is_some() && self.fit_source == Some(now) {
            return true;
        }
        let (triangles, adjacency) = fit_data(setup);
        self.renderer.set_fit_cloth(
            &self.gpu.device,
            Some(FitClothData {
                triangles: &triangles,
                adjacency: &adjacency,
            }),
        );
        self.fit_source = Some(now);
        self.renderer.fit_cloth().is_some()
    }
}

#[wasm_bindgen]
impl ViewportCanvas {
    /// Shows the fit map on the cloth (ticket 33), or the fabric colors. Draw with `render()`.
    #[wasm_bindgen(js_name = setFitMap)]
    pub fn set_fit_map(&mut self, on: bool) {
        self.renderer.set_fit_map(on);
    }

    #[wasm_bindgen(getter, js_name = fitMap)]
    pub fn fit_map(&self) -> bool {
        self.renderer.fit_map()
    }

    // ---- For tests only (the browser test's GPU vs CPU check); not used by the UI.

    /// What the fit map draws (tests): the strain of each slot (%) and the positions it is of
    /// (`vec4` per slot, as `readClothPositions`). With WebGPU the kernel runs on the solver's
    /// positions now and both come back in one readback; without it (ticket 41) both are the
    /// page's: the positions that the view shows and the strains last made of them for the map.
    /// Empty without a cloth.
    #[wasm_bindgen(js_name = readClothFit, unchecked_return_type = "Promise<ClothFit>")]
    pub fn read_cloth_fit(&mut self) -> Promise {
        if !self.gpu.cpu_solver() {
            // The kernel's rest shape (with WebGPU).
            self.give_fit_cloth();
        }
        let Some(cloth) = &self.sim.cloth else {
            return Promise::resolve(&cloth_fit(&[], &[]));
        };
        let read = cloth.read_fit(&self.gpu, self.renderer.fit_cloth());
        wasm_bindgen_futures::future_to_promise(async move {
            let (positions, strains) = read
                .await
                .map_err(|e| JsError::new(&format!("Cannot read the fit map: {e}")))?;
            Ok(cloth_fit(&positions, &strains))
        })
    }

    /// The CPU reference's strain of each slot of the cloth at `positions` (as
    /// `readClothPositions`; tests), %.
    #[wasm_bindgen(js_name = clothStrainReference)]
    pub fn cloth_strain_reference(&self, positions: &[f32]) -> Float32Array {
        let Some(setup) = self.sim.cloth_setup() else {
            return Float32Array::new_with_length(0);
        };
        let x = vec3_positions(bytemuck::cast_slice(positions));
        if x.len() != setup.vertex_count() {
            return Float32Array::new_with_length(0);
        }
        Float32Array::from(&slot_strains(setup, &x)[..])
    }

    /// Where the cloth's slots at `positions` (as `readClothPositions`) are on the canvas
    /// (tests): per slot x and y in CSS px from its top-left corner and the distance to the eye
    /// in metres (NaN behind the camera).
    #[wasm_bindgen(js_name = clothScreenPoints)]
    pub fn cloth_screen_points(&self, positions: &[f32]) -> Float32Array {
        let eye = self.camera.eye();
        let floats: Vec<f32> = vec3_positions(bytemuck::cast_slice(positions))
            .iter()
            .flat_map(|p| {
                let p = p.as_dvec3();
                match self.camera.project(p) {
                    Some(([x, y], _)) => [x as f32, y as f32, p.distance(eye) as f32],
                    None => [f32::NAN; 3],
                }
            })
            .collect();
        Float32Array::from(&floats[..])
    }

    /// A known stretched strip (tests): a 200 × 40 mm strip, 10 mm edges, its warp at
    /// `grain_degrees` from the pattern's y axis, stretched by `warp` and `weft` % along its
    /// threads and turned in 3D; with `ramp` the warp stretch grows along the warp from 0 to
    /// `warp` %. The strain kernel of the fit map on the GPU and the CPU reference on the same
    /// positions. Does not touch the cloth. Rejects without compute shaders (WebGL2).
    #[wasm_bindgen(js_name = fitMapStrip, unchecked_return_type = "Promise<FitMapStrip>")]
    pub fn fit_map_strip(&self, warp: f64, weft: f64, grain_degrees: f64, ramp: bool) -> Promise {
        let Some(kernel) = self.renderer.strain_pipeline() else {
            return Promise::reject(&JsError::new("The fit map's kernel needs WebGPU.").into());
        };
        let mesh = strip(DVec2::X, 0.0, 200.0, 40.0, &[], 10.0);
        let (w, f) = grain(grain_degrees);
        let at = |p: &toile_engine::geometry::Point| DVec2::new(p.x, p.y);
        let along: Vec<f64> = mesh.positions.iter().map(|p| at(p).dot(w)).collect();
        let low = along.iter().copied().fold(f64::INFINITY, f64::min);
        let high = along.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let (ew, ef) = (warp / 100.0, weft / 100.0);
        let turn = glam::DQuat::from_euler(glam::EulerRot::YXZ, 0.7, -0.4, 0.2);
        let positions: Vec<Vec3> = mesh
            .positions
            .iter()
            .map(|p| {
                let (u, v) = (at(p).dot(w), at(p).dot(f));
                let u = if ramp {
                    // The stretch grows from 0 at `low` to `ew` at `high`.
                    u + ew * (u - low).powi(2) / (2.0 * (high - low).max(1.0))
                } else {
                    u * (1.0 + ew)
                };
                let q = (w * u + f * v * (1.0 + ef)) * 1.0e-3;
                (turn * DVec3::new(q.x, -q.y, 0.0) + DVec3::new(0.0, 1.2, 0.3)).as_vec3()
            })
            .collect();
        let setup = ClothSetup::build(&[piece(
            &mesh,
            Fabric::default(),
            (w, f),
            positions,
            Vec::new(),
        )]);
        // Slot order: the setup renumbers the mesh's vertices.
        let x = setup.positions.clone();
        let cpu = slot_strains(&setup, &x);
        let device = &self.gpu.device;
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("fit map strip"),
            contents: bytemuck::cast_slice(&vec4_positions(&x)),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let (triangles, adjacency) = fit_data(&setup);
        let fit = StrainCloth::new(
            device,
            kernel,
            &buffer,
            FitClothData {
                triangles: &triangles,
                adjacency: &adjacency,
            },
        );
        let read = run_and_read(device, &self.gpu.queue, &fit);
        // Uniform: every triangle has it; ramp: the largest, at the far end.
        let expected = warp.max(weft) as f32;
        wasm_bindgen_futures::future_to_promise(async move {
            // The strip's buffers stay until the read is back.
            let _buffers = (buffer, fit);
            let bytes = read
                .await
                .map_err(|e| JsError::new(&format!("Cannot read the strain: {e}")))?;
            to_js(&FitMapStrip {
                slots: cpu.len(),
                expected,
                gpu: bytemuck::pod_collect_to_vec(&bytes),
                cpu,
            })
            .map_err(JsValue::from)
        })
    }
}

/// Runs the strain kernel of `fit`, then reads the strains back (one submit).
fn run_and_read(device: &wgpu::Device, queue: &wgpu::Queue, fit: &StrainCloth) -> Readback {
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("fit map"),
    });
    fit.encode(&mut encoder);
    Readback::after(
        device,
        queue,
        encoder,
        &[(fit.strains(), (fit.count() * 4) as u64)],
    )
}

/// The `ClothFit` of positions and their strains.
fn cloth_fit(positions: &[Vec3], strains: &[f32]) -> JsValue {
    let fit = js_sys::Object::new();
    let positions = Float32Array::from(bytemuck::cast_slice(&vec4_positions(positions)));
    let _ = js_sys::Reflect::set(&fit, &"positions".into(), &positions);
    let _ = js_sys::Reflect::set(&fit, &"strains".into(), &Float32Array::from(strains));
    fit.into()
}
