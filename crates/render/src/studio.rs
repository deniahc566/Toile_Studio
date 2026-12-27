//! A final picture (v2 ticket 32): the view's own draws, many times over, each with one sample of
//! the light, and the mean of them all (studio.wgsl). Each sample has one direction of a soft key
//! light and one direction of the light from all around, with a shadow map for each, and the camera
//! moved by a part of a pixel: soft shadows, darkening where cloth lies on cloth or on skin, the
//! figure's shadow on the floor and smooth edges, with no effect of its own for any of them.
//!
//! [`ViewportRenderer::studio_begin`] makes it, [`ViewportRenderer::studio_step`] draws one sample
//! and, after the last, gives the pixels (read them with [`crate::still_pixels`]). The view is not
//! touched.

use glam::{DMat4, DVec3, Vec3};

use crate::camera::OrbitCamera;
use crate::passes::{Config, Passes};
use crate::person::{PERSON_SHADER, PersonDraw, PersonPipelines};
use crate::still::{self, Still};
use crate::viewport::{
    DEPTH_FORMAT, FrameUniform, SHADER, ViewportPalette, ViewportRenderer, fabric_color,
};

const STUDIO: &str = include_str!(concat!(env!("OUT_DIR"), "/studio.wgsl"));
const BACKDROP: &str = include_str!(concat!(env!("OUT_DIR"), "/viewport_studio.wgsl"));
const PERSON_STUDIO: &str = include_str!(concat!(env!("OUT_DIR"), "/person_studio.wgsl"));
const RESOLVE: &str = include_str!(concat!(env!("OUT_DIR"), "/studio_resolve.wgsl"));
const PERSON_DEPTH: &str = include_str!(concat!(env!("OUT_DIR"), "/person_depth.wgsl"));

/// Linear light, more than 8 bits: the samples and their sum.
const LIGHT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// The side of a shadow map, texels.
const SHADOW_SIZE: u32 = 2048;
/// The light's place above what it sees, and the depth of its box, m.
const LIGHT_AWAY: f64 = 4.0;

/// A light set-up. Directions are [turn from the camera (degrees, + to its right), height
/// (degrees)].
struct Light {
    key_at: [f32; 2],
    /// How wide the soft box is, as the angle of its cone, degrees: the softness of shadows.
    key_cone: f32,
    key: [f32; 3],
    sky: [f32; 3],
    floor: [f32; 3],
    /// Direction and strength.
    fill: [f32; 3],
    rim: [f32; 3],
}

/// The set-ups: a soft box (a shop's catalog), daylight from a window at one side, and a hard,
/// dark light.
const LIGHTS: [Light; 3] = [
    Light {
        key_at: [-42.0, 34.0],
        key_cone: 14.0,
        key: [0.86, 0.84, 0.81],
        sky: [0.36, 0.37, 0.40],
        floor: [0.20, 0.18, 0.17],
        fill: [68.0, 8.0, 0.13],
        rim: [142.0, 30.0, 1.4],
    },
    Light {
        key_at: [-60.0, 22.0],
        key_cone: 6.0,
        key: [1.12, 1.01, 0.86],
        sky: [0.27, 0.31, 0.40],
        floor: [0.16, 0.13, 0.11],
        fill: [70.0, 5.0, 0.06],
        rim: [125.0, 30.0, 0.8],
    },
    Light {
        key_at: [-50.0, 42.0],
        key_cone: 4.0,
        key: [1.25, 1.18, 1.10],
        sky: [0.16, 0.17, 0.21],
        floor: [0.08, 0.07, 0.07],
        fill: [80.0, 0.0, 0.04],
        rim: [140.0, 25.0, 2.6],
    },
];

/// The light that a surface facing the camera gets when nothing is in its way, as a share of its
/// own color: the same in red, green and blue, so that a picture holds the color that was chosen.
/// Above 1, because a garment on a figure has something in its way (the arms, the head, its own
/// folds): about 0.9 arrives at the chest. Each set-up's mood is in its sides (the key, the sky)
/// and in its panels.
const FRONT_LIGHT: f32 = 1.06;

/// A direction [turn from the camera, height] with the camera toward +z.
fn facing([turn, height]: [f32; 2]) -> Vec3 {
    let (sh, ch) = height.to_radians().sin_cos();
    let (st, ct) = turn.to_radians().sin_cos();
    Vec3::new(st * ch, sh, ct * ch)
}

/// The light that a surface facing the camera gets when nothing shades it: what studio.wgsl gives
/// in the mean of its samples ([`key_light`, `sky`, `floor`] in place of the set-up's colors).
fn front_light(light: &Light, key: Vec3, sky: Vec3, floor: Vec3) -> Vec3 {
    const DIRECTIONS: u32 = 4096;
    let lobe = |d: Vec3, [turn, height, strength]: [f32; 3], sharp: i32| {
        d.dot(facing([turn, height])).max(0.0).powi(sharp) * strength
    };
    let around_all = (0..DIRECTIONS)
        .map(|i| {
            let d = around(i, DIRECTIONS);
            let t = ((d.y + 0.35) / 0.9).clamp(0.0, 1.0);
            let base = floor.lerp(sky, t * t * (3.0 - 2.0 * t));
            let room = base + Vec3::splat(lobe(d, light.fill, 6) + lobe(d, light.rim, 12));
            room * (4.0 * d.z.max(0.0))
        })
        .sum::<Vec3>()
        / DIRECTIONS as f32;
    // As `lit` and `cloth_light` take the key.
    let diffuse = ((facing(light.key_at).z + 0.15) / 1.15).max(0.0);
    around_all + key * diffuse
}

/// The set-up's key, sky and floor, scaled in each color so that the front gets [`FRONT_LIGHT`].
fn balanced(light: &Light) -> [Vec3; 3] {
    let [key, sky, floor] = [light.key, light.sky, light.floor].map(Vec3::from);
    let panels = front_light(light, Vec3::ZERO, Vec3::ZERO, Vec3::ZERO);
    let own = front_light(light, key, sky, floor) - panels;
    let gain = (Vec3::splat(FRONT_LIGHT) - panels) / own;
    [key * gain, sky * gain, floor * gain]
}

/// The number of light set-ups.
pub const LIGHT_COUNT: u32 = LIGHTS.len() as u32;

#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct StudioUniform {
    key_proj: [[f32; 4]; 4],
    sky_proj: [[f32; 4]; 4],
    top_proj: [[f32; 4]; 4],
    sky_dir: [f32; 4],
    key_dir: [f32; 4],
    key: [f32; 4],
    sky: [f32; 4],
    floor: [f32; 4],
    fill: [f32; 4],
    rim: [f32; 4],
    params: [f32; 4],
}

/// The height over the floor below which a thing darkens it where it stands, and the floor's
/// reach of that shade around the middle of the figure, m.
const CONTACT_HEIGHT: f64 = 0.3;
const CONTACT_REACH: f64 = 0.8;
/// The side of the map of what stands on the floor, texels.
const TOP_SIZE: u32 = 512;

/// The pipelines, buffers and textures of final pictures of one size.
#[derive(Debug)]
pub(crate) struct Studio {
    size: [u32; 2],
    samples: u32,
    done: u32,
    light: usize,
    /// The background is shaded toward its corners.
    gradient: bool,
    lit: Passes,
    shadow: Passes,
    person: Option<(PersonPipelines, PersonPipelines)>,
    person_shader: wgpu::ShaderModule,
    person_depth: wgpu::ShaderModule,
    studio_layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    studio_group: wgpu::BindGroup,
    /// The frame of the camera, of the two lights and of the view from above (their maps).
    frames: [(wgpu::Buffer, wgpu::BindGroup); 4],
    maps: [wgpu::TextureView; 3],
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
    sum: wgpu::TextureView,
    add: (wgpu::RenderPipeline, wgpu::BindGroup),
    resolve: (wgpu::RenderPipeline, wgpu::BindGroup),
    share: wgpu::Buffer,
    out: wgpu::Texture,
    /// The buffer that the picture is copied to, and the one that a sample before the last is
    /// waited for with.
    picture: wgpu::Buffer,
    mark: wgpu::Buffer,
}

/// WebGPU frees nothing on drop: a picture's textures and buffers (about 150 MB at 2048 px) go at
/// once, so that exports do not pile up.
impl Drop for Studio {
    fn drop(&mut self) {
        for view in self
            .maps
            .iter()
            .chain([&self.color, &self.depth, &self.sum])
        {
            view.texture().destroy();
        }
        self.out.destroy();
        let frames = self.frames.iter().map(|(buffer, _)| buffer);
        for buffer in frames.chain([&self.uniform, &self.share, &self.picture, &self.mark]) {
            buffer.destroy();
        }
    }
}

/// What the passes are summed with and put on (studio_resolve.wgsl).
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Share {
    /// 1 / samples, 1 for the shaded backdrop, the picture's size.
    weight: [f32; 4],
    /// The background's color (linear), a: 1, or 0 for none.
    background: [f32; 4],
}

/// The `i`th number of the Halton sequence of `base`, 0 to 1.
fn halton(mut i: u32, base: u32) -> f32 {
    let (mut f, mut r) = (1.0, 0.0);
    while i > 0 {
        f /= base as f32;
        r += f * (i % base) as f32;
        i /= base;
    }
    r
}

/// The `i`th of `count` directions spread over the whole sphere (a Fibonacci lattice).
fn around(i: u32, count: u32) -> Vec3 {
    let y = 1.0 - 2.0 * (i as f32 + 0.5) / count as f32;
    let r = (1.0 - y * y).max(0.0).sqrt();
    let (sin, cos) = (i as f32 * 2.399_963).sin_cos();
    Vec3::new(r * cos, y, r * sin)
}

/// A direction of the set-up, turned with the camera.
fn toward(camera: &OrbitCamera, [turn, height]: [f32; 2]) -> Vec3 {
    let back = (camera.eye() - camera.target()).as_vec3();
    let yaw = back.x.atan2(back.z) + turn.to_radians();
    let (sh, ch) = height.to_radians().sin_cos();
    Vec3::new(yaw.sin() * ch, sh, yaw.cos() * ch)
}

/// The view from a light toward `dir` of a sphere of `radius` around `center` (depth reversed).
fn light_view(center: DVec3, radius: f64, dir: Vec3) -> DMat4 {
    let dir = dir.as_dvec3().normalize();
    let up = if dir.y.abs() > 0.99 {
        DVec3::Z
    } else {
        DVec3::Y
    };
    let view = DMat4::look_to_rh(center + dir * LIGHT_AWAY, -dir, up);
    DMat4::orthographic_rh(-radius, radius, -radius, radius, 2.0 * LIGHT_AWAY, 0.0) * view
}

impl ViewportRenderer {
    /// Starts a final picture of `size` px, of `samples` samples, in the light set-up `light`
    /// (below [`LIGHT_COUNT`]); `gradient` shades the background toward its corners. The studio
    /// of the picture before is used again if it can.
    pub fn studio_begin(
        &mut self,
        device: &wgpu::Device,
        size: [u32; 2],
        samples: u32,
        light: u32,
        gradient: bool,
    ) {
        let samples = samples.max(1);
        let light = light.min(LIGHT_COUNT - 1) as usize;
        match &mut self.studio {
            Some(studio) if studio.size == size && studio.samples == samples => {
                studio.done = 0;
                studio.light = light;
            }
            _ => self.studio = Some(Box::new(Studio::new(device, self, size, samples, light))),
        }
        if let Some(studio) = &mut self.studio {
            studio.gradient = gradient;
        }
    }

    /// The samples drawn of the picture of [`Self::studio_begin`], and how many it takes.
    pub fn studio_progress(&self) -> Option<(u32, u32)> {
        self.studio.as_ref().map(|s| (s.done, s.samples))
    }

    /// Records the next sample into `encoder` (submit it before the next call). `camera`'s pixels
    /// are the picture's. True after the last sample: then [`Self::studio_buffers`]' first holds the picture, as
    /// [`ViewportRenderer::render_still`]'s.
    pub fn studio_step(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        camera: &OrbitCamera,
        palette: &ViewportPalette,
        still: &Still,
    ) -> bool {
        let Some(mut studio) = self.studio.take() else {
            return false;
        };
        if studio.done == 0 && self.person.is_some() && studio.person.is_none() {
            studio.make_person(device, self);
        }
        let last = studio.step(queue, encoder, self, camera, palette, still);
        self.studio = Some(studio);
        last
    }

    /// The buffer of the picture, and a small one to wait for a sample with.
    pub fn studio_buffers(&self) -> Option<[&wgpu::Buffer; 2]> {
        self.studio.as_ref().map(|s| [&s.picture, &s.mark])
    }
}

impl Studio {
    fn new(
        device: &wgpu::Device,
        renderer: &ViewportRenderer,
        size: [u32; 2],
        samples: u32,
        light: usize,
    ) -> Self {
        let module = |label: &str, source: String| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            })
        };
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let uniform_type = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let map_type = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Depth,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let studio_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("studio"),
            entries: &[
                entry(0, uniform_type),
                entry(1, map_type),
                entry(2, map_type),
                entry(
                    3,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                ),
                entry(4, map_type),
            ],
        });
        let lit_shader = module("studio", format!("{SHADER}{STUDIO}{BACKDROP}"));
        let lit = Passes::new(
            device,
            &renderer.layouts,
            Config {
                shader: &lit_shader,
                format: LIGHT_FORMAT,
                samples: 1,
                studio: Some(&studio_layout),
                shade: true,
                ground: "backdrop_fs",
                ground_behind: true,
            },
        );
        let depth_shader = module(
            "studio shadow",
            format!("{SHADER}{}", crate::viewport::LIVE_LIGHT),
        );
        let shadow = Passes::new(
            device,
            &renderer.layouts,
            Config {
                shader: &depth_shader,
                format: LIGHT_FORMAT,
                samples: 1,
                studio: None,
                shade: false,
                ground: "ground_fs",
                ground_behind: false,
            },
        );
        let texture = |label: &str, [width, height]: [u32; 2], format, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | usage,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let view = |t: wgpu::Texture| t.create_view(&Default::default());
        let binding = wgpu::TextureUsages::TEXTURE_BINDING;
        let none = wgpu::TextureUsages::empty();
        let map = |side| view(texture("studio shadow", [side; 2], DEPTH_FORMAT, binding));
        let maps = [map(SHADOW_SIZE), map(SHADOW_SIZE), map(TOP_SIZE)];
        let color = view(texture("studio sample", size, LIGHT_FORMAT, binding));
        let depth = view(texture("studio depth", size, DEPTH_FORMAT, none));
        let sum = view(texture("studio sum", size, LIGHT_FORMAT, binding));
        let out = texture(
            "studio picture",
            size,
            renderer.format,
            wgpu::TextureUsages::COPY_SRC,
        );
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("studio"),
            size: std::mem::size_of::<StudioUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("studio shadow"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::GreaterEqual),
            ..Default::default()
        });
        let studio_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("studio"),
            layout: &studio_layout,
            entries: &[
                group(uniform.as_entire_binding(), 0),
                group(wgpu::BindingResource::TextureView(&maps[0]), 1),
                group(wgpu::BindingResource::TextureView(&maps[1]), 2),
                group(wgpu::BindingResource::Sampler(&sampler), 3),
                group(wgpu::BindingResource::TextureView(&maps[2]), 4),
            ],
        });
        let frames = std::array::from_fn(|_| {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("studio frame"),
                size: std::mem::size_of::<FrameUniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bound = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("studio frame"),
                layout: &renderer.layouts.frame,
                entries: &[group(buffer.as_entire_binding(), 0)],
            });
            (buffer, bound)
        });

        // The sum of the samples, then the picture.
        let resolve_shader = module("studio resolve", RESOLVE.into());
        let share = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("studio share"),
            size: std::mem::size_of::<Share>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let full = |entry: &str, format, blend, from: &wgpu::TextureView| {
            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("studio resolve"),
                layout: None,
                vertex: wgpu::VertexState {
                    module: &resolve_shader,
                    entry_point: Some("full_vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &resolve_shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            });
            let entries = [
                group(share.as_entire_binding(), 0),
                group(wgpu::BindingResource::TextureView(from), 1),
            ];
            let bound = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("studio resolve"),
                layout: &pipeline.get_bind_group_layout(0),
                entries: &entries,
            });
            (pipeline, bound)
        };
        let plus = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let add = full(
            "add_fs",
            LIGHT_FORMAT,
            Some(wgpu::BlendState {
                color: plus,
                alpha: plus,
            }),
            &color,
        );
        let resolve = full("resolve_fs", renderer.format, None, &sum);
        Self {
            size,
            samples,
            done: 0,
            light,
            gradient: false,
            lit,
            shadow,
            person: None,
            person_shader: module(
                "studio person",
                format!("{PERSON_SHADER}{STUDIO}{PERSON_STUDIO}"),
            ),
            person_depth: module(
                "studio person shadow",
                format!(
                    "{PERSON_SHADER}{}{PERSON_DEPTH}",
                    crate::person::PERSON_LIVE
                ),
            ),
            studio_layout,
            uniform,
            studio_group,
            frames,
            maps,
            color,
            depth,
            sum,
            add,
            resolve,
            share,
            out,
            picture: still::picture_buffer(device, size),
            mark: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("studio sample"),
                size: 4,
                usage: wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            }),
        }
    }

    fn make_person(&mut self, device: &wgpu::Device, renderer: &ViewportRenderer) {
        let Some(person) = &renderer.person else {
            return;
        };
        let make = |shader, studio, shade, cut| {
            PersonDraw::make_pipelines(
                device,
                person.layout(),
                Config {
                    shader,
                    format: LIGHT_FORMAT,
                    samples: 1,
                    studio,
                    shade,
                    ground: "",
                    ground_behind: false,
                },
                &renderer.layouts.frame,
                DEPTH_FORMAT,
                cut,
            )
        };
        self.person = Some((
            make(&self.person_shader, Some(&self.studio_layout), true, None),
            make(&self.person_depth, None, false, Some("hair_depth_fs")),
        ));
    }

    #[allow(clippy::too_many_arguments)]
    fn step(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        renderer: &mut ViewportRenderer,
        camera: &OrbitCamera,
        palette: &ViewportPalette,
        still: &Still,
    ) -> bool {
        let i = self.done;
        let light = &LIGHTS[self.light];
        // One direction of the key light's cone, evenly over its disk.
        let axis = toward(camera, light.key_at);
        let side = axis.any_orthonormal_vector();
        let (sin, cos) = (halton(i + 1, 7) * std::f32::consts::TAU).sin_cos();
        let spread = light.key_cone.to_radians().tan() * halton(i + 1, 5).sqrt();
        let key_dir = (axis + (side * cos + axis.cross(side) * sin) * spread).normalize();
        let sky_dir = around(i, self.samples);
        // The sphere that the picture shows: what casts shadows on it.
        let center = camera.target();
        let radius = (camera.distance() * (crate::camera::FOV_Y * 0.5).tan() * 1.15).max(0.3);
        let key_proj = light_view(center, radius, key_dir);
        let sky_proj = light_view(center, radius, sky_dir);

        let direction = |[turn, height, strength]: [f32; 3]| {
            toward(camera, [turn, height]).extend(strength).to_array()
        };
        let [key, sky, floor] = balanced(light).map(|c| c.extend(1.0).to_array());
        // What stands on the floor, seen from above.
        let top = DVec3::new(0.0, CONTACT_HEIGHT, 0.0);
        let top_proj = DMat4::orthographic_rh(
            -CONTACT_REACH,
            CONTACT_REACH,
            -CONTACT_REACH,
            CONTACT_REACH,
            CONTACT_HEIGHT + 0.01,
            0.0,
        ) * DMat4::look_to_rh(top, -DVec3::Y, DVec3::Z);
        let uniform = StudioUniform {
            key_proj: key_proj.as_mat4().to_cols_array_2d(),
            sky_proj: sky_proj.as_mat4().to_cols_array_2d(),
            top_proj: top_proj.as_mat4().to_cols_array_2d(),
            sky_dir: sky_dir.extend(0.0).to_array(),
            key_dir: key_dir.extend(0.0).to_array(),
            key,
            sky,
            floor,
            fill: direction(light.fill),
            rim: direction(light.rim),
            params: [
                // Hair is cut at a threshold that goes over all alphas.
                (0.05 + i as f32 * 0.618_034).fract().max(0.02),
                (0.004 / (2.0 * LIGHT_AWAY)) as f32,
                0.0025,
                if still.avatar { 1.0 } else { 0.0 },
            ],
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
        let threshold = uniform.params[0];
        let share = Share {
            weight: [
                1.0 / self.samples as f32,
                if self.gradient { 1.0 } else { 0.0 },
                self.size[0] as f32,
                self.size[1] as f32,
            ],
            background: still.background.map_or([0.0; 4], fabric_color),
        };
        queue.write_buffer(&self.share, 0, bytemuck::bytes_of(&share));

        // The camera, moved by a part of a pixel.
        let mut frame = FrameUniform::new(camera, palette);
        let jitter = DVec3::new(
            f64::from(halton(i + 1, 2) - 0.5) * 2.0 / f64::from(self.size[0]),
            f64::from(halton(i + 1, 3) - 0.5) * 2.0 / f64::from(self.size[1]),
            0.0,
        );
        frame.set_view_projection(DMat4::from_translation(jitter) * camera.view_projection());
        // The inside of the garment is in the shadow maps' shade: a ghost mannequin's is darker too.
        let inside = if still.avatar {
            0.2
        } else {
            crate::still::INSIDE_SHADE
        };
        frame.set_light(key_dir, [key[0], key[1], key[2]], inside);
        queue.write_buffer(&self.frames[0].0, 0, bytemuck::bytes_of(&frame));
        // In a shadow pass, `light.w` is the threshold of the hair's cut.
        frame.set_light(key_dir, [key[0], key[1], key[2]], threshold);
        for (slot, proj) in [(1, key_proj), (2, sky_proj), (3, top_proj)] {
            frame.set_view_projection(proj);
            queue.write_buffer(&self.frames[slot].0, 0, bytemuck::bytes_of(&frame));
        }

        let person = renderer
            .person
            .as_ref()
            .filter(|p| still.avatar && p.ready())
            .zip(self.person.as_ref());
        if let Some((person, _)) = person {
            person.prepare(queue, camera);
        }
        // Without its pipelines a ready person is not drawn: the mannequin is.
        renderer.encode_trims(encoder);
        renderer.scene = still.studio_scene();

        // The view from above does not change from sample to sample.
        let maps = if i == 0 { 3 } else { 2 };
        for (slot, map) in (1..).zip(&self.maps).take(maps) {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("studio shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(depth_attachment(map, wgpu::StoreOp::Store)),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.frames[slot].1, &[]);
            let ground = renderer.scene.ground;
            renderer.scene.ground = false;
            let person = person.map(|(person, (_, depth))| (person, depth));
            renderer.draw_scene(&mut pass, &self.shadow, person, None);
            renderer.scene.ground = ground;
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("studio sample"),
                color_attachments: &[Some(attachment(
                    &self.color,
                    wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                ))],
                depth_stencil_attachment: Some(depth_attachment(
                    &self.depth,
                    wgpu::StoreOp::Discard,
                )),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.frames[0].1, &[]);
            pass.set_bind_group(2, &self.studio_group, &[]);
            let person = person.map(|(person, (lit, _))| (person, lit));
            renderer.draw_scene(&mut pass, &self.lit, person, None);
        }
        renderer.scene = crate::still::Scene::VIEW;

        let full =
            |encoder: &mut wgpu::CommandEncoder,
             target: &wgpu::TextureView,
             load,
             (pipeline, bound): &(wgpu::RenderPipeline, wgpu::BindGroup)| {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("studio sum"),
                    color_attachments: &[Some(attachment(target, load))],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, bound, &[]);
                pass.draw(0..3, 0..1);
            };
        let load = if i == 0 {
            wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
        } else {
            wgpu::LoadOp::Load
        };
        full(encoder, &self.sum, load, &self.add);
        self.done += 1;
        if self.done < self.samples {
            return false;
        }
        self.done = 0;
        full(
            encoder,
            &self.out.create_view(&Default::default()),
            wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
            &self.resolve,
        );
        still::copy_picture(encoder, &self.out, &self.picture);
        true
    }
}

fn group(resource: wgpu::BindingResource<'_>, binding: u32) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource }
}

fn attachment(
    view: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) -> wgpu::RenderPassColorAttachment<'_> {
    wgpu::RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations {
            load,
            store: wgpu::StoreOp::Store,
        },
    }
}

fn depth_attachment(
    view: &wgpu::TextureView,
    store: wgpu::StoreOp,
) -> wgpu::RenderPassDepthStencilAttachment<'_> {
    wgpu::RenderPassDepthStencilAttachment {
        view,
        depth_ops: Some(wgpu::Operations {
            load: wgpu::LoadOp::Clear(0.0),
            store,
        }),
        stencil_ops: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(source: String, entries: &[(&str, naga::ShaderStage)]) -> naga::Module {
        let module = naga::front::wgsl::parse_str(&source)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
        let info = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .expect("the WGSL is valid");
        crate::assert_writes_glsl_es_300(&module, &info, entries);
        module
    }

    #[test]
    fn the_studio_shaders_are_valid_and_write_as_glsl() {
        use naga::ShaderStage::{Fragment, Vertex};
        let module = check(
            format!("{SHADER}{STUDIO}{BACKDROP}"),
            &[
                ("mesh_fs", Fragment),
                ("cloth_fs", Fragment),
                ("logo_fs", Fragment),
                ("stitch_fs", Fragment),
                ("trim_fs", Fragment),
                ("backdrop_fs", Fragment),
            ],
        );
        let mut layouter = naga::proc::Layouter::default();
        layouter.update(module.to_ctx()).unwrap();
        let (handle, _) = module
            .types
            .iter()
            .find(|(_, ty)| ty.name.as_deref() == Some("Studio"))
            .unwrap();
        assert_eq!(
            layouter[handle].size as usize,
            std::mem::size_of::<StudioUniform>()
        );
        check(
            format!("{PERSON_SHADER}{STUDIO}{PERSON_STUDIO}"),
            &[
                ("skin_fs", Fragment),
                ("eyes_fs", Fragment),
                ("card_fs", Fragment),
                ("hair_fs", Fragment),
                ("shoes_fs", Fragment),
            ],
        );
        check(
            format!(
                "{PERSON_SHADER}{}{PERSON_DEPTH}",
                crate::person::PERSON_LIVE
            ),
            &[("hair_depth_fs", Fragment)],
        );
        check(
            RESOLVE.into(),
            &[
                ("full_vs", Vertex),
                ("add_fs", Fragment),
                ("resolve_fs", Fragment),
            ],
        );
    }

    #[test]
    fn each_set_up_lights_a_front_facing_surface_the_same_in_every_color() {
        for (i, light) in LIGHTS.iter().enumerate() {
            let [key, sky, floor] = balanced(light);
            let front = front_light(light, key, sky, floor);
            assert!(
                (front - Vec3::splat(FRONT_LIGHT)).abs().max_element() < 0.001,
                "set-up {i}: {front}"
            );
            assert!(
                key.min_element() > 0.0 && sky.min_element() > 0.0,
                "set-up {i}"
            );
        }
    }

    #[test]
    fn the_samples_go_over_the_whole_sphere() {
        let mean = (0..64).map(|i| around(i, 64)).sum::<Vec3>() / 64.0;
        assert!(mean.length() < 0.05, "{mean}");
        for i in 1..64 {
            assert!((0.0..1.0).contains(&halton(i, 2)));
        }
    }
}
