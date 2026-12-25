//! The 2D pattern canvas: a surface on a `<canvas>` (WebGPU, or WebGL2 without it: ticket 40),
//! the view (zoom and pan) and the renderer. JavaScript gives it the canvas size and the input, and calls `render()` in a
//! `requestAnimationFrame` callback when something changed; it does not draw in a loop.
//!
//! The canvas also keeps the UI state that it draws: the selection and the outline that the user
//! draws now (see `pattern_tools.rs` for that part of its API).

use std::cell::RefCell;
use std::rc::Rc;

use serde::Serialize;
use toile_engine::PieceId;
use toile_engine::draft::Draft;
use toile_engine::geometry::Rect;
use toile_render::grid::snap_step;
use toile_render::{Layer, Palette, PatternRenderer, StrokeStyle, Strokes, Theme, View};
use wasm_bindgen::prelude::*;

use crate::gpu::{Gpu, GpuShared};
use crate::surface::{CanvasSurface, Use};
use crate::{Engine, to_js};

/// The view as the app shows it. See `ViewSnapshot` in the TypeScript types.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ViewSnapshot {
    zoom: f64,
    scale: f64,
    origin_x: f64,
    origin_y: f64,
    width: f64,
    height: f64,
    pixel_width: u32,
    pixel_height: u32,
    grid_step: f64,
}

#[wasm_bindgen]
pub struct PatternCanvas {
    gpu: Rc<GpuShared>,
    pub(crate) engine: Rc<RefCell<toile_engine::Engine>>,
    surface: CanvasSurface,
    renderer: PatternRenderer,
    pub(crate) view: View,
    palette: Palette,
    /// True after the first "Zoom to fit" (when the canvas first has an area).
    fitted: bool,
    /// The selected pieces (UI state, not a command), sorted.
    pub(crate) selection: Vec<PieceId>,
    /// Changes with `selection`, so the pattern layer is made again.
    pub(crate) selection_version: u64,
    /// The drafting step that the canvas marks in place of the selection (`drafting.rs`).
    pub(crate) highlight: Option<crate::drafting::Highlight>,
    /// The outline that the user draws now with the Draw tool.
    pub(crate) draft: Draft,
    /// Changes with `draft`, so the overlay layer is made again.
    pub(crate) overlay_version: u64,
    pub(crate) preview: Option<toile_engine::Preview>,
    /// True if new points snap to the grid.
    pub(crate) snap: bool,
    /// The Select tool's state: the selected points and segments, the marquee and the drag (see
    /// `pattern_edit.rs`).
    pub(crate) edit: crate::pattern_edit::EditState,
    /// The selected seams and the Sew tool's state (see `pattern_sew.rs`).
    pub(crate) sew: crate::pattern_sew::SewState,
    /// The Internal line and Grainline tools' state (see `pattern_marks.rs`).
    pub(crate) marks: crate::pattern_marks::MarkState,
    /// The selected darts and pleats and the Dart tool's press (see `pattern_darts.rs`).
    pub(crate) darts: crate::pattern_darts::DartState,
    /// The engine's meshes, and whether the canvas shows them (Show mesh).
    meshes: crate::SharedMeshes,
    show_mesh: bool,
    show_nest: bool,
}

#[wasm_bindgen]
impl PatternCanvas {
    /// Draws `engine`'s pattern on `canvas` with `gpu` (WebGPU: the app's device; WebGL2: a
    /// device of the canvas's own context). The canvas draws nothing until the first `resize`.
    #[wasm_bindgen(constructor)]
    pub fn new(
        gpu: &Gpu,
        engine: &Engine,
        canvas: web_sys::HtmlCanvasElement,
    ) -> Result<PatternCanvas, JsError> {
        let (shared, surface) = gpu.for_canvas(canvas)?;
        let surface = CanvasSurface::new(&shared, surface, Use::Draw)?;
        let renderer = PatternRenderer::new(&shared.device, surface.target_format);
        Ok(PatternCanvas {
            gpu: shared,
            engine: engine.core.clone(),
            surface,
            renderer,
            view: View::new(),
            palette: Palette::for_theme(Theme::Light),
            fitted: false,
            selection: Vec::new(),
            selection_version: 0,
            highlight: None,
            draft: Draft::default(),
            overlay_version: 0,
            snap: true,
            edit: Default::default(),
            sew: Default::default(),
            marks: Default::default(),
            darts: Default::default(),
            preview: None,
            meshes: engine.meshes.clone(),
            show_mesh: false,
            show_nest: false,
        })
    }

    /// Sets the canvas size: its CSS content box and its size in device pixels (from a
    /// ResizeObserver). The device size is clamped to the largest texture. The view keeps its
    /// center and zoom; the first size with an area also does "Zoom to fit".
    pub fn resize(&mut self, css_width: f64, css_height: f64, pixel_width: u32, pixel_height: u32) {
        let max = self.gpu.device.limits().max_texture_dimension_2d;
        let pixels = [pixel_width.min(max), pixel_height.min(max)];
        self.view.set_size([css_width, css_height], pixels);
        if !self.view.has_area() {
            return;
        }
        self.surface.resize(&self.gpu, pixels);
        if !self.fitted {
            self.fitted = true;
            self.zoom_to_fit();
        }
    }

    /// Shows or hides the triangle meshes of the pieces (under the outlines). The canvas draws
    /// the meshes that the engine has; the app makes them (see `Engine.meshJobs`).
    #[wasm_bindgen(js_name = setShowMesh)]
    pub fn set_show_mesh(&mut self, show: bool) {
        self.show_mesh = show;
    }

    /// Shows or hides the nest view (v2 ticket 33): every size drawn over each other.
    #[wasm_bindgen(js_name = setShowNest)]
    pub fn set_show_nest(&mut self, show: bool) {
        self.show_nest = show;
        self.selection_version += 1;
    }

    /// The handle of a selected point in another size at (x, y) (CSS pixels), within `tolerance`
    /// CSS pixels: `[point, size]`, or `undefined`.
    #[wasm_bindgen(js_name = nestHit)]
    pub fn nest_hit(&self, x: f64, y: f64, tolerance: f64) -> Option<Vec<f64>> {
        if !self.show_nest {
            return None;
        }
        let engine = self.engine.borrow();
        let at = self.view.to_mm([x, y]);
        let tolerance = tolerance / self.view.scale();
        crate::pattern_nest::hit_nest(&engine, self.edit.points(), at, tolerance)
            .map(|(point, size)| vec![point.0 as f64, size as f64])
    }

    /// "dark" or "light".
    #[wasm_bindgen(js_name = setTheme)]
    pub fn set_theme(&mut self, theme: &str) -> Result<(), JsError> {
        let theme = match theme {
            "dark" => Theme::Dark,
            "light" => Theme::Light,
            _ => return Err(JsError::new(&format!("Unknown theme: {theme}"))),
        };
        self.palette = Palette::for_theme(theme);
        Ok(())
    }

    /// Moves the pattern by a pointer movement, in CSS pixels.
    #[wasm_bindgen(js_name = panBy)]
    pub fn pan_by(&mut self, dx: f64, dy: f64) {
        self.view.pan_by([dx, dy]);
    }

    /// Multiplies the zoom by `factor`; the pattern point at (x, y) (CSS pixels from the
    /// top-left corner of the canvas) stays there.
    #[wasm_bindgen(js_name = zoomAt)]
    pub fn zoom_at(&mut self, x: f64, y: f64, factor: f64) {
        self.view.zoom_at([x, y], factor);
    }

    /// Sets the zoom (1 is 100 %) around the center of the canvas.
    #[wasm_bindgen(js_name = setZoom)]
    pub fn set_zoom(&mut self, zoom: f64) {
        self.view.set_zoom_at(self.view.css_center(), zoom);
    }

    /// Shows all the pieces with their cutting lines, as large as possible.
    #[wasm_bindgen(js_name = zoomToFit)]
    pub fn zoom_to_fit(&mut self) {
        let engine = self.engine.borrow();
        let bounds = engine
            .pieces()
            .map(|piece| crate::pattern_allowance::fit_bounds(&engine, piece))
            .reduce(Rect::union);
        self.view.fit(bounds);
    }

    /// The zoom, and where the pattern is on the canvas.
    #[wasm_bindgen(unchecked_return_type = "ViewSnapshot")]
    pub fn view(&self) -> Result<JsValue, JsError> {
        let origin = self.view.to_css(Default::default());
        let [width, height] = self.view.size();
        let [pixel_width, pixel_height] = self.view.pixels();
        to_js(&ViewSnapshot {
            zoom: self.view.zoom(),
            scale: self.view.scale(),
            origin_x: origin[0],
            origin_y: origin[1],
            width,
            height,
            pixel_width,
            pixel_height,
            grid_step: snap_step(self.view.scale()),
        })
    }

    /// Draws one frame. Returns false if the canvas could not draw now (no size yet, or the
    /// surface must be configured again); then call it again in the next frame.
    pub fn render(&mut self) -> Result<bool, JsError> {
        if !self.view.has_area() {
            return Ok(true);
        }
        let Some(frame) = self.surface.frame(&self.gpu)? else {
            return Ok(false);
        };
        let target = self.surface.target_view(&frame);

        let (device, queue) = (&self.gpu.device, &self.gpu.queue);
        self.renderer.prepare(queue, &self.view, &self.palette);
        let engine = self.engine.borrow();
        // The meshes change when a mesh arrives, not with each edit: their own layer and key.
        let meshes = self.show_mesh.then(|| {
            let mut meshes = self.meshes.borrow_mut();
            meshes.sync(&engine);
            meshes
        });
        let mesh_key = meshes
            .as_ref()
            .map_or((0, 0), |meshes| (meshes.cache.version(), 1));
        self.renderer
            .update(device, queue, Layer::Mesh, mesh_key, |strokes| {
                if let Some(meshes) = &meshes {
                    meshes.draw(strokes);
                }
            });
        drop(meshes);
        let (selection, edit, sew, darts) = (&self.selection, &self.edit, &self.sew, &self.darts);
        let highlight = self.highlight.as_ref();
        let previews = self.preview.is_some();
        let nest =
            crate::pattern_nest::shows(&engine, self.show_nest) && highlight.is_none() && !previews;
        let pattern_key = (engine.revision(), self.selection_version);
        let fold_dash = crate::pattern_fold::dash_unit(&self.view);
        self.renderer
            .update(device, queue, Layer::Pattern, pattern_key, |strokes| {
                // Seam bands under the outlines, seam arrows over them (pattern_sew.rs). A
                // highlight (drafting.rs) shows with no seams and no selection.
                // The nest has its own thin lines: no cutting lines beside them.
                if nest {
                    crate::pattern_nest::draw_nest(strokes, &engine, edit.points());
                } else {
                    crate::pattern_allowance::draw_allowances(strokes, &engine, fold_dash);
                }
                if highlight.is_none() {
                    crate::pattern_sew::draw_seam_bands(strokes, &engine);
                }
                crate::pattern_fold::draw_fold_lines(strokes, &engine, fold_dash);
                crate::pattern_fold::draw_fold_angles(strokes, &engine, fold_dash);
                crate::pattern_darts::draw_darts(strokes, &engine, darts, fold_dash);
                match highlight {
                    Some(highlight) => {
                        let none = Default::default();
                        crate::pattern_edit::draw_pattern(strokes, &engine, &[], &none);
                        highlight.draw(strokes, &engine);
                    }
                    None => {
                        // Under a preview no selection: its color is that of the new outlines.
                        let none = Default::default();
                        let selection = if previews { &[][..] } else { selection };
                        let edit = if previews { &none } else { edit };
                        crate::pattern_edit::draw_pattern(strokes, &engine, selection, edit);
                        crate::pattern_sew::draw_seam_marks(strokes, &engine, sew);
                    }
                }
            });
        let (draft, line) = (&self.draft, &self.marks.line);
        let preview = &self.preview;
        let overlay_key = (self.overlay_version, engine.revision());
        self.renderer
            .update(device, queue, Layer::Overlay, overlay_key, |strokes| {
                sew.draw_overlay(strokes, &engine);
                draw_draft(strokes, draft);
                crate::pattern_marks::draw_line_draft(strokes, line, &engine);
                crate::pattern_darts::draw_dart_press(strokes, darts);
                edit.draw_marquee(strokes);
                if let Some(preview) = preview {
                    crate::pattern_preview::draw_preview(strokes, preview);
                }
            });
        drop(engine);

        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("pattern"),
            });
        {
            let [r, g, b, _] = self.palette.background.map(f64::from);
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("pattern"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a: 1.0 }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            self.renderer.draw(&mut pass);
        }
        self.gpu.queue.submit([encoder.finish()]);
        self.gpu.queue.present(frame);
        Ok(true)
    }
}

/// The outline that the user draws now: the placed lines, the rubber band to the pointer, and a
/// handle on each point and at the pointer. The first point gets a large handle when a click
/// there closes the outline.
fn draw_draft(strokes: &mut Strokes, draft: &Draft) {
    if let Some(path) = draft.path() {
        strokes.path(&path, StrokeStyle::Outline);
    }
    if let Some((from, to)) = draft.rubber_band()
        && from != to
    {
        strokes.line(from, to, StrokeStyle::Draft);
    }
    for (index, &point) in draft.points().iter().enumerate() {
        strokes.handle(point, index == 0 && draft.closing());
    }
    if let Some(cursor) = draft.cursor()
        && !draft.closing()
        && draft.points().last() != Some(&cursor)
    {
        strokes.handle(cursor, false);
    }
}
