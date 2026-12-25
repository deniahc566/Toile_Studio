//! A final picture (v2 ticket 32): the drape as it is (or a finer one, [`crate::fine`]), with the
//! thickness of its edges, drawn by the renderer's studio (`toile_render::studio`) one sample at a
//! time. The view, its cloth and its camera do not change.
//!
//! JavaScript (app/src/mockup/) keeps the drape with `studioDrape`, then calls `renderFinal` for
//! each sample of each picture and waits for it.

use std::cell::RefCell;
use std::rc::Rc;

use js_sys::Promise;
use toile_render::Still;
use toile_sim::{ClothSetup, ClothState};
use wasm_bindgen::prelude::*;

use crate::drape_stills::{draped_pieces, drawn_pieces};
use crate::hem::thicken;
use crate::mockup::{MockupRead, worn_of};
use crate::{Engine, ViewportCanvas};

/// The drape that the final pictures show.
pub(crate) type StudioDrape = Rc<RefCell<Option<(ClothSetup, ClothState)>>>;

#[wasm_bindgen]
impl ViewportCanvas {
    /// Keeps the drape of the cloth as it is now for the final pictures. Resolves to true, or
    /// false without a cloth.
    #[wasm_bindgen(js_name = studioDrape, unchecked_return_type = "Promise<boolean>")]
    pub fn studio_drape(&mut self) -> Promise {
        self.keep_cloth(self.studio.clone())
    }

    /// Draws the next sample of a final picture of `size` × `size` pixels, of `samples` samples in
    /// the light set-up `light`; `view`, `avatar`, `background` and `colorway` as `renderMockup`
    /// takes them, the same for every sample of a picture. Poll the result before the next call:
    /// it gives no bytes until the last sample, then the picture's pixels.
    #[wasm_bindgen(js_name = renderFinal)]
    #[allow(clippy::too_many_arguments)]
    pub fn render_final(
        &mut self,
        engine: &Engine,
        size: u32,
        view: &[f64],
        avatar: bool,
        background: Option<Vec<u8>>,
        colorway: Option<Vec<f64>>,
        light: u32,
        samples: u32,
    ) -> Result<MockupRead, JsError> {
        let (size, camera) = self.still_camera(size, view)?;
        let worn = colorway.map(worn_of).unwrap_or_default();
        // The avatar and the images first: the drape below replaces the view's pieces.
        self.update_scene();
        {
            let core = engine.core.borrow();
            let drape = self.studio.borrow();
            let (setup, state) = drape
                .as_ref()
                .ok_or_else(|| JsError::new("No drape is kept."))?;
            let pieces = draped_pieces(&core, setup, state);
            let mut drawn = drawn_pieces(&core, &pieces, &worn);
            for (piece, drawn) in pieces.iter().zip(&mut drawn) {
                thicken(piece, drawn);
            }
            drop(drape);
            self.show_drape(&core, &pieces, &drawn);
        }
        let device = &self.gpu.device;
        if self
            .renderer
            .studio_progress()
            .is_none_or(|(done, _)| done == 0)
        {
            self.renderer.studio_begin(device, size, samples, light);
        }
        let still = Still {
            size,
            avatar,
            cloth: false,
            background: background.and_then(|c| c.try_into().ok()),
        };
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("studio"),
        });
        let picture = self.renderer.studio_step(
            device,
            &self.gpu.queue,
            &mut encoder,
            &camera,
            &self.palette,
            &still,
        );
        let last = picture.is_some();
        let buffer = picture.unwrap_or_else(|| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("studio sample"),
                size: 4,
                usage: wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            })
        });
        let read = self.read_after(encoder, &buffer, size, last);
        self.drop_drape();
        Ok(read)
    }
}

#[wasm_bindgen]
impl ViewportCanvas {
    /// False if this browser's GPU cannot make final pictures (no render into 16-bit float
    /// textures, which a WebGL2 device may lack).
    #[wasm_bindgen(getter, js_name = studioSupported)]
    pub fn studio_supported(&self) -> bool {
        let features = self
            .gpu
            .adapter
            .get_texture_format_features(wgpu::TextureFormat::Rgba16Float);
        features
            .allowed_usages
            .contains(wgpu::TextureUsages::RENDER_ATTACHMENT)
            && features
                .flags
                .contains(wgpu::TextureFormatFeatureFlags::BLENDABLE)
    }
}
