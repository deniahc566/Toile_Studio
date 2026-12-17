//! A surface on a `<canvas>`: its configuration, size and frames, for the 2D pattern and the 3D
//! view, on WebGPU or WebGL2 (ticket 40).
//!
//! The renderers draw linear colors into an *Srgb target. How a frame gets there:
//! - WebGPU: a canvas cannot be *Srgb. The 2D view draws into an *Srgb view of the canvas texture
//!   (`view_formats`); the 3D view resolves into its own *Srgb texture and copies it into the
//!   canvas texture (`COPY_DST`; see `toile_render::viewport`).
//! - WebGL2: wgpu's GL backend has no view formats and no copies into the canvas texture, but its
//!   canvas texture can be *Srgb (it encodes the colors when it shows the frame). Both views draw
//!   into it as it is.

use wasm_bindgen::prelude::*;

use crate::gpu::{Api, GpuShared};

/// What the renderer does with the canvas texture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Use {
    /// It draws into it (the 2D view).
    Draw,
    /// It copies a finished frame into it if it can, else it resolves into it (the 3D view).
    CopyOrResolve,
}

pub(crate) struct CanvasSurface {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    /// The *Srgb format that the renderer draws in: the canvas format's *Srgb twin.
    pub(crate) target_format: wgpu::TextureFormat,
    /// True if the renderer copies its frame into the canvas texture (`COPY_DST`).
    pub(crate) copies: bool,
}

impl CanvasSurface {
    pub(crate) fn new(
        gpu: &GpuShared,
        surface: wgpu::Surface<'static>,
        usage: Use,
    ) -> Result<Self, JsError> {
        let capabilities = surface.get_capabilities(&gpu.adapter);
        // The browser's preferred format is first: bgra8unorm or rgba8unorm (WebGPU), rgba8unorm
        // (WebGL2, with rgba8unorm-srgb after it).
        let format = capabilities
            .formats
            .first()
            .copied()
            .ok_or_else(|| JsError::new("The canvas has no texture format."))?;
        let target_format = format.add_srgb_suffix();
        let (format, view_formats, usages) = match (gpu.api, usage) {
            (Api::WebGpu, Use::Draw) => (
                format,
                vec![target_format],
                wgpu::TextureUsages::RENDER_ATTACHMENT,
            ),
            (Api::WebGpu, Use::CopyOrResolve) => (
                format,
                Vec::new(),
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_DST,
            ),
            (Api::WebGl2, _) => {
                if !capabilities.formats.contains(&target_format) {
                    return Err(JsError::new(&format!(
                        "The WebGL2 canvas has no {target_format:?} format."
                    )));
                }
                (
                    target_format,
                    Vec::new(),
                    wgpu::TextureUsages::RENDER_ATTACHMENT,
                )
            }
        };
        let config = wgpu::SurfaceConfiguration {
            usage: usages,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: 0,
            height: 0,
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            // The canvas paints every pixel: no blending with the page.
            alpha_mode: wgpu::CompositeAlphaMode::Opaque,
            view_formats,
        };
        Ok(Self {
            copies: usages.contains(wgpu::TextureUsages::COPY_DST),
            surface,
            config,
            target_format,
        })
    }

    /// The canvas size in device px (0 × 0 before the first `resize`).
    pub(crate) fn size(&self) -> [u32; 2] {
        [self.config.width, self.config.height]
    }

    /// Configures the surface for a new size (device px, already clamped). Nothing for 0 × 0.
    pub(crate) fn resize(&mut self, gpu: &GpuShared, pixels: [u32; 2]) {
        if pixels.contains(&0) || self.size() == pixels {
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

    /// The *Srgb view of a frame's texture that the renderer draws (or resolves) into.
    pub(crate) fn target_view(&self, frame: &wgpu::SurfaceTexture) -> wgpu::TextureView {
        frame.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(self.target_format),
            ..Default::default()
        })
    }
}
