//! A WebGPU surface on a `<canvas>`: its configuration, size and frames. The 3D viewport uses it;
//! `PatternCanvas` has the same code inline from ticket 02 and can move to this type later.

use wasm_bindgen::prelude::*;

use crate::gpu::GpuShared;

pub(crate) struct CanvasSurface {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    /// The *Srgb twin of the canvas format, that the renderer draws in (then copies the bytes
    /// into the canvas texture).
    pub(crate) target_format: wgpu::TextureFormat,
}

impl CanvasSurface {
    pub(crate) fn new(
        gpu: &GpuShared,
        canvas: web_sys::HtmlCanvasElement,
    ) -> Result<Self, JsError> {
        let surface = canvas_surface(&gpu.instance, canvas)?;
        let capabilities = surface.get_capabilities(&gpu.adapter);
        // The browser's preferred format is first: bgra8unorm or rgba8unorm. The canvas cannot
        // be *-srgb; the renderer copies an *-srgb texture into it.
        let format = capabilities
            .formats
            .first()
            .copied()
            .unwrap_or(wgpu::TextureFormat::Bgra8Unorm);
        let target_format = format.add_srgb_suffix();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_DST,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: 0,
            height: 0,
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            // The canvas paints every pixel: no blending with the page.
            alpha_mode: wgpu::CompositeAlphaMode::Opaque,
            view_formats: Vec::new(),
        };
        Ok(Self {
            surface,
            config,
            target_format,
        })
    }

    /// Configures the surface for a new size (device px, already clamped). Nothing for 0 × 0.
    pub(crate) fn resize(&mut self, gpu: &GpuShared, pixels: [u32; 2]) {
        if pixels.contains(&0) || (self.config.width, self.config.height) == (pixels[0], pixels[1])
        {
            return;
        }
        self.config.width = pixels[0];
        self.config.height = pixels[1];
        self.surface.configure(&gpu.device, &self.config);
    }

    /// The next frame, or `Ok(None)` if the canvas cannot draw now (the surface is configured
    /// again; try in the next frame).
    pub(crate) fn frame(
        &mut self,
        gpu: &GpuShared,
    ) -> Result<Option<wgpu::SurfaceTexture>, JsError> {
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&gpu.device, &self.config);
                return Ok(None);
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(None);
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err(JsError::new("The canvas texture is not valid."));
            }
        };
        Ok(Some(frame))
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
