//! The 2D pattern canvas: a WebGPU surface on a `<canvas>`, the view (zoom and pan) and the
//! renderer. JavaScript gives it the canvas size and the input, and calls `render()` in a
//! `requestAnimationFrame` callback when something changed; it does not draw in a loop.

use std::cell::RefCell;
use std::rc::Rc;

use serde::Serialize;
use toile_engine::geometry::{Path, Rect};
use toile_render::{Palette, PatternRenderer, Theme, View};
use wasm_bindgen::prelude::*;

use crate::gpu::{Gpu, GpuShared};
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
}

#[wasm_bindgen]
pub struct PatternCanvas {
    gpu: Rc<GpuShared>,
    engine: Rc<RefCell<toile_engine::Engine>>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    /// The *Srgb view of the canvas texture that the renderer draws to.
    target_format: wgpu::TextureFormat,
    renderer: PatternRenderer,
    view: View,
    palette: Palette,
    /// True after the first "Zoom to fit" (when the canvas first has an area).
    fitted: bool,
}

#[wasm_bindgen]
impl PatternCanvas {
    /// Draws `engine`'s pattern on `canvas` with `gpu`'s device. The canvas draws nothing
    /// until the first `resize`.
    #[wasm_bindgen(constructor)]
    pub fn new(
        gpu: &Gpu,
        engine: &Engine,
        canvas: web_sys::HtmlCanvasElement,
    ) -> Result<PatternCanvas, JsError> {
        let shared = gpu.shared.clone();
        let surface = canvas_surface(&shared.instance, canvas)?;
        let capabilities = surface.get_capabilities(&shared.adapter);
        // The browser's preferred format is first: bgra8unorm or rgba8unorm. The canvas cannot
        // be *-srgb, but a texture view of it can.
        let format = capabilities
            .formats
            .first()
            .copied()
            .unwrap_or(wgpu::TextureFormat::Bgra8Unorm);
        let target_format = format.add_srgb_suffix();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: 0,
            height: 0,
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            // The canvas paints every pixel: no blending with the page.
            alpha_mode: wgpu::CompositeAlphaMode::Opaque,
            view_formats: vec![target_format],
        };
        let renderer = PatternRenderer::new(&shared.device, target_format);
        Ok(PatternCanvas {
            gpu: shared,
            engine: engine.core.clone(),
            surface,
            config,
            target_format,
            renderer,
            view: View::new(),
            palette: Palette::for_theme(Theme::Dark),
            fitted: false,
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
        if (self.config.width, self.config.height) != (pixels[0], pixels[1]) {
            self.config.width = pixels[0];
            self.config.height = pixels[1];
            self.surface.configure(&self.gpu.device, &self.config);
        }
        if !self.fitted {
            self.fitted = true;
            self.zoom_to_fit();
        }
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

    /// Shows all the pieces, as large as possible.
    #[wasm_bindgen(js_name = zoomToFit)]
    pub fn zoom_to_fit(&mut self) {
        let engine = self.engine.borrow();
        let bounds = engine
            .piece_outlines()
            .map(Path::bounds)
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
        })
    }

    /// Draws one frame. Returns false if the canvas could not draw now (no size yet, or the
    /// surface must be configured again); then call it again in the next frame.
    pub fn render(&mut self) -> Result<bool, JsError> {
        if !self.view.has_area() {
            return Ok(true);
        }
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.gpu.device, &self.config);
                return Ok(false);
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(false);
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err(JsError::new("The canvas texture is not valid."));
            }
        };
        let target = frame.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(self.target_format),
            ..Default::default()
        });

        let engine = self.engine.borrow();
        self.renderer.prepare(
            &self.gpu.device,
            &self.gpu.queue,
            &self.view,
            &self.palette,
            engine.revision(),
            engine.piece_outlines(),
        );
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

/// A surface on `canvas`. Canvases are only in the browser (wasm32); native builds (clippy,
/// `cargo test`) compile this crate without them.
#[cfg(target_arch = "wasm32")]
fn canvas_surface(
    instance: &wgpu::Instance,
    canvas: web_sys::HtmlCanvasElement,
) -> Result<wgpu::Surface<'static>, JsError> {
    instance
        .create_surface(wgpu::SurfaceTarget::Canvas(canvas))
        .map_err(|e| JsError::new(&format!("The canvas cannot use WebGPU: {e}")))
}

#[cfg(not(target_arch = "wasm32"))]
fn canvas_surface(
    _instance: &wgpu::Instance,
    _canvas: web_sys::HtmlCanvasElement,
) -> Result<wgpu::Surface<'static>, JsError> {
    Err(JsError::new("Canvases need the browser (wasm32)."))
}
