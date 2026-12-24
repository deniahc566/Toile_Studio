//! The 3D viewport on the GPU: the ground (the neutral gradient and the floor grid) and lit
//! meshes (the avatar, the placed pieces of ticket 14; the simulated cloth from ticket 13 on).
//!
//! The caller owns the device, the surface and the frame (toile-web). For each frame it calls
//! [`ViewportRenderer::render`] with the canvas texture ([`ViewportTarget`]). The renderer owns
//! its multisampled color and depth textures, sized to the camera. On WebGPU they resolve into an
//! *Srgb texture of the renderer, which it copies into the canvas texture. (Resolving into an
//! *Srgb view of the canvas texture stores linear values in Chromium with SwiftShader: too dark.
//! A copy between a format and its *Srgb twin keeps the bytes, on every browser.) On WebGL2
//! (ticket 40) the canvas texture is *Srgb itself and cannot be a copy destination: they resolve
//! into it.
//!
//! - Five pipelines: `ground` (a fullscreen triangle), `mesh` (indexed triangles, two-sided: the
//!   avatar), `cloth` and `logo` (v2 ticket 11: the placed pieces and the cloth with their
//!   fabric's look and print, then their logos blended over them; see [`crate::look`]) and `fit`
//!   (the cloth's fit map, ticket 33: the mesh with its strain, see [`crate::fit_map`]); and the
//!   buttons and zippers on the cloth (v2 ticket 17, [`crate::trim`]; not on the fit map).
//! - Images (prints, logos) are textures with CPU mip levels ([`crate::texture`]), kept by ID
//!   ([`ViewportRenderer::set_texture`]); until an image has its texture, its print or logo is
//!   not drawn.
//! - MSAA 4×, depth `Depth32Float` reversed (clear 0, test `Greater`), both discarded after the
//!   resolve.
//! - Vertex buffers: positions and normals are `vec4<f32>` (16-byte stride), u32 indices. A cloth
//!   solver can write its storage buffers in this layout and draw them without a copy. Positions
//!   from the CPU (the placed pieces; the CPU solver's cloth, ticket 41) go through
//!   [`CpuMesh`] (`queue.write_buffer`).
//! - The fit map's strain kernel is a compute pass: only where the device has compute shaders
//!   (WebGPU; [`StrainPipeline::supported`]). Without it (WebGL2) the caller gives the strains
//!   from the CPU ([`ViewportRenderer::set_fit_strains`], ticket 41: `toile_sim::strain`).

use bytemuck::{Pod, Zeroable};
use toile_tokens::{Rgba, shared};
use wgpu::util::DeviceExt;

use crate::camera::{OrbitCamera, key_light};
use crate::cpu_mesh::CpuMesh;
use crate::fit_map::{FIT_SCALE, FitClothData, FitUniform, StrainCloth, StrainPipeline};
use crate::look::{FabricLook, Surface, TextureMap};
use crate::person::{PersonDraw, PersonSurface, Pixels};
use crate::still::Scene;
use crate::trim::{STITCH_SEGMENTS, stitch_chunks};
use crate::trim_draw::{TrimBatch, TrimDraw, TrimSource};

/// The WGSL source of the 3D viewport.
pub const SHADER: &str = include_str!(concat!(env!("OUT_DIR"), "/viewport.wgsl"));
/// Samples per pixel.
pub const SAMPLE_COUNT: u32 = 4;
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Width of the floor grid lines, CSS px.
pub const GRID_LINE_WIDTH: f32 = 1.0;

/// The colors of the 3D viewport. The same in both themes (design system: the 3D ground never
/// changes, so fabric colors read true). Everything is neutral gray: no hue near the fabric.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewportPalette {
    /// The `viewport-top` and `viewport-bottom` tokens.
    pub background_top: Rgba,
    pub background_bottom: Rgba,
    /// Floor lines every 10 cm (alpha is their opacity) and every 1 m.
    pub grid: Rgba,
    pub grid_major: Rgba,
    /// The avatar's color.
    pub avatar: Rgba,
    pub sky: Rgba,
    pub ground_light: Rgba,
    pub key: Rgba,
    /// Placed pieces and the simulated cloth before they have a fabric (tickets 14, 13):
    /// `viewport-cloth`, unbleached muslin, the cloth a toile is sewn in.
    pub cloth: Rgba,
    /// The selected pieces' highlight: `viewport-selection`.
    pub selection: Rgba,
    /// The fit map's scale (ticket 33): `map-0` (no strain) … `map-4`, the ink ramp of the
    /// design system's maps.
    pub map: [Rgba; 5],
}

impl Default for ViewportPalette {
    /// Linear sRGB. Only the background has tokens; the grid, the avatar and the lights are
    /// neutral grays chosen to read on that background (no token yet).
    fn default() -> Self {
        Self {
            background_top: shared::VIEWPORT_TOP,
            background_bottom: shared::VIEWPORT_BOTTOM,
            grid: [0.32, 0.32, 0.32, 0.35],
            grid_major: [0.32, 0.32, 0.32, 0.7],
            avatar: [0.52, 0.52, 0.52, 1.0],
            sky: [0.42, 0.42, 0.42, 1.0],
            ground_light: [0.12, 0.12, 0.12, 1.0],
            key: [0.78, 0.78, 0.78, 1.0],
            cloth: shared::VIEWPORT_CLOTH,
            selection: shared::VIEWPORT_SELECTION,
            map: [
                shared::MAP_0,
                shared::MAP_1,
                shared::MAP_2,
                shared::MAP_3,
                shared::MAP_4,
            ],
        }
    }
}

/// The `w` of the frame's eye when a person stands on the ground (else 1).
const PERSON_ON_GROUND: f32 = 2.0;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(crate) struct FrameUniform {
    view_proj: [[f32; 4]; 4],
    inverse_view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    light: [f32; 4],
    viewport: [f32; 4],
    background_top: [f32; 4],
    background_bottom: [f32; 4],
    grid: [f32; 4],
    grid_major: [f32; 4],
    sky: [f32; 4],
    ground_light: [f32; 4],
    key: [f32; 4],
}

impl FrameUniform {
    pub(crate) fn new(camera: &OrbitCamera, palette: &ViewportPalette) -> Self {
        let view_proj = camera.view_projection();
        let pixels = camera.pixels();
        let ratio = camera.pixel_ratio() as f32;
        let eye = camera.eye().as_vec3();
        let light = key_light(camera).as_vec3();
        Self {
            view_proj: view_proj.as_mat4().to_cols_array_2d(),
            inverse_view_proj: view_proj.inverse().as_mat4().to_cols_array_2d(),
            eye: eye.extend(1.0).to_array(),
            light: light.extend(0.0).to_array(),
            viewport: [
                pixels[0] as f32,
                pixels[1] as f32,
                ratio,
                (GRID_LINE_WIDTH * ratio).max(1.0),
            ],
            background_top: palette.background_top,
            background_bottom: palette.background_bottom,
            grid: palette.grid,
            grid_major: palette.grid_major,
            sky: palette.sky,
            ground_light: palette.ground_light,
            key: palette.key,
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(crate) struct MaterialUniform {
    albedo: [f32; 4],
    params: [f32; 4],
    /// rgb: the selection color, a: how much (0 for no selection).
    highlight: [f32; 4],
}

impl MaterialUniform {
    /// A matte surface with a soft rim (the avatar).
    pub(crate) fn matte(albedo: Rgba) -> Self {
        Self {
            albedo,
            params: [0.18, 0.08, 24.0, 0.0],
            highlight: [0.0; 4],
        }
    }
}

/// The look of a piece of cloth (v2 ticket 11): `Cloth` in the shader.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(crate) struct ClothUniform {
    albedo: [f32; 4],
    highlight: [f32; 4],
    weave: [f32; 4],
    fibre: [f32; 4],
    shine: [f32; 4],
    map_s: [f32; 4],
    map_t: [f32; 4],
    map_o: [f32; 4],
}

impl ClothUniform {
    /// A fabric of color `albedo` and look `look`, selected or not, with an image (`map`, if its
    /// texture is there: `has_image`).
    pub(crate) fn new(
        albedo: Rgba,
        look: &FabricLook,
        selection: Option<Rgba>,
        map: Option<&TextureMap>,
        has_image: bool,
    ) -> Self {
        let highlight = selection.map_or([0.0; 4], |[r, g, b, _]| [r, g, b, 1.0]);
        let (map_s, map_t, offset) =
            map.map_or(([0.0; 4], [0.0; 4], [0.0; 2]), |m| (m.s, m.t, m.offset));
        Self {
            albedo,
            highlight,
            weave: [
                look.weave as u32 as f32,
                look.period,
                look.relief,
                look.contrast,
            ],
            fibre: [look.slub, look.slub_length, look.twill, look.fuzz],
            shine: [look.specular, look.power, look.sheen, look.sheen_power],
            map_s,
            map_t,
            map_o: [
                offset[0],
                offset[1],
                if map.is_some() && has_image { 1.0 } else { 0.0 },
                if look.sheen_both { 1.0 } else { 0.0 },
            ],
        }
    }
}

/// The thread lines of one draw of the topstitch (v2 ticket 17): `Stitch` in the shader.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(crate) struct StitchUniform {
    color: [f32; 4],
    bounds: [f32; 4],
    /// x: how many segments, y: half the thread's width (mm), z: a stitch, w: the gap (mm).
    params: [f32; 4],
    segments: [[f32; 4]; STITCH_SEGMENTS],
    /// The length along its line at each segment's start, mm, four to a vector.
    arcs: [[f32; 4]; STITCH_SEGMENTS / 4],
}

impl StitchUniform {
    fn new(color: Rgba, segments: &[crate::trim::Segment], bounds: [f32; 4]) -> Self {
        let mut uniform = Self {
            color,
            bounds,
            params: [
                segments.len() as f32,
                (toile_engine::STITCH_WIDTH / 2.0) as f32,
                toile_engine::STITCH_DASH as f32,
                toile_engine::STITCH_GAP as f32,
            ],
            segments: [[0.0; 4]; STITCH_SEGMENTS],
            arcs: [[0.0; 4]; STITCH_SEGMENTS / 4],
        };
        for (i, &(segment, arc)) in segments.iter().enumerate() {
            uniform.segments[i] = segment;
            uniform.arcs[i / 4][i % 4] = arc;
        }
        uniform
    }
}

/// The bind groups that draw one surface: the cloth with its print, then each logo, then its
/// topstitch.
#[derive(Debug)]
struct SurfaceDraw {
    base: wgpu::BindGroup,
    logos: Vec<wgpu::BindGroup>,
    stitches: Vec<wgpu::BindGroup>,
}

/// A placed piece for [`ViewportRenderer::set_pieces`] (ticket 14).
#[derive(Debug, Clone, Copy)]
pub struct PieceMesh<'a> {
    pub mesh: MeshData<'a>,
    /// One UV per position: the grain coordinates (m) and the pattern position (mm), see
    /// [`crate::look`].
    pub uvs: &'a [[f32; 4]],
    pub selected: bool,
    /// Its fabric's color (ticket 18, linear: [`fabric_color`]; `None`: the palette's cloth
    /// color), look, print and logos (v2 ticket 11).
    pub surface: &'a Surface,
}

/// A part of the cloth with its own surface (ticket 18: the pieces' fabrics; v2 ticket 11: their
/// look, print and logos): a range of the cloth's indices (three per triangle).
#[derive(Debug, Clone, PartialEq)]
pub struct ClothPart {
    pub indices: std::ops::Range<u32>,
    pub surface: Surface,
    /// Marked as selected (v2 ticket 08).
    pub selected: bool,
}

/// A fabric color, sRGB bytes (`#rrggbb`: product data, not a token), as the linear color that
/// the renderer takes (it draws into an *Srgb target), opaque.
pub fn fabric_color(srgb: [u8; 3]) -> Rgba {
    let linear = |c: u8| {
        let c = c as f32 / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    [linear(srgb[0]), linear(srgb[1]), linear(srgb[2]), 1.0]
}

/// A triangle mesh as the renderer reads it. Positions in metres; one unit normal per position.
#[derive(Debug, Clone, Copy)]
pub struct MeshData<'a> {
    pub positions: &'a [[f32; 3]],
    pub normals: &'a [[f32; 3]],
    pub indices: &'a [u32],
}

/// A mesh whose buffers someone else writes (the cloth solver, every frame): the renderer draws
/// them as they are, no copy.
#[derive(Debug, Clone)]
pub struct MeshBuffers {
    /// `vec4<f32>` per vertex (w = 1), `VERTEX` usage.
    pub positions: wgpu::Buffer,
    /// `vec4<f32>` unit normal per vertex, `VERTEX` usage.
    pub normals: wgpu::Buffer,
    /// u32, three per triangle, `INDEX` usage.
    pub indices: wgpu::Buffer,
    pub index_count: u32,
}

/// A mesh on the GPU, with its material.
#[derive(Debug)]
pub struct GpuMesh {
    positions: wgpu::Buffer,
    normals: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
    material: wgpu::BindGroup,
}

/// A placed piece (ticket 14): its vertices from the CPU, kept from frame to frame (a change
/// writes the same buffers again), and its surface.
#[derive(Debug)]
struct PieceSlot {
    mesh: CpuMesh,
    uvs: wgpu::Buffer,
    draw: SurfaceDraw,
}

/// The simulated cloth: the solver's buffers, its UVs, and its surface without parts.
#[derive(Debug)]
struct ClothMesh {
    buffers: MeshBuffers,
    uvs: wgpu::Buffer,
    whole: SurfaceDraw,
}

/// Where a frame of the 3D view goes: the canvas texture of this frame.
#[derive(Debug, Clone, Copy)]
pub enum ViewportTarget<'a> {
    /// WebGPU: the renderer resolves into its own *Srgb texture and copies it into this texture
    /// (the renderer's format or its twin without *Srgb, `COPY_DST`).
    Copy(&'a wgpu::Texture),
    /// WebGL2: the renderer resolves into this view (the renderer's format).
    Resolve(&'a wgpu::TextureView),
}

/// The multisampled color and the depth texture for one canvas size, and the texture they
/// resolve into before the copy ([`ViewportTarget::Copy`] only).
#[derive(Debug)]
pub(crate) struct Targets {
    size: [u32; 2],
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
    resolved: Option<(wgpu::Texture, wgpu::TextureView)>,
}

/// The pipelines and buffers of one 3D viewport canvas.
#[derive(Debug)]
pub struct ViewportRenderer {
    pub(crate) format: wgpu::TextureFormat,
    ground_pipeline: wgpu::RenderPipeline,
    mesh_pipeline: wgpu::RenderPipeline,
    cloth_pipeline: wgpu::RenderPipeline,
    logo_pipeline: wgpu::RenderPipeline,
    /// Topstitch (v2 ticket 17): over the cloth and its logos, blended like them.
    stitch_pipeline: wgpu::RenderPipeline,
    stitch_layout: wgpu::BindGroupLayout,
    /// The buttons and zippers (v2 ticket 17).
    trims: TrimDraw,
    frame: wgpu::Buffer,
    frame_bind_group: wgpu::BindGroup,
    material_layout: wgpu::BindGroupLayout,
    cloth_layout: wgpu::BindGroupLayout,
    /// The images (v2 ticket 11) by ID, a white pixel for a surface without one, the samplers
    /// of a print (repeat) and a logo (clamp), and a number that changes with the images.
    textures: std::collections::HashMap<u64, wgpu::TextureView>,
    white: wgpu::TextureView,
    repeat_sampler: wgpu::Sampler,
    clamp_sampler: wgpu::Sampler,
    texture_version: u64,
    pub(crate) targets: Option<Targets>,
    /// The textures of the stills (v2 ticket 10, [`crate::still`]) while the view has its own,
    /// and what a frame draws (the view: everything; a still: less).
    pub(crate) still_targets: Option<Targets>,
    pub(crate) scene: Scene,
    frame_layout: wgpu::BindGroupLayout,
    person: Option<PersonDraw>,
    avatar: Option<GpuMesh>,
    /// The placed pieces (ticket 14), drawn after the avatar: `pieces[..piece_count]` (the
    /// others wait to be used again).
    pieces: Vec<PieceSlot>,
    piece_count: usize,
    /// The simulated cloth (ticket 13): the solver's buffers.
    cloth: Option<ClothMesh>,
    /// The parts of the cloth with their surfaces (ticket 18, v2 ticket 11). None: the whole
    /// cloth in its own surface.
    cloth_parts: Vec<(std::ops::Range<u32>, SurfaceDraw)>,
    /// What `cloth_parts` was made from, and the texture version then.
    cloth_part_list: (Vec<ClothPart>, u64),
    /// The fit map (ticket 33): on or off, its pipeline and uniform, the strain kernel, and the
    /// kernel's buffers for the cloth (made by [`Self::set_fit_cloth`], dropped with the cloth).
    pub(crate) fit_map: bool,
    fit_pipeline: wgpu::RenderPipeline,
    fit_uniform: wgpu::Buffer,
    fit_bind_group: wgpu::BindGroup,
    /// The strain kernel: only with compute shaders (not on WebGL2).
    strain: Option<StrainPipeline>,
    fit_cloth: Option<StrainCloth>,
    /// The strain of each slot from the CPU (ticket 41: a cloth without the kernel), `VERTEX |
    /// COPY_DST`; dropped with the cloth.
    fit_strains: Option<wgpu::Buffer>,
}

impl ViewportRenderer {
    /// `format` is the *Srgb format that the renderer draws in; the canvas texture has this
    /// format or its twin without the *Srgb suffix.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("viewport"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let uniform_entry = |size: usize| wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: wgpu::BufferSize::new(size as u64),
            },
            count: None,
        };
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("viewport frame"),
            entries: &[uniform_entry(std::mem::size_of::<FrameUniform>())],
        });
        let material_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("viewport material"),
            entries: &[uniform_entry(std::mem::size_of::<MaterialUniform>())],
        });
        let frame = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("viewport frame"),
            size: std::mem::size_of::<FrameUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let frame_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("viewport frame"),
            layout: &frame_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: frame.as_entire_binding(),
            }],
        });

        let ground_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("viewport ground"),
            bind_group_layouts: &[Some(&frame_layout)],
            immediate_size: 0,
        });
        let mesh_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("viewport mesh"),
            bind_group_layouts: &[Some(&frame_layout), Some(&material_layout)],
            immediate_size: 0,
        });
        // The cloth's look (v2 ticket 11): its uniform, an image and its sampler.
        let cloth_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("viewport cloth"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    ..uniform_entry(std::mem::size_of::<ClothUniform>())
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let cloth_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("viewport cloth"),
                bind_group_layouts: &[Some(&frame_layout), Some(&cloth_layout)],
                immediate_size: 0,
            });
        let fit_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("viewport fit"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 1,
                ..uniform_entry(std::mem::size_of::<FitUniform>())
            }],
        });
        let fit_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("viewport fit"),
            bind_group_layouts: &[Some(&frame_layout), Some(&fit_layout)],
            immediate_size: 0,
        });
        let fit_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("viewport fit"),
            size: std::mem::size_of::<FitUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let fit_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("viewport fit"),
            layout: &fit_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 1,
                resource: fit_uniform.as_entire_binding(),
            }],
        });
        let targets = [Some(wgpu::ColorTargetState {
            format,
            blend: None,
            write_mask: wgpu::ColorWrites::ALL,
        })];
        let multisample = wgpu::MultisampleState {
            count: SAMPLE_COUNT,
            ..Default::default()
        };

        let ground_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("viewport ground"),
            layout: Some(&ground_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("ground_vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            // Behind everything, and it does not write depth: meshes always draw over it.
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample,
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("ground_fs"),
                compilation_options: Default::default(),
                targets: &targets,
            }),
            multiview_mask: None,
            cache: None,
        });

        let vec4_buffer = |location: u32| wgpu::VertexBufferLayout {
            array_stride: 16,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: match location {
                0 => &[wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset: 0,
                    shader_location: 0,
                }],
                1 => &[wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset: 0,
                    shader_location: 1,
                }],
                _ => &[wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset: 0,
                    shader_location: 2,
                }],
            },
        };
        let primitive = wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            front_face: wgpu::FrontFace::Ccw,
            // Two-sided (cloth); the shader flips the normal of back faces.
            cull_mode: None,
            ..Default::default()
        };
        let depth_stencil = Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Greater),
            stencil: Default::default(),
            bias: Default::default(),
        });
        let mesh_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("viewport mesh"),
            layout: Some(&mesh_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("mesh_vs"),
                compilation_options: Default::default(),
                buffers: &[Some(vec4_buffer(0)), Some(vec4_buffer(1))],
            },
            primitive,
            depth_stencil: depth_stencil.clone(),
            multisample,
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("mesh_fs"),
                compilation_options: Default::default(),
                targets: &targets,
            }),
            multiview_mask: None,
            cache: None,
        });
        // The cloth with its look, and its logos over it: the same vertices (and UVs), the same
        // depth (an invariant position), blended (premultiplied alpha), no depth write.
        let cloth_buffers = [
            Some(vec4_buffer(0)),
            Some(vec4_buffer(1)),
            Some(vec4_buffer(2)),
        ];
        let cloth_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("viewport cloth"),
            layout: Some(&cloth_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("cloth_vs"),
                compilation_options: Default::default(),
                buffers: &cloth_buffers,
            },
            primitive,
            depth_stencil: depth_stencil.clone(),
            multisample,
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("cloth_fs"),
                compilation_options: Default::default(),
                targets: &targets,
            }),
            multiview_mask: None,
            cache: None,
        });
        let logo_targets = [Some(wgpu::ColorTargetState {
            format,
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            write_mask: wgpu::ColorWrites::ALL,
        })];
        let logo_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("viewport logo"),
            layout: Some(&cloth_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("cloth_vs"),
                compilation_options: Default::default(),
                buffers: &cloth_buffers,
            },
            primitive,
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample,
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("logo_fs"),
                compilation_options: Default::default(),
                targets: &logo_targets,
            }),
            multiview_mask: None,
            cache: None,
        });
        let stitch_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("viewport stitch"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    ..uniform_entry(std::mem::size_of::<ClothUniform>())
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    ..uniform_entry(std::mem::size_of::<StitchUniform>())
                },
            ],
        });
        let stitch_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("viewport stitch"),
                bind_group_layouts: &[Some(&frame_layout), Some(&stitch_layout)],
                immediate_size: 0,
            });
        let stitch_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("viewport stitch"),
            layout: Some(&stitch_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("cloth_vs"),
                compilation_options: Default::default(),
                buffers: &cloth_buffers,
            },
            primitive,
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample,
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("stitch_fs"),
                compilation_options: Default::default(),
                targets: &logo_targets,
            }),
            multiview_mask: None,
            cache: None,
        });
        let white = crate::texture::image_texture(device, queue, 1, 1, &[255; 4])
            .create_view(&Default::default());
        let sampler = |label: &str, mode: wgpu::AddressMode| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some(label),
                address_mode_u: mode,
                address_mode_v: mode,
                address_mode_w: mode,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            })
        };
        // The fit map: the cloth's positions and normals, and its strain (one f32 per slot).
        let strain_buffer = wgpu::VertexBufferLayout {
            array_stride: 4,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32,
                offset: 0,
                shader_location: 2,
            }],
        };
        let trim_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("viewport trim"),
            bind_group_layouts: &[Some(&frame_layout)],
            immediate_size: 0,
        });
        let trims = TrimDraw::new(
            device,
            &shader,
            &trim_layout,
            &targets,
            primitive,
            depth_stencil.clone(),
            multisample,
        );
        let fit_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("viewport fit"),
            layout: Some(&fit_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("fit_vs"),
                compilation_options: Default::default(),
                buffers: &[
                    Some(vec4_buffer(0)),
                    Some(vec4_buffer(1)),
                    Some(strain_buffer),
                ],
            },
            primitive,
            depth_stencil,
            multisample,
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fit_fs"),
                compilation_options: Default::default(),
                targets: &targets,
            }),
            multiview_mask: None,
            cache: None,
        });

        Self {
            format,
            ground_pipeline,
            mesh_pipeline,
            cloth_pipeline,
            logo_pipeline,
            stitch_pipeline,
            stitch_layout,
            trims,
            frame,
            frame_bind_group,
            material_layout,
            cloth_layout,
            textures: std::collections::HashMap::new(),
            white,
            repeat_sampler: sampler("print", wgpu::AddressMode::Repeat),
            clamp_sampler: sampler("logo", wgpu::AddressMode::ClampToEdge),
            texture_version: 0,
            targets: None,
            still_targets: None,
            scene: Scene::VIEW,
            frame_layout,
            person: None,
            avatar: None,
            pieces: Vec::new(),
            piece_count: 0,
            cloth: None,
            cloth_parts: Vec::new(),
            cloth_part_list: (Vec::new(), 0),
            fit_map: false,
            fit_pipeline,
            fit_uniform,
            fit_bind_group,
            strain: StrainPipeline::supported(&device.limits())
                .then(|| StrainPipeline::new(device)),
            fit_cloth: None,
            fit_strains: None,
        }
    }

    /// The textures of the person of `kind` (skin, eyes-brows-lashes, hair).
    pub fn set_person_textures(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        kind: u32,
        textures: [Pixels<'_>; 3],
    ) {
        self.person_draw(device)
            .set_textures(device, queue, kind, textures);
    }

    /// Draws this person in place of the avatar mesh, once it has the textures of its `kind`.
    pub fn set_person(&mut self, device: &wgpu::Device, kind: u32, surfaces: &[PersonSurface<'_>]) {
        self.person_draw(device)
            .set_surfaces(device, kind, surfaces);
    }

    /// The avatar mesh is drawn again.
    pub fn clear_person(&mut self) {
        if let Some(person) = &mut self.person {
            person.clear();
        }
    }

    /// The skin tone: the skin's color is multiplied by it (linear).
    pub fn set_person_tone(&mut self, device: &wgpu::Device, tone: [f32; 3]) {
        self.person_draw(device).tone = tone;
    }

    /// Whether the person is drawn in place of the avatar mesh.
    pub fn has_person(&self) -> bool {
        self.person.as_ref().is_some_and(PersonDraw::ready)
    }

    /// The person's pipelines, made when first needed (not at the start of the app).
    fn person_draw(&mut self, device: &wgpu::Device) -> &mut PersonDraw {
        self.person.get_or_insert_with(|| {
            PersonDraw::new(
                device,
                &self.frame_layout,
                self.format,
                SAMPLE_COUNT,
                DEPTH_FORMAT,
            )
        })
    }

    /// Uploads the avatar mesh (or removes it with `None`). The person was fitted to the mesh
    /// before it, so it goes: give the new one with [`ViewportRenderer::set_person`].
    pub fn set_avatar(&mut self, device: &wgpu::Device, mesh: Option<MeshData<'_>>, color: Rgba) {
        self.avatar =
            mesh.map(|mesh| self.upload(device, mesh, MaterialUniform::matte(color), "avatar"));
        self.clear_person();
    }

    /// Writes the placed pieces (ticket 14) with their surfaces (v2 ticket 11; without a color,
    /// the cloth color of `palette`); the selected ones get its selection color. Replaces the
    /// pieces of the last call. Their vertices come from the CPU: each piece keeps its buffers
    /// ([`CpuMesh`]) and the next call writes them again.
    pub fn set_pieces(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        pieces: &[PieceMesh<'_>],
        palette: &ViewportPalette,
    ) {
        for (index, piece) in pieces.iter().enumerate() {
            let selection = piece.selected.then_some(palette.selection);
            let draw = self.surface_draw(device, piece.surface, selection, palette, "piece");
            let mesh = piece.mesh;
            assert_eq!(mesh.positions.len(), piece.uvs.len(), "one UV per position");
            if index == self.pieces.len() {
                self.pieces.push(PieceSlot {
                    mesh: CpuMesh::new(device, "piece", mesh.positions.len(), mesh.indices.len()),
                    uvs: uv_buffer(device, mesh.positions.len()),
                    draw,
                });
            } else {
                self.pieces[index].draw = draw;
            }
            let slot = &mut self.pieces[index];
            if (piece.uvs.len() as u64) * 16 > slot.uvs.size() {
                slot.uvs = uv_buffer(device, piece.uvs.len());
            }
            if !piece.uvs.is_empty() {
                queue.write_buffer(&slot.uvs, 0, bytemuck::cast_slice(piece.uvs));
            }
            slot.mesh
                .write(device, queue, mesh.positions, mesh.normals, mesh.indices);
        }
        self.piece_count = pieces.len();
    }

    /// Gives the renderer the texture of an image (v2 ticket 11): RGBA, `width × height × 4`
    /// bytes (sRGB). A print or a logo of image `id` shows from the next frame. The same ID again
    /// replaces it.
    pub fn set_texture(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        id: u64,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) {
        let texture = crate::texture::image_texture(device, queue, width, height, rgba);
        self.textures
            .insert(id, texture.create_view(&Default::default()));
        self.texture_version += 1;
    }

    /// Drops the texture of an image (it is not in the project any more).
    pub fn drop_texture(&mut self, id: u64) {
        if self.textures.remove(&id).is_some() {
            self.texture_version += 1;
        }
    }

    pub fn has_texture(&self, id: u64) -> bool {
        self.textures.contains_key(&id)
    }

    /// The IDs of the images that have a texture, in increasing order.
    pub fn texture_ids(&self) -> Vec<u64> {
        let mut ids: Vec<u64> = self.textures.keys().copied().collect();
        ids.sort_unstable();
        ids
    }

    /// Changes when a texture comes or goes: surfaces made before show their images after the
    /// next [`Self::set_pieces`] (the cloth's parts follow by themselves).
    pub fn texture_version(&self) -> u64 {
        self.texture_version
    }

    /// The bind groups of a surface: its cloth with its print (if its texture is there), then its
    /// logos that have their textures.
    fn surface_draw(
        &self,
        device: &wgpu::Device,
        surface: &Surface,
        selection: Option<Rgba>,
        palette: &ViewportPalette,
        label: &str,
    ) -> SurfaceDraw {
        let color = surface.color.unwrap_or(palette.cloth);
        let texture = |map: Option<&TextureMap>| map.and_then(|m| self.textures.get(&m.image));
        let print = texture(surface.print.as_ref());
        let base = ClothUniform::new(
            color,
            &surface.look,
            selection,
            surface.print.as_ref(),
            print.is_some(),
        );
        let base = self.bind_cloth(device, &base, print, &self.repeat_sampler, label);
        let logos = surface
            .logos
            .iter()
            .filter_map(|logo| {
                let view = texture(Some(logo))?;
                let uniform = ClothUniform::new(color, &surface.look, selection, Some(logo), true);
                Some(self.bind_cloth(device, &uniform, Some(view), &self.clamp_sampler, label))
            })
            .collect();
        let cloth = ClothUniform::new(color, &surface.look, selection, None, false);
        let stitches = surface
            .stitches
            .iter()
            .flat_map(|s| {
                stitch_chunks(&s.lines)
                    .into_iter()
                    .map(|(segments, bounds)| StitchUniform::new(s.color, &segments, bounds))
            })
            .map(|uniform| self.bind_stitch(device, &cloth, &uniform, label))
            .collect();
        SurfaceDraw {
            base,
            logos,
            stitches,
        }
    }

    fn bind_stitch(
        &self,
        device: &wgpu::Device,
        cloth: &ClothUniform,
        stitch: &StitchUniform,
        label: &str,
    ) -> wgpu::BindGroup {
        let uniform = |contents: &[u8]| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage: wgpu::BufferUsages::UNIFORM,
            })
        };
        let cloth = uniform(bytemuck::bytes_of(cloth));
        let stitch = uniform(bytemuck::bytes_of(stitch));
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &self.stitch_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: cloth.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: stitch.as_entire_binding(),
                },
            ],
        })
    }

    fn bind_cloth(
        &self,
        device: &wgpu::Device,
        uniform: &ClothUniform,
        image: Option<&wgpu::TextureView>,
        sampler: &wgpu::Sampler,
        label: &str,
    ) -> wgpu::BindGroup {
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents: bytemuck::bytes_of(uniform),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &self.cloth_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(image.unwrap_or(&self.white)),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
    }

    /// The number of placed pieces it draws.
    pub fn piece_count(&self) -> usize {
        self.piece_count
    }

    pub fn has_avatar(&self) -> bool {
        self.avatar.is_some()
    }

    /// Draws the cloth from the solver's buffers (or nothing with `None`), two-sided, in `color`
    /// (with the default look) until [`Self::set_cloth_parts`] gives its parts their surfaces.
    /// Its UVs are zero until [`Self::set_cloth_uvs`].
    pub fn set_cloth(&mut self, device: &wgpu::Device, cloth: Option<MeshBuffers>, color: Rgba) {
        self.cloth_parts.clear();
        self.cloth_part_list = (Vec::new(), 0);
        self.fit_cloth = None;
        self.fit_strains = None;
        let surface = Surface {
            color: Some(color),
            ..Surface::default()
        };
        let palette = ViewportPalette::default();
        self.cloth = cloth.map(|buffers| ClothMesh {
            whole: self.surface_draw(device, &surface, None, &palette, "cloth"),
            uvs: uv_buffer(device, (buffers.positions.size() / 16) as usize),
            buffers,
        });
    }

    /// The UV of each slot of the cloth of the last [`Self::set_cloth`] (see [`crate::look`]).
    pub fn set_cloth_uvs(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, uvs: &[[f32; 4]]) {
        let Some(cloth) = &mut self.cloth else {
            return;
        };
        if (uvs.len() as u64) * 16 > cloth.uvs.size() {
            cloth.uvs = uv_buffer(device, uvs.len());
        }
        if !uvs.is_empty() {
            queue.write_buffer(&cloth.uvs, 0, bytemuck::cast_slice(uvs));
        }
    }

    pub fn has_cloth(&self) -> bool {
        self.cloth.is_some()
    }

    /// Draws each part of the cloth with its surface (ticket 18: each piece in its fabric's
    /// color; v2 ticket 11: its look, print and logos); indices outside the parts are not drawn.
    /// An empty list draws the whole cloth in the color of [`Self::set_cloth`] again. The same
    /// list as the last call changes nothing, unless a texture came or went (call it in each
    /// frame).
    pub fn set_cloth_parts(
        &mut self,
        device: &wgpu::Device,
        parts: &[ClothPart],
        palette: &ViewportPalette,
    ) {
        if self.cloth_part_list.0 == parts && self.cloth_part_list.1 == self.texture_version {
            return;
        }
        self.cloth_part_list = (parts.to_vec(), self.texture_version);
        self.cloth_parts = parts
            .iter()
            .map(|part| {
                let selection = part.selected.then_some(palette.selection);
                let draw =
                    self.surface_draw(device, &part.surface, selection, palette, "cloth part");
                (part.indices.clone(), draw)
            })
            .collect();
    }

    /// The buttons and zippers on the cloth and on the placed pieces (v2 ticket 17): replaces
    /// those of the last call. Call it again after a new cloth or new pieces; each frame copies
    /// their anchors from the meshes on the GPU.
    pub fn set_trims(&mut self, device: &wgpu::Device, trims: &[TrimBatch]) {
        self.trims.set(device, trims);
    }

    /// How many buttons, sliders, pulls and segments of tape it draws.
    pub fn trim_count(&self) -> u32 {
        self.trims.instance_count()
    }

    /// Shows the fit map (ticket 33) on the cloth, or the fabric colors. The map needs the
    /// cloth's rest shape: see [`Self::wants_fit_cloth`].
    pub fn set_fit_map(&mut self, on: bool) {
        self.fit_map = on;
    }

    pub fn fit_map(&self) -> bool {
        self.fit_map
    }

    /// True if the map is on and the cloth has no rest shape for it yet: call
    /// [`Self::set_fit_cloth`] (after each [`Self::set_cloth`]).
    pub fn wants_fit_cloth(&self) -> bool {
        self.fit_map && self.cloth.is_some() && self.fit_cloth.is_none()
    }

    /// Gives the strain kernel the rest shape of the cloth of the last [`Self::set_cloth`] (its
    /// slots are the cloth's vertices), or drops it with `None`. Without a cloth, or without a
    /// kernel (WebGL2), it does nothing.
    pub fn set_fit_cloth(&mut self, device: &wgpu::Device, data: Option<FitClothData<'_>>) {
        self.fit_cloth = match (&self.cloth, &self.strain, data) {
            (Some(cloth), Some(strain), Some(data)) => Some(StrainCloth::new(
                device,
                strain,
                &cloth.buffers.positions,
                data,
            )),
            _ => None,
        };
    }

    /// The strain of each slot of the cloth of the last [`Self::set_cloth`] (%, one per vertex),
    /// for a device without the strain kernel (WebGL2, ticket 41): the map draws these until
    /// the next call. With the kernel the map draws the kernel's.
    pub fn set_fit_strains(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, strains: &[f32]) {
        let size = (strains.len().max(1) * 4) as u64;
        let buffer = match self.fit_strains.take() {
            Some(buffer) if buffer.size() >= size => buffer,
            _ => device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("fit map strains"),
                size,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        };
        if !strains.is_empty() {
            queue.write_buffer(&buffer, 0, bytemuck::cast_slice(strains));
        }
        self.fit_strains = Some(buffer);
    }

    /// The strain kernel's buffers for the cloth, if it has them (the strain of each slot after
    /// the last frame drawn with the map on, or [`StrainCloth::encode`]).
    pub fn fit_cloth(&self) -> Option<&StrainCloth> {
        self.fit_cloth.as_ref()
    }

    /// The strain kernel's pipeline (it can run on other buffers too: the browser test's strip),
    /// if the device has compute shaders.
    pub fn strain_pipeline(&self) -> Option<&StrainPipeline> {
        self.strain.as_ref()
    }

    fn material(
        &self,
        device: &wgpu::Device,
        uniform: MaterialUniform,
        label: &str,
    ) -> wgpu::BindGroup {
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents: bytemuck::bytes_of(&uniform),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        self.bind_material(device, &buffer, label)
    }

    fn bind_material(
        &self,
        device: &wgpu::Device,
        buffer: &wgpu::Buffer,
        label: &str,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &self.material_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        })
    }

    fn upload(
        &self,
        device: &wgpu::Device,
        mesh: MeshData<'_>,
        material: MaterialUniform,
        label: &str,
    ) -> GpuMesh {
        let vec4 = |values: &[[f32; 3]], w: f32| -> Vec<[f32; 4]> {
            values.iter().map(|&[x, y, z]| [x, y, z, w]).collect()
        };
        let buffer = |contents: &[u8], usage: wgpu::BufferUsages| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            })
        };
        // An empty buffer cannot be bound: keep at least one element.
        let indices: &[u32] = if mesh.indices.is_empty() {
            &[0]
        } else {
            mesh.indices
        };
        GpuMesh {
            positions: buffer(
                bytemuck::cast_slice(&vec4(mesh.positions, 1.0)),
                wgpu::BufferUsages::VERTEX,
            ),
            normals: buffer(
                bytemuck::cast_slice(&vec4(mesh.normals, 0.0)),
                wgpu::BufferUsages::VERTEX,
            ),
            indices: buffer(bytemuck::cast_slice(indices), wgpu::BufferUsages::INDEX),
            index_count: mesh.indices.len() as u32,
            material: self.material(device, material, label),
        }
    }

    /// Makes the multisampled color and depth textures again if the size changed (and the
    /// texture they resolve into if `copy`).
    fn ensure_targets(&mut self, device: &wgpu::Device, size: [u32; 2], copy: bool) {
        if self
            .targets
            .as_ref()
            .is_some_and(|t| t.size == size && t.resolved.is_some() == copy)
        {
            return;
        }
        let texture = |label: &str, format, sample_count, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: size[0],
                    height: size[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let attachment = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let resolved = copy.then(|| {
            let resolved = texture(
                "viewport resolved",
                self.format,
                1,
                attachment | wgpu::TextureUsages::COPY_SRC,
            );
            let view = resolved.create_view(&Default::default());
            (resolved, view)
        });
        self.targets = Some(Targets {
            size,
            color: texture("viewport color", self.format, SAMPLE_COUNT, attachment)
                .create_view(&Default::default()),
            depth: texture("viewport depth", DEPTH_FORMAT, SAMPLE_COUNT, attachment)
                .create_view(&Default::default()),
            resolved,
        });
    }

    /// Records one frame into `encoder`: the ground, then the meshes, into `target` (the canvas
    /// texture of the camera's pixel size; see [`ViewportTarget`]).
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: ViewportTarget<'_>,
        camera: &OrbitCamera,
        palette: &ViewportPalette,
    ) {
        if !camera.has_area() {
            return;
        }
        let copy = matches!(target, ViewportTarget::Copy(_));
        self.ensure_targets(device, camera.pixels(), copy);
        let mut frame = FrameUniform::new(camera, palette);
        // The inside of the fabric in a still (the shader reads the light's unused w).
        frame.light[3] = self.scene.inside;
        let person = self
            .person
            .as_ref()
            .filter(|p| self.scene.avatar && p.ready());
        if let Some(person) = person {
            person.prepare(queue, camera);
            // The ground adds a soft shadow under each foot of a person.
            frame.eye[3] = PERSON_ON_GROUND;
        }
        queue.write_buffer(&self.frame, 0, bytemuck::bytes_of(&frame));
        // The fit map: the strain at the positions of this frame, before they are drawn (the
        // kernel's, or the CPU's without the kernel).
        let fit = if self.fit_map && self.cloth.is_some() {
            match (&self.fit_cloth, &self.fit_strains) {
                (Some(kernel), _) => {
                    kernel.encode(encoder);
                    Some(kernel.strains().clone())
                }
                (None, Some(strains)) => Some(strains.clone()),
                (None, None) => None,
            }
        } else {
            None
        };
        if fit.is_some() {
            queue.write_buffer(
                &self.fit_uniform,
                0,
                bytemuck::bytes_of(&FitUniform::new(palette.map, &FIT_SCALE)),
            );
        }
        // The anchors of the trims, from the positions of this frame.
        let trim_source = |source: TrimSource| match source {
            TrimSource::Cloth => self
                .cloth
                .as_ref()
                .filter(|c| c.buffers.index_count > 0)
                .map(|c| c.buffers.positions.clone()),
            TrimSource::Piece(i) => self.pieces[..self.piece_count]
                .get(i)
                .map(|p| p.mesh.buffers().positions),
        };
        if fit.is_none() {
            self.trims.encode(encoder, trim_source);
        }
        let targets = self.targets.as_ref().expect("made above");
        let resolve_target = match (target, &targets.resolved) {
            (ViewportTarget::Resolve(view), _) => view,
            (ViewportTarget::Copy(_), Some((_, view))) => view,
            (ViewportTarget::Copy(_), None) => unreachable!("made for a copy above"),
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("viewport"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &targets.color,
                depth_slice: None,
                resolve_target: Some(resolve_target),
                ops: wgpu::Operations {
                    // The ground paints every pixel (a still without it keeps this color).
                    load: wgpu::LoadOp::Clear(self.scene.clear),
                    store: wgpu::StoreOp::Discard,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &targets.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, &self.frame_bind_group, &[]);
        if self.scene.ground {
            pass.set_pipeline(&self.ground_pipeline);
            pass.draw(0..3, 0..1);
        }
        // The avatar: the person, or the mannequin until the person is there.
        if let Some(person) = person {
            person.draw(&mut pass, self.scene.full, false);
        }
        let avatar = self
            .avatar
            .as_ref()
            .filter(|_| self.scene.avatar && person.is_none());
        if let Some(avatar) = avatar.filter(|a| a.index_count > 0) {
            pass.set_pipeline(&self.mesh_pipeline);
            pass.set_vertex_buffer(0, avatar.positions.slice(..));
            pass.set_vertex_buffer(1, avatar.normals.slice(..));
            pass.set_index_buffer(avatar.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.set_bind_group(1, &avatar.material, &[]);
            pass.draw_indexed(0..avatar.index_count, 0, 0..1);
        }
        // A surface over a range of the bound indices: the cloth, then its logos.
        let draw_surface =
            |pass: &mut wgpu::RenderPass<'_>, draw: &SurfaceDraw, range: std::ops::Range<u32>| {
                pass.set_pipeline(&self.cloth_pipeline);
                pass.set_bind_group(1, &draw.base, &[]);
                pass.draw_indexed(range.clone(), 0, 0..1);
                if !draw.logos.is_empty() {
                    pass.set_pipeline(&self.logo_pipeline);
                    for logo in &draw.logos {
                        pass.set_bind_group(1, logo, &[]);
                        pass.draw_indexed(range.clone(), 0, 0..1);
                    }
                }
                if !draw.stitches.is_empty() {
                    pass.set_pipeline(&self.stitch_pipeline);
                    for stitch in &draw.stitches {
                        pass.set_bind_group(1, stitch, &[]);
                        pass.draw_indexed(range.clone(), 0, 0..1);
                    }
                }
            };
        // The placed pieces.
        for piece in &self.pieces[..self.piece_count] {
            let mesh = piece.mesh.buffers();
            if mesh.index_count == 0 {
                continue;
            }
            pass.set_vertex_buffer(0, mesh.positions.slice(..));
            pass.set_vertex_buffer(1, mesh.normals.slice(..));
            pass.set_vertex_buffer(2, piece.uvs.slice(..));
            pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
            draw_surface(&mut pass, &piece.draw, 0..mesh.index_count);
        }
        // The cloth.
        let shown_cloth = self.cloth.as_ref().filter(|_| self.scene.cloth);
        if let Some(cloth) = shown_cloth.filter(|c| c.buffers.index_count > 0) {
            let mesh = &cloth.buffers;
            pass.set_vertex_buffer(0, mesh.positions.slice(..));
            pass.set_vertex_buffer(1, mesh.normals.slice(..));
            pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
            if let Some(strains) = &fit {
                // The whole cloth in the color of its strain (not its fabrics').
                pass.set_pipeline(&self.fit_pipeline);
                pass.set_bind_group(1, &self.fit_bind_group, &[]);
                pass.set_vertex_buffer(2, strains.slice(..));
                pass.draw_indexed(0..mesh.index_count, 0, 0..1);
            } else {
                pass.set_vertex_buffer(2, cloth.uvs.slice(..));
                if self.cloth_parts.is_empty() {
                    draw_surface(&mut pass, &cloth.whole, 0..mesh.index_count);
                }
                for (range, draw) in &self.cloth_parts {
                    let range = range.start.min(mesh.index_count)..range.end.min(mesh.index_count);
                    if !range.is_empty() {
                        draw_surface(&mut pass, draw, range);
                    }
                }
            }
        }
        if fit.is_none() {
            self.trims.draw(&mut pass, |source| match source {
                TrimSource::Cloth => shown_cloth.is_some(),
                TrimSource::Piece(i) => i < self.piece_count,
            });
        }
        // The person's blended cards (brows, lashes) come last, over the skin; the depth test
        // hides them behind cloth.
        if let Some(person) = person {
            person.draw(&mut pass, self.scene.full, true);
        }
        drop(pass);
        if let (ViewportTarget::Copy(target), Some((resolved, _))) = (target, &targets.resolved) {
            let size = target.size();
            encoder.copy_texture_to_texture(
                resolved.as_image_copy(),
                target.as_image_copy(),
                wgpu::Extent3d {
                    width: size.width.min(targets.size[0]),
                    height: size.height.min(targets.size[1]),
                    depth_or_array_layers: 1,
                },
            );
        }
    }
}

/// A buffer of UVs (`vec4<f32>` per vertex), at least one.
fn uv_buffer(device: &wgpu::Device, vertices: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("uvs"),
        size: (vertices.max(1) * 16) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fabric_color_is_linear() {
        assert_eq!(fabric_color([0, 0, 0]), [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(fabric_color([255, 255, 255]), [1.0, 1.0, 1.0, 1.0]);
        // sRGB 0.5 is about 0.214 linear.
        let [r, ..] = fabric_color([128, 0, 0]);
        assert!((r - 0.2158).abs() < 1.0e-3, "{r}");
    }

    fn module() -> naga::Module {
        naga::front::wgsl::parse_str(SHADER).expect("the WGSL parses")
    }

    #[test]
    fn the_shader_is_valid_wgsl() {
        let module = module();
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .expect("the WGSL is valid");
        for entry in [
            "ground_vs",
            "ground_fs",
            "mesh_vs",
            "mesh_fs",
            "fit_vs",
            "fit_fs",
            "cloth_vs",
            "cloth_fs",
            "logo_fs",
            "trim_vs",
            "trim_fs",
            "stitch_fs",
        ] {
            assert!(
                module.entry_points.iter().any(|e| e.name == entry),
                "{entry}"
            );
        }
    }

    /// WebGL2 (ticket 40): naga writes each entry point as GLSL ES 3.00, as wgpu's GL backend
    /// does (no storage buffers, no compute in the 3D view's shader).
    #[test]
    fn the_shader_writes_as_glsl_es_300() {
        use naga::back::glsl;
        let module = module();
        let info = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap();
        for (entry, stage) in [
            ("ground_vs", naga::ShaderStage::Vertex),
            ("ground_fs", naga::ShaderStage::Fragment),
            ("mesh_vs", naga::ShaderStage::Vertex),
            ("mesh_fs", naga::ShaderStage::Fragment),
            ("cloth_vs", naga::ShaderStage::Vertex),
            ("cloth_fs", naga::ShaderStage::Fragment),
            ("logo_fs", naga::ShaderStage::Fragment),
            ("fit_fs", naga::ShaderStage::Fragment),
            ("trim_vs", naga::ShaderStage::Vertex),
            ("trim_fs", naga::ShaderStage::Fragment),
            ("stitch_fs", naga::ShaderStage::Fragment),
        ] {
            let options = glsl::Options {
                version: glsl::Version::Embedded {
                    version: 300,
                    is_webgl: true,
                },
                ..Default::default()
            };
            let pipeline = glsl::PipelineOptions {
                shader_stage: stage,
                entry_point: entry.into(),
                multiview: None,
            };
            let mut out = String::new();
            let mut writer = glsl::Writer::new(
                &mut out,
                &module,
                &info,
                &options,
                &pipeline,
                naga::proc::BoundsCheckPolicies::default(),
            )
            .unwrap_or_else(|e| panic!("{entry}: {e}"));
            writer.write().unwrap_or_else(|e| panic!("{entry}: {e}"));
            assert!(out.starts_with("#version 300 es"), "{entry}");
        }
    }

    #[test]
    fn the_uniform_layouts_match_the_shader() {
        let module = module();
        let mut layouter = naga::proc::Layouter::default();
        layouter.update(module.to_ctx()).unwrap();
        let size_of = |name: &str| {
            let (handle, _) = module
                .types
                .iter()
                .find(|(_, ty)| ty.name.as_deref() == Some(name))
                .unwrap();
            layouter[handle].size as usize
        };
        assert_eq!(size_of("Frame"), std::mem::size_of::<FrameUniform>());
        assert_eq!(size_of("Material"), std::mem::size_of::<MaterialUniform>());
        assert_eq!(size_of("Cloth"), std::mem::size_of::<ClothUniform>());
        assert_eq!(size_of("Stitch"), std::mem::size_of::<StitchUniform>());
    }

    #[test]
    fn the_frame_uniform_follows_the_camera_and_the_tokens() {
        let mut camera = OrbitCamera::new();
        camera.set_size([400.0, 300.0], [800, 600]);
        camera.reset();
        let palette = ViewportPalette::default();
        let frame = FrameUniform::new(&camera, &palette);
        assert_eq!(frame.viewport, [800.0, 600.0, 2.0, 2.0]);
        assert_eq!(frame.background_top, toile_tokens::shared::VIEWPORT_TOP);
        assert_eq!(
            frame.background_bottom,
            toile_tokens::shared::VIEWPORT_BOTTOM
        );
        // The inverse really is the inverse.
        let view_proj = glam::Mat4::from_cols_array_2d(&frame.view_proj);
        let inverse = glam::Mat4::from_cols_array_2d(&frame.inverse_view_proj);
        assert!((view_proj * inverse).abs_diff_eq(glam::Mat4::IDENTITY, 1e-4));
        assert_eq!(frame.eye[..3], camera.eye().as_vec3().to_array());
    }

    #[test]
    fn the_fit_map_colors_are_the_map_tokens() {
        let palette = ViewportPalette::default();
        assert_eq!(palette.map[0], toile_tokens::shared::MAP_0);
        assert_eq!(palette.map[4], toile_tokens::shared::MAP_4);
        // Lightness falls at every stop (the design system's ink ramp).
        let luminance = |[r, g, b, _]: Rgba| 0.2126 * r + 0.7152 * g + 0.0722 * b;
        for pair in palette.map.windows(2) {
            assert!(luminance(pair[0]) > luminance(pair[1]), "{pair:?}");
        }
    }

    #[test]
    fn the_viewport_colors_are_neutral_gray() {
        let palette = ViewportPalette::default();
        for color in [
            palette.background_top,
            palette.background_bottom,
            palette.grid,
            palette.grid_major,
            palette.avatar,
            palette.sky,
            palette.ground_light,
            palette.key,
        ] {
            assert!(color[0] == color[1] && color[1] == color[2], "{color:?}");
        }
    }
}
