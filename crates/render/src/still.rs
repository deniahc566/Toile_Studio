//! Stills of the 3D view: the images of a mockup and the frames of a turntable video (v2 ticket 10).
//!
//! A still is the view's own draw code ([`ViewportRenderer::render`]), so it shows all that the
//! view draws on the garment, into a texture of its own size, with its own camera, without the
//! floor grid, the selection of the fit map and the background gradient. The canvas of the view is
//! not touched.
//!
//! - The background is one color (with the soft contact shadow under the avatar), or nothing: the
//!   clear is transparent black, so the resolved multisampled pixel holds the garment's color
//!   times its coverage, and the coverage as alpha. [`still_pixels`] divides it out again (in
//!   linear light, where the samples were averaged), so the edges are clean on any background.
//! - The inside of the fabric (the back of a triangle: pieces are counterclockwise seen from
//!   outside) is darker, without logos, its print faint. In a ghost mannequin the neck, the
//!   sleeves and the hem show the inside of the garment: it must not look like its outside.

use glam::DVec3;

use crate::camera::{FOV_Y, OrbitCamera};
use crate::viewport::{ViewportPalette, ViewportRenderer, ViewportTarget, fabric_color};

/// How much darker the inside of the fabric is in a still (0 to 1).
pub(crate) const INSIDE_SHADE: f32 = 0.42;

/// What a still shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Still {
    /// Width and height, device px.
    pub size: [u32; 2],
    /// With the avatar, or without it (a ghost mannequin).
    pub avatar: bool,
    /// With the cloth that the view simulates; false: the pieces only (v2 ticket 12: the
    /// picture of a design that is not on screen, made from its kept drape).
    pub cloth: bool,
    /// The color behind the garment (sRGB bytes), or `None`: transparent.
    pub background: Option<[u8; 3]>,
}

/// What [`ViewportRenderer::render`] draws besides the cloth.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Scene {
    /// The background gradient and the floor grid.
    pub(crate) ground: bool,
    pub(crate) avatar: bool,
    pub(crate) cloth: bool,
    /// All the triangles of the person (a picture), not the lighter ones of the live view.
    pub(crate) full: bool,
    /// The color where nothing is drawn.
    pub(crate) clear: wgpu::Color,
    /// How much darker the inside of the fabric is (0: as the outside).
    pub(crate) inside: f32,
}

impl Scene {
    /// The 3D view: everything.
    pub(crate) const VIEW: Self = Self {
        ground: true,
        avatar: true,
        cloth: true,
        full: false,
        clear: wgpu::Color::BLACK,
        inside: 0.0,
    };
}

impl Still {
    /// What to draw, and the view's `palette` with the still's background: one color (the ground
    /// pass, for its shadow under the avatar; no grid), or a transparent clear without the ground.
    fn scene(&self, palette: &ViewportPalette) -> (Scene, ViewportPalette) {
        let mut palette = *palette;
        let mut clear = wgpu::Color::TRANSPARENT;
        if let Some(color) = self.background {
            let color = fabric_color(color);
            palette.background_top = color;
            palette.background_bottom = color;
            palette.grid[3] = 0.0;
            palette.grid_major[3] = 0.0;
            let [r, g, b, _] = color.map(f64::from);
            clear = wgpu::Color { r, g, b, a: 1.0 };
        }
        let scene = Scene {
            ground: self.background.is_some() && self.avatar,
            avatar: self.avatar,
            cloth: self.cloth,
            full: true,
            clear,
            inside: INSIDE_SHADE,
        };
        (scene, palette)
    }

    /// What one sample of a final picture draws: as a still, with the backdrop on any background.
    pub(crate) fn studio_scene(&self) -> Scene {
        Scene {
            ground: self.background.is_some(),
            avatar: self.avatar,
            cloth: self.cloth,
            full: true,
            clear: wgpu::Color::TRANSPARENT,
            inside: INSIDE_SHADE,
        }
    }
}

impl ViewportRenderer {
    /// Records a still seen by `camera` (its pixels are the still's size) into `encoder`, and
    /// returns the buffer that then holds it (`COPY_SRC`; read it with [`still_pixels`]). The
    /// view's textures and settings are as before when it returns.
    pub fn render_still(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        camera: &OrbitCamera,
        palette: &ViewportPalette,
        still: &Still,
    ) -> wgpu::Buffer {
        let [width, height] = still.size;
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        // Kept from still to still: WebGPU frees a dropped one only when the browser gets to it,
        // which on an iPad is too late for the frames of a video.
        let kept = self.still_output.take();
        let kept = kept.and_then(|(texture, buffer)| {
            if texture.size() == size {
                return Some((texture, buffer));
            }
            texture.destroy();
            buffer.destroy();
            None
        });
        let (texture, buffer) = kept.unwrap_or_else(|| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("still"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            (texture, picture_buffer(device, [width, height]))
        });
        let view = texture.create_view(&Default::default());
        let (scene, palette) = still.scene(palette);
        // The view keeps its multisampled textures; the stills keep theirs from frame to frame.
        std::mem::swap(&mut self.targets, &mut self.still_targets);
        let fit_map = std::mem::replace(&mut self.fit_map, false);
        self.scene = scene;
        self.render(
            device,
            queue,
            encoder,
            ViewportTarget::Resolve(&view),
            camera,
            &palette,
        );
        self.scene = Scene::VIEW;
        self.fit_map = fit_map;
        std::mem::swap(&mut self.targets, &mut self.still_targets);

        copy_picture(encoder, &texture, &buffer);
        self.still_output = Some((texture, buffer.clone()));
        buffer
    }

    /// The format of the renderer's targets: that of the bytes of a still.
    pub fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    /// Frees the textures of the stills (after the last one of an export).
    pub fn end_stills(&mut self) {
        if let Some(targets) = self.still_targets.take() {
            targets.destroy();
        }
        if let Some((texture, buffer)) = self.still_output.take() {
            texture.destroy();
            buffer.destroy();
        }
        self.studio = None;
    }
}

/// A buffer for a picture of `size` to be read back from ([`copy_picture`]).
pub(crate) fn picture_buffer(device: &wgpu::Device, [width, height]: [u32; 2]) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("still"),
        size: u64::from(padded_row(width)) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// Copies `texture` into its [`picture_buffer`], in padded rows.
pub(crate) fn copy_picture(
    encoder: &mut wgpu::CommandEncoder,
    texture: &wgpu::Texture,
    buffer: &wgpu::Buffer,
) {
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_row(texture.width())),
                rows_per_image: None,
            },
        },
        texture.size(),
    );
}

/// The bytes of one row of `width` pixels in a buffer: a multiple of 256.
fn padded_row(width: u32) -> u32 {
    (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
}

/// The pixels of a still from the bytes of its buffer: rows without padding, RGBA, sRGB, straight
/// (not premultiplied) alpha. `format` is the renderer's.
pub fn still_pixels(bytes: &[u8], size: [u32; 2], format: wgpu::TextureFormat) -> Vec<u8> {
    let [width, height] = size;
    let row = padded_row(width) as usize;
    let used = width as usize * 4;
    let bgra = matches!(
        format,
        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
    );
    let decode: [f32; 256] = std::array::from_fn(|i| fabric_color([i as u8, 0, 0])[0]);
    let mut pixels = Vec::with_capacity(used * height as usize);
    for line in bytes.chunks(row).take(height as usize) {
        for pixel in line[..used].chunks_exact(4) {
            let mut rgb = [pixel[0], pixel[1], pixel[2]];
            if bgra {
                rgb.swap(0, 2);
            }
            let alpha = pixel[3];
            match alpha {
                255 => {}
                0 => rgb = [0; 3],
                _ => {
                    let a = f32::from(alpha) / 255.0;
                    rgb = rgb.map(|c| srgb_byte(decode[usize::from(c)] / a));
                }
            }
            pixels.extend_from_slice(&[rgb[0], rgb[1], rgb[2], alpha]);
        }
    }
    pixels
}

/// A linear value (0 to 1) as an sRGB byte.
fn srgb_byte(linear: f32) -> u8 {
    let c = linear.clamp(0.0, 1.0);
    let c = if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (c * 255.0).round() as u8
}

/// Where the camera of a set of stills stands: level, it looks at the middle of the box of
/// `points` from the returned distance (metres). At each of `yaws` (radians, around the vertical
/// axis through that middle) every point is in the picture (`aspect`: width / height), with
/// `margin` (a share of the picture) on each side. So one distance serves all the views of a set,
/// and a turntable does not zoom. `None` without points.
pub fn framing(points: &[DVec3], yaws: &[f64], aspect: f64, margin: f64) -> Option<(DVec3, f64)> {
    let first = *points.first()?;
    let (min, max) = points
        .iter()
        .fold((first, first), |(min, max), &p| (min.min(p), max.max(p)));
    let target = (min + max) * 0.5;
    let tan_y = (FOV_Y * 0.5).tan() * (1.0 - 2.0 * margin);
    let tan_x = tan_y * aspect;
    let mut distance: f64 = 0.0;
    for &yaw in yaws {
        let (sin, cos) = yaw.sin_cos();
        for &point in points {
            let p = point - target;
            // The camera's right and backward (toward the camera) axes: `OrbitCamera::basis`.
            let x = p.x * cos - p.z * sin;
            let z = p.x * sin + p.z * cos;
            distance = distance.max(z + x.abs() / tan_x).max(z + p.y.abs() / tan_y);
        }
    }
    Some((target, distance))
}

#[cfg(test)]
mod tests {
    use std::f64::consts::{FRAC_PI_2, PI, TAU};

    use super::*;

    #[test]
    fn the_rows_are_padded_to_256_bytes() {
        assert_eq!(padded_row(1), 256);
        assert_eq!(padded_row(64), 256);
        assert_eq!(padded_row(65), 512);
        assert_eq!(padded_row(2048), 8192);
    }

    #[test]
    fn the_pixels_have_straight_alpha_and_red_first() {
        // Two rows of two pixels, BGRA, padded: opaque, half covered, empty, a quarter covered.
        let color = [200u8, 100, 40];
        let covered = |alpha: u8| {
            let a = f32::from(alpha) / 255.0;
            let decode = |c: u8| fabric_color([c, 0, 0])[0];
            let [r, g, b] = color.map(|c| srgb_byte(decode(c) * a));
            [b, g, r, alpha]
        };
        let mut bytes = vec![0u8; 512];
        bytes[0..4].copy_from_slice(&covered(255));
        bytes[4..8].copy_from_slice(&covered(128));
        bytes[256..260].copy_from_slice(&[9, 9, 9, 0]);
        bytes[260..264].copy_from_slice(&covered(64));
        let pixels = still_pixels(&bytes, [2, 2], wgpu::TextureFormat::Bgra8UnormSrgb);
        assert_eq!(pixels.len(), 16);
        assert_eq!(pixels[0..4], [200, 100, 40, 255]);
        assert_eq!(pixels[8..12], [0, 0, 0, 0]);
        for (at, alpha) in [(4, 128), (12, 64)] {
            assert_eq!(pixels[at + 3], alpha);
            for c in 0..3 {
                let difference = i32::from(pixels[at + c]) - i32::from(color[c]);
                assert!(difference.abs() <= 3, "{:?}", &pixels[at..at + 4]);
            }
        }
        // RGBA stays in its order.
        let rgba = still_pixels(&covered(255), [1, 1], wgpu::TextureFormat::Rgba8UnormSrgb);
        assert_eq!(rgba, [40, 100, 200, 255]);
    }

    /// A 1 m wide, 2 m high, 0.4 m deep box on the floor.
    fn corners() -> Vec<DVec3> {
        (0..8)
            .map(|i| {
                DVec3::new(
                    if i & 1 == 0 { -0.5 } else { 0.5 },
                    if i & 2 == 0 { 0.0 } else { 2.0 },
                    if i & 4 == 0 { -0.2 } else { 0.2 },
                )
            })
            .collect()
    }

    /// The largest share of half the picture that a point takes, at any of `yaws`.
    fn reach(target: DVec3, distance: f64, yaws: &[f64], size: [f64; 2]) -> [f64; 2] {
        let mut camera = OrbitCamera::new();
        camera.set_size(size, [size[0] as u32, size[1] as u32]);
        let mut most = [0.0f64; 2];
        for &yaw in yaws {
            camera.look_from(target, yaw, 0.0, distance);
            for point in corners() {
                let (css, _) = camera.project(point).expect("in front");
                most[0] = most[0].max((css[0] / size[0] * 2.0 - 1.0).abs());
                most[1] = most[1].max((css[1] / size[1] * 2.0 - 1.0).abs());
            }
        }
        most
    }

    #[test]
    fn the_framing_keeps_every_point_in_each_view_with_the_margin() {
        for yaws in [
            vec![0.0, PI, FRAC_PI_2],
            (0..72).map(|i| f64::from(i) * TAU / 72.0).collect(),
        ] {
            for size in [[1000.0, 1000.0], [600.0, 1000.0], [2000.0, 1000.0]] {
                let (target, distance) =
                    framing(&corners(), &yaws, size[0] / size[1], 0.06).expect("points");
                assert!((target - DVec3::new(0.0, 1.0, 0.0)).length() < 1e-12);
                let [x, y] = reach(target, distance, &yaws, size);
                // Inside the margin, and one side of the picture is used.
                assert!(x <= 0.88 + 1e-9 && y <= 0.88 + 1e-9, "{x} {y} {size:?}");
                assert!(x.max(y) > 0.88 - 1e-6, "{x} {y} {size:?}");
            }
        }
        assert_eq!(framing(&[], &[0.0], 1.0, 0.06), None);
    }
}
