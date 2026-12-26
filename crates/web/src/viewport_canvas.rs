//! The 3D viewport canvas: a surface (WebGPU on the app's device, or WebGL2 on its own: ticket
//! 40), the orbit camera and the renderer. Like the 2D canvas, JavaScript gives it the size and the input and calls `render()`
//! in a `requestAnimationFrame` callback when something changed; it does not draw in a loop.
//!
//! The camera is UI state (not a command). Until the person moves it, it keeps the avatar framed
//! when the canvas size changes or the avatar loads.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use glam::DVec3;
use serde::Serialize;
use toile_render::camera::{Frame, OrbitCamera, ViewPreset};
use toile_render::{MeshData, ViewportPalette, ViewportRenderer, ViewportTarget};
use wasm_bindgen::prelude::*;

use crate::fit_map::FitSource;
use crate::gpu::{Gpu, GpuShared};
use crate::simulation::Simulation;
use crate::surface::{CanvasSurface, Use};
use crate::viewport_pieces::PlacedPieces;
use crate::{Engine, SharedMeshes, to_js};

#[wasm_bindgen(typescript_custom_section)]
const VIEWPORT_TYPES: &'static str = r#"
/** The 3D camera (UI state, not a command). Returned by ViewportCanvas.camera(). Metres, y up. */
export interface CameraSnapshot {
  /** Degrees around the vertical axis: 0 in front of the avatar, 90 at its left side, ±180 behind. */
  yaw: number;
  /** Degrees above (+) or below (−) the target. */
  pitch: number;
  /** Metres from the camera to the target. */
  distance: number;
  /** The point that the camera turns around and looks at, metres. */
  targetX: number;
  targetY: number;
  targetZ: number;
  /** The canvas content box, CSS px. */
  width: number;
  height: number;
  /** The canvas backing store, device px. */
  pixelWidth: number;
  pixelHeight: number;
}

/** The standard views. The names are the avatar's sides: "left" shows its left side. */
export type ViewPreset = "front" | "back" | "left" | "right";

/** The avatar after ViewportCanvas.setAvatar(). */
export interface AvatarInfo {
  vertexCount: number;
  triangleCount: number;
  /** Metres. */
  height: number;
}
"#;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct CameraSnapshot {
    yaw: f64,
    pitch: f64,
    distance: f64,
    target_x: f64,
    target_y: f64,
    target_z: f64,
    width: f64,
    height: f64,
    pixel_width: u32,
    pixel_height: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AvatarInfo {
    vertex_count: usize,
    triangle_count: usize,
    height: f32,
}

#[wasm_bindgen]
pub struct ViewportCanvas {
    pub(crate) gpu: Rc<GpuShared>,
    surface: CanvasSurface,
    pub(crate) renderer: ViewportRenderer,
    pub(crate) camera: OrbitCamera,
    pub(crate) palette: ViewportPalette,
    /// True after the person moved the camera; "Reset camera" clears it.
    moved: bool,
    /// The engine and its meshes: the placed pieces (ticket 14, `viewport_pieces.rs`).
    pub(crate) engine: Rc<RefCell<toile_engine::Engine>>,
    pub(crate) meshes: SharedMeshes,
    /// The kept drapes (the engine's): the trims of a garment under another one.
    pub(crate) drapes: crate::drapes::SharedDrapes,
    pub(crate) placed: PlacedPieces,
    /// The cloth (ticket 13, `simulation.rs`).
    pub(crate) sim: Simulation,
    /// The triangles the fit map's rest shape was made from (ticket 33, `fit_map.rs`).
    pub(crate) fit_source: Option<FitSource>,
    /// What the trims of the view were made from (v2 ticket 17, `trims.rs`).
    pub(crate) trim_key: Option<crate::trims::TrimKey>,
    /// How the garment under the cloth is drawn in the pictures (v2 ticket 34, `outfit.rs`):
    /// found at the framing of a picture, until the pictures end.
    pub(crate) under_covered: Option<toile_sim::under::Covered>,
    /// The avatar that the canvas shows (ticket 44, `avatar.rs`): its shape (picking, the cloth's
    /// test hooks) and its arrangement points (the placed pieces, the markers, the cloth). The
    /// default mannequin until `setAvatar` gives another.
    pub(crate) avatar: Arc<toile_avatar::Avatar>,
    /// The person that is drawn in place of the mannequin (v2 ticket 22, `person.rs`).
    pub(crate) person: Option<toile_avatar::person_mesh::PersonMesh>,
    /// The drape of the final pictures (v2 ticket 32, `studio.rs`).
    pub(crate) studio: crate::studio::StudioDrape,
    /// Set while the drape of the final pictures stands in place of the view's pieces, from the
    /// first picture to `endMockups`: the colorway it is dressed in.
    pub(crate) studio_shown: Option<Option<Vec<f64>>>,
    /// The finer cloth that a final picture is made of while it settles (`fine.rs`).
    pub(crate) fine: Option<Box<crate::fine::Fine>>,
}

#[wasm_bindgen]
impl ViewportCanvas {
    /// Draws the 3D scene on `canvas` with `gpu` (WebGPU: the same device as the 2D canvas;
    /// WebGL2: a device of the canvas's own context): the avatar and `engine`'s placed pieces.
    /// The canvas draws nothing until the first `resize`.
    #[wasm_bindgen(constructor)]
    pub fn new(
        gpu: &Gpu,
        engine: &Engine,
        canvas: web_sys::HtmlCanvasElement,
    ) -> Result<ViewportCanvas, JsError> {
        let (shared, surface) = gpu.for_canvas(canvas)?;
        let surface = CanvasSurface::new(&shared, surface, Use::CopyOrResolve)?;
        let renderer = ViewportRenderer::new(&shared.device, &shared.queue, surface.target_format);
        Ok(ViewportCanvas {
            gpu: shared,
            surface,
            renderer,
            camera: OrbitCamera::new(),
            palette: ViewportPalette::default(),
            moved: false,
            engine: engine.core.clone(),
            meshes: engine.meshes.clone(),
            drapes: engine.drapes.clone(),
            placed: PlacedPieces::default(),
            sim: Simulation::default(),
            fit_source: None,
            trim_key: None,
            under_covered: None,
            avatar: toile_avatar::Avatar::sample().clone(),
            person: None,
            studio: Default::default(),
            studio_shown: None,
            fine: None,
        })
    }

    /// Sets the canvas size: its CSS content box and its size in device pixels (from a
    /// ResizeObserver). The device size is clamped to the largest texture.
    pub fn resize(&mut self, css_width: f64, css_height: f64, pixel_width: u32, pixel_height: u32) {
        let max = self.gpu.device.limits().max_texture_dimension_2d;
        let pixels = [pixel_width.min(max), pixel_height.min(max)];
        self.camera.set_size([css_width, css_height], pixels);
        if !self.camera.has_area() {
            return;
        }
        self.surface.resize(&self.gpu, pixels);
        if !self.moved {
            self.camera.reset();
        }
    }

    /// Shows the avatar: its mesh as a glTF binary (`.glb`) file and `shape`, its shape and
    /// placement points (ticket 44): the bundled `mannequin.glb` and `defaultAvatarShape()`, or
    /// `avatarMesh(shape)` and `avatarShape(mannequin)`. The placed pieces, the placement points
    /// and the cloth follow its shape; another avatar drops the collision field (`setBody`).
    /// Throws an `Error` if the file or the shape cannot be read; then the scene does not change.
    #[wasm_bindgen(js_name = setAvatar, unchecked_return_type = "AvatarInfo")]
    pub fn set_avatar(&mut self, glb: &[u8], shape: &[u8]) -> Result<JsValue, JsError> {
        let mesh = toile_avatar::glb::read(glb).map_err(|e| JsError::new(&e.to_string()))?;
        let avatar = Arc::new(crate::avatar::avatar_of(shape)?);
        if avatar.measurements() != self.avatar.measurements() {
            // The placed pieces move with their points; a drag of one ends; the field is the old
            // avatar's.
            self.placed.invalidate();
            self.end_placement_drag();
            self.sim.forget_body();
        }
        self.avatar = avatar;
        // It was fitted to the avatar before; the renderer drops it with the new mesh.
        self.person = None;
        let bounds = mesh.bounds().expect("a mesh that reads has vertices");
        self.renderer.set_avatar(
            &self.gpu.device,
            Some(MeshData {
                positions: &mesh.positions,
                normals: &mesh.normals,
                indices: &mesh.indices,
            }),
            self.palette.avatar,
        );
        self.camera.set_home(Frame {
            min: bounds.min.as_dvec3(),
            max: bounds.max.as_dvec3(),
        });
        if !self.moved {
            self.camera.reset();
        }
        to_js(&AvatarInfo {
            vertex_count: mesh.vertex_count(),
            triangle_count: mesh.triangle_count(),
            height: bounds.size().y,
        })
    }

    /// Turns the camera around the target by a pointer movement in CSS pixels.
    #[wasm_bindgen(js_name = orbitBy)]
    pub fn orbit_by(&mut self, dx: f64, dy: f64) {
        self.camera.orbit_by(dx, dy);
        self.moved = true;
    }

    /// Moves the scene with the pointer, in CSS pixels.
    #[wasm_bindgen(js_name = panBy)]
    pub fn pan_by(&mut self, dx: f64, dy: f64) {
        self.camera.pan_by(dx, dy);
        self.moved = true;
    }

    /// Moves the camera closer (`factor` > 1) or farther; the point under (x, y) (CSS pixels from
    /// the top-left corner of the canvas) stays there.
    #[wasm_bindgen(js_name = zoomAt)]
    pub fn zoom_at(&mut self, x: f64, y: f64, factor: f64) {
        self.camera.zoom_at([x, y], factor);
        self.moved = true;
    }

    /// The front of the avatar, framed, a little from above.
    #[wasm_bindgen(js_name = resetCamera)]
    pub fn reset_camera(&mut self) {
        self.camera.reset();
        self.moved = false;
    }

    /// Looks at the avatar from one side, level. Keeps the target and the distance.
    #[wasm_bindgen(js_name = setView)]
    pub fn set_view(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "ViewPreset")] preset: &str,
    ) -> Result<(), JsError> {
        let preset = ViewPreset::from_name(preset)
            .ok_or_else(|| JsError::new(&format!("Unknown view: {preset}")))?;
        self.camera.set_view(preset);
        self.moved = true;
        Ok(())
    }

    /// The camera, and the canvas size.
    #[wasm_bindgen(unchecked_return_type = "CameraSnapshot")]
    pub fn camera(&self) -> Result<JsValue, JsError> {
        let target: DVec3 = self.camera.target();
        let [width, height] = self.camera.size();
        let [pixel_width, pixel_height] = self.camera.pixels();
        to_js(&CameraSnapshot {
            yaw: self.camera.yaw().to_degrees(),
            pitch: self.camera.pitch().to_degrees(),
            distance: self.camera.distance(),
            target_x: target.x,
            target_y: target.y,
            target_z: target.z,
            width,
            height,
            pixel_width,
            pixel_height,
        })
    }

    /// Brings what the renderer draws up to date, before a frame or a still (mockup.rs).
    pub(crate) fn update_scene(&mut self) {
        self.update_pieces();
        self.update_cloth();
        self.update_cloth_colors();
        self.update_trims();
        self.update_fit_map();
    }

    /// Draws one frame. Returns false if the canvas could not draw now (the surface must be
    /// configured again); then call it again in the next frame.
    pub fn render(&mut self) -> Result<bool, JsError> {
        if !self.camera.has_area() {
            return Ok(true);
        }
        // The pieces are those of the final pictures (studio.rs): the view draws after them.
        if self.studio_shown.is_some() {
            return Ok(false);
        }
        let Some(frame) = self.surface.frame(&self.gpu)? else {
            return Ok(false);
        };
        self.update_scene();
        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("viewport"),
            });
        let view = (!self.surface.copies).then(|| self.surface.target_view(&frame));
        let target = match &view {
            Some(view) => ViewportTarget::Resolve(view),
            None => ViewportTarget::Copy(&frame.texture),
        };
        self.renderer.render(
            &self.gpu.device,
            &self.gpu.queue,
            &mut encoder,
            target,
            &self.camera,
            &self.palette,
        );
        self.gpu.queue.submit([encoder.finish()]);
        self.gpu.queue.present(frame);
        Ok(true)
    }
}
