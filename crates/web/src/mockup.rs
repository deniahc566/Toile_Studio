//! Images of the 3D view for Export › Mockup and Export › Video (v2 ticket 10): the draped
//! garment, seen from the front, the back, a side or any angle of a turn, with the avatar or
//! without it, on a color or on nothing, in the look of a colorway. The renderer's `still.rs`
//! draws them with the view's draw code; the view's canvas, camera and settings do not change.
//!
//! JavaScript (app/src/mockup/) waits for the cloth to be at rest, asks `mockupFraming` for the
//! camera of the set of images, then for each image calls `renderMockup` and polls the returned
//! `MockupRead` until the GPU gave the pixels.

use std::rc::Rc;

use glam::DVec3;
use glam::Vec3;
use toile_engine::{FabricId, PieceId, PrintId};
use toile_render::camera::OrbitCamera;
use toile_render::{Still, framing, still_pixels};
use toile_sim::gpu::Readback;
use wasm_bindgen::prelude::*;

use crate::ViewportCanvas;
use crate::gpu::GpuShared;
use crate::look::Worn;

/// The space around the garment (and the avatar) on each side of an image, a share of it.
pub(crate) const MARGIN: f64 = 0.06;

/// The pixels of an image on their way back from the GPU.
#[wasm_bindgen]
pub struct MockupRead {
    gpu: Rc<GpuShared>,
    /// None once `arrive` took it.
    readback: Option<Readback>,
    /// The samples of a final picture that are drawn with this read.
    pub(crate) done: u32,
    size: [u32; 2],
    format: wgpu::TextureFormat,
    /// False: a sample of a final picture that is not its last; the read only tells that the GPU
    /// finished it, and gives no pixels.
    pixels: bool,
}

#[wasm_bindgen]
impl MockupRead {
    /// The pixels (RGBA, sRGB, straight alpha, width × height × 4 bytes) once the GPU gave
    /// them, else undefined: call again after the browser had a turn. Only once.
    pub fn poll(&mut self) -> Result<Option<Vec<u8>>, JsError> {
        // WebGL2 answers only when asked; WebGPU by itself. An empty submit asks (it looks
        // at what is done), without `Device::poll`, which would add to the wasm.
        self.gpu.queue.submit([]);
        match self.readback.as_ref().and_then(Readback::take) {
            None => Ok(None),
            Some(bytes) => image(bytes, self.pixels, self.size, self.format).map(Some),
        }
    }

    /// The same bytes as a promise, with WebGPU: the browser resolves it without any timer of the
    /// page, so it comes in a hidden tab too. Undefined with WebGL2, which answers only when
    /// asked (`poll`). Only once.
    #[wasm_bindgen(unchecked_return_type = "Promise<Uint8Array> | undefined")]
    pub fn arrive(&mut self) -> Option<js_sys::Promise> {
        if self.gpu.cpu_solver() {
            return None;
        }
        let readback = self.readback.take()?;
        let (pixels, size, format) = (self.pixels, self.size, self.format);
        Some(wasm_bindgen_futures::future_to_promise(async move {
            let bytes = image(readback.await, pixels, size, format)?;
            Ok(js_sys::Uint8Array::from(bytes.as_slice()).into())
        }))
    }

    /// The samples of a final picture that are drawn once this read is there.
    #[wasm_bindgen(getter)]
    pub fn done(&self) -> u32 {
        self.done
    }
}

#[wasm_bindgen]
impl ViewportCanvas {
    /// The camera for a set of square images at the angles `yaws` (degrees): the cloth
    /// (`positions`: readClothPositions) and, with `avatar`, the avatar are inside each of them.
    /// All the images of a set use one camera distance. Returns `[x, y, z, distance]`: the
    /// camera is level, looks at (x, y, z) and is `distance` metres away.
    #[wasm_bindgen(js_name = mockupFraming)]
    pub fn mockup_framing(
        &mut self,
        positions: &[f32],
        avatar: bool,
        yaws: &[f64],
    ) -> Result<Vec<f64>, JsError> {
        let mut points: Vec<DVec3> = positions
            .chunks_exact(4)
            .map(|p| DVec3::new(p[0].into(), p[1].into(), p[2].into()))
            .filter(|p| p.is_finite())
            .collect();
        // The garment under the cloth (v2 ticket 34): what is seen of it under this drape.
        if let (Some(under), Some(cloth)) = (&self.sim.under, &self.sim.cloth) {
            let outer: Vec<Vec3> = positions
                .chunks_exact(4)
                .map(|p| Vec3::new(p[0], p[1], p[2]))
                .collect();
            if outer.len() == cloth.setup().vertex_count() {
                let covered = under.covered(cloth.setup(), &outer);
                points.extend(covered.positions.iter().map(|p| p.as_dvec3()));
                self.under_covered = Some(covered);
                self.placed.invalidate();
                self.trim_key = None;
            }
        }
        if avatar {
            let home = self.camera.home();
            points.extend((0..8).map(|i| {
                DVec3::new(
                    if i & 1 == 0 { home.min.x } else { home.max.x },
                    if i & 2 == 0 { home.min.y } else { home.max.y },
                    if i & 4 == 0 { home.min.z } else { home.max.z },
                )
            }));
        }
        let yaws: Vec<f64> = yaws.iter().map(|yaw| yaw.to_radians()).collect();
        let (target, distance) =
            framing(&points, &yaws, 1.0, MARGIN).ok_or_else(|| JsError::new("Nothing to show."))?;
        Ok(vec![target.x, target.y, target.z, distance])
    }

    /// Draws one image of `size` × `size` pixels and reads it back. The view does not change.
    ///
    /// - `view`: `[x, y, z, distance, yaw]`, the framing and the angle around the garment in
    ///   degrees (0 from the front, 90 from its left side, 180 from the back).
    /// - `avatar`: with the avatar, or without it (a ghost mannequin).
    /// - `background`: 3 sRGB bytes, or undefined: transparent.
    /// - `colorway`: `[piece, fabric, print]` for each piece (-1: the default fabric, no print),
    ///   or undefined: the look of the view.
    #[wasm_bindgen(js_name = renderMockup)]
    pub fn render_mockup(
        &mut self,
        size: u32,
        view: &[f64],
        avatar: bool,
        background: Option<Vec<u8>>,
        colorway: Option<Vec<f64>>,
    ) -> Result<MockupRead, JsError> {
        let (size, camera) = self.still_camera(size, view)?;
        let worn = colorway.map(worn_of);
        self.update_scene();
        // The image shows no selection (v2 ticket 08).
        self.dress_cloth(worn.as_deref().unwrap_or_default(), false);
        let read = self.record_still(
            &camera,
            &Still {
                size,
                avatar,
                cloth: true,
                background: background.and_then(|c| c.try_into().ok()),
            },
        );
        // The view's own look again, before it draws.
        self.update_cloth_colors();
        Ok(read)
    }

    /// Frees what the images used on the GPU (after the last one of an export).
    #[wasm_bindgen(js_name = endMockups)]
    pub fn end_mockups(&mut self) {
        self.renderer.end_stills();
        self.studio.borrow_mut().take();
        if self.under_covered.take().is_some() {
            self.placed.invalidate();
        }
        // A final picture that was stopped left its drape in the view's place.
        self.drop_drape();
    }
}

/// The pixels of an image from the bytes that were read, or nothing for a sign that the GPU is
/// done.
fn image(
    bytes: Result<Vec<u8>, wgpu::BufferAsyncError>,
    pixels: bool,
    size: [u32; 2],
    format: wgpu::TextureFormat,
) -> Result<Vec<u8>, JsError> {
    let bytes = bytes.map_err(|e| JsError::new(&format!("Cannot read the image: {e}")))?;
    Ok(if pixels {
        still_pixels(&bytes, size, format)
    } else {
        Vec::new()
    })
}

/// The fabric and the print of each piece, from `[piece, fabric, print]` triples (-1: the default
/// fabric, no print).
pub(crate) fn worn_of(entries: Vec<f64>) -> Vec<Worn> {
    let id = |v: f64| (v >= 0.0).then_some(v as u64);
    entries
        .chunks_exact(3)
        .map(|e| Worn {
            piece: PieceId(e[0] as u64),
            fabric: id(e[1]).map(FabricId),
            print: id(e[2]).map(PrintId),
        })
        .collect()
}

impl ViewportCanvas {
    /// The camera of a square image of `size` px from `view` (`[x, y, z, distance, yaw]`), and
    /// the size the GPU can make.
    pub(crate) fn still_camera(
        &self,
        size: u32,
        view: &[f64],
    ) -> Result<([u32; 2], OrbitCamera), JsError> {
        let &[x, y, z, distance, yaw] = view else {
            return Err(JsError::new("The view is [x, y, z, distance, yaw]."));
        };
        let size = size.clamp(1, self.gpu.device.limits().max_texture_dimension_2d);
        let size = [size, size];
        let mut camera = OrbitCamera::new();
        camera.set_size(size.map(f64::from), size);
        camera.look_from(DVec3::new(x, y, z), yaw.to_radians(), 0.0, distance);
        Ok((size, camera))
    }

    /// Draws `still` with what the renderer has now, and sends the pixels on their way back.
    pub(crate) fn record_still(&mut self, camera: &OrbitCamera, still: &Still) -> MockupRead {
        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("mockup"),
            });
        let buffer = self.renderer.render_still(
            &self.gpu.device,
            &self.gpu.queue,
            &mut encoder,
            camera,
            &self.palette,
            still,
        );
        self.read_after(encoder, &buffer, still.size, true)
    }

    /// Submits `encoder` and reads `buffer` back: the `pixels` of an image, or only a sign that
    /// the GPU is done.
    pub(crate) fn read_after(
        &self,
        encoder: wgpu::CommandEncoder,
        buffer: &wgpu::Buffer,
        size: [u32; 2],
        pixels: bool,
    ) -> MockupRead {
        let readback = Readback::after(
            &self.gpu.device,
            &self.gpu.queue,
            encoder,
            &[(buffer, buffer.size())],
        );
        MockupRead {
            gpu: self.gpu.clone(),
            readback: Some(readback),
            done: 0,
            size,
            format: self.renderer.format(),
            pixels,
        }
    }
}
