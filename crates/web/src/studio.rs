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

use crate::drape_stills::{draped_pieces, drawn_pieces, middle_of};
use glam::Vec3;

use crate::hem::{covering, puff, thicken};
use crate::mockup::{MockupRead, worn_of};
use crate::trims::flat_spots;
use crate::{Engine, ViewportCanvas};

/// The samples that are drawn between two waits for the GPU.
const BATCH: u32 = 8;

/// The drape that the final pictures show.
pub(crate) type StudioDrape = Rc<RefCell<Option<(ClothSetup, ClothState)>>>;

#[wasm_bindgen]
impl ViewportCanvas {
    /// Keeps the drape of the cloth as it is now for the final pictures. Resolves to true, or
    /// false without a cloth.
    #[wasm_bindgen(js_name = studioDrape, unchecked_return_type = "Promise<boolean>")]
    pub fn studio_drape(&mut self) -> Promise {
        self.drop_drape();
        self.keep_cloth(self.studio.clone())
    }

    /// Draws the next samples of a final picture of `size` × `size` pixels, of `samples` samples
    /// in the light set-up `light`; `view`, `avatar`, `background` and `colorway` as
    /// `renderMockup` takes them and `gradient` to shade the background, the same for every call
    /// of a picture. Wait for the result before the next call: its `done` says how many samples
    /// are drawn, and it gives no bytes until all are, then the picture's pixels.
    #[wasm_bindgen(js_name = renderFinal)]
    #[allow(clippy::too_many_arguments)]
    pub fn render_final(
        &mut self,
        engine: &Engine,
        size: u32,
        view: &[f64],
        avatar: bool,
        background: Option<Vec<u8>>,
        gradient: bool,
        colorway: Option<Vec<f64>>,
        light: u32,
        samples: u32,
    ) -> Result<MockupRead, JsError> {
        let (size, camera) = self.still_camera(size, view)?;
        if self
            .renderer
            .studio_progress()
            .is_none_or(|(done, _)| done == 0)
        {
            // The drape is made once for all the pictures of a colorway: only the camera moves.
            if self.studio_shown.as_ref() != Some(&colorway) {
                let worn = colorway.clone().map(worn_of).unwrap_or_default();
                // The avatar and the images first: the drape below replaces the view's pieces,
                // until the pictures end (the view does not draw meanwhile).
                self.update_scene();
                let core = engine.core.borrow();
                let core = core.sized();
                let drape = self.studio.borrow();
                let (setup, state) = drape
                    .as_ref()
                    .ok_or_else(|| JsError::new("No drape is kept."))?;
                let mut pieces = draped_pieces(core, setup, state);
                let mut drawn = drawn_pieces(core, &pieces, &worn);
                let middle = middle_of(&pieces);
                let outer = pieces.len();
                // With the garment under it (v2 ticket 34).
                let under = self.sim.under.clone();
                let covered = under.as_ref().map(|u| u.covered(setup, &state.positions));
                if let (Some(under), Some(covered)) = (&under, &covered) {
                    let inner = under.pieces(core, Some(covered));
                    drawn.extend(drawn_pieces(core, &inner, &worn));
                    pieces.extend(inner);
                }
                for (index, (piece, drawn)) in pieces.iter().zip(&mut drawn).enumerate() {
                    thicken(piece, drawn, middle);
                    // The garment underneath is not puffed.
                    if index >= outer {
                        continue;
                    }
                    let over = covering(core, piece.piece);
                    let cover: Vec<[Vec3; 3]> = pieces
                        .iter()
                        .filter(|other| over.contains(&other.piece))
                        .flat_map(|other| {
                            other.indices.chunks_exact(3).map(|t| {
                                [0, 1, 2].map(|k| Vec3::from(other.positions[t[k] as usize]))
                            })
                        })
                        .collect();
                    puff(piece, drawn, &flat_spots(core, piece.piece), &cover);
                }
                drop(drape);
                if let (Some(under), Some(covered)) = (&under, &covered) {
                    for (piece, drawn) in pieces.iter_mut().zip(&mut drawn).skip(outer) {
                        under.hide_piece(piece, drawn, covered);
                    }
                }
                self.show_drape(
                    core,
                    &pieces,
                    &drawn,
                    under.as_deref().zip(covered.as_ref()),
                );
                self.studio_shown = Some(colorway);
            }
            self.renderer
                .studio_begin(&self.gpu.device, size, samples, light, gradient);
        }
        let still = Still {
            size,
            avatar,
            cloth: false,
            background: background.and_then(|c| c.try_into().ok()),
        };
        let device = &self.gpu.device;
        // Each sample has its own submit: it writes its own uniforms.
        let mut batch = BATCH;
        let (encoder, last) = loop {
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("studio"),
            });
            let last = self.renderer.studio_step(
                device,
                &self.gpu.queue,
                &mut encoder,
                &camera,
                &self.palette,
                &still,
            );
            batch -= 1;
            if last || batch == 0 {
                break (encoder, last);
            }
            self.gpu.queue.submit([encoder.finish()]);
        };
        let done = if last {
            samples
        } else {
            self.renderer.studio_progress().map_or(0, |(done, _)| done)
        };
        let [picture, mark] = self
            .renderer
            .studio_buffers()
            .ok_or_else(|| JsError::new("The picture was not started."))?;
        let buffer = if last { picture } else { mark };
        let mut read = self.read_after(encoder, buffer, size, last);
        read.done = done;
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
