//! The person in the 3D view (v2 ticket 22): drawn in place of the mannequin, with textures and
//! lights of its own (person.wgsl). The garment and the mannequin are drawn as before.
//!
//! The renderer takes the person as data: its surfaces (vertices fitted to the body, the full
//! triangles and lighter ones for the live view) and three textures. Without the textures of its
//! kind, the person is not drawn: the base layer is painted in the skin texture, and a person is
//! never shown without it.

use wgpu::util::DeviceExt as _;

use crate::camera::OrbitCamera;
use crate::passes::Config;
use crate::texture::image_texture;

/// The surfaces of the person (person.wgsl), without their light: person_live.wgsl (the view) or
/// the studio's (studio.rs) comes after it.
pub(crate) const PERSON_SHADER: &str = include_str!(concat!(env!("OUT_DIR"), "/person.wgsl"));
pub(crate) const PERSON_LIVE: &str = include_str!(concat!(env!("OUT_DIR"), "/person_live.wgsl"));

/// Skin, eyes, cards, hair, shoes.
pub(crate) type PersonPipelines = [wgpu::RenderPipeline; 5];

/// What a surface of the person is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonMaterial {
    /// The skin with the base layer (the skin texture).
    Skin,
    /// The detail texture, opaque.
    Eyes,
    /// The detail texture, blended.
    Brows,
    /// The detail texture, blended.
    Lashes,
    /// The hair texture, cut out.
    Hair,
    /// One color.
    Shoes,
}

/// A vertex of the person.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct PersonVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// Origin at the bottom left of the texture.
    pub uv: [f32; 2],
    /// How open the vertex is to the light from around it, 0 to 1.
    pub occlusion: f32,
    /// For hair, the way of the strand.
    pub tangent: [f32; 3],
}

/// One surface of the person.
#[derive(Debug, Clone)]
pub struct PersonSurface<'a> {
    pub material: PersonMaterial,
    /// sRGB, for a surface without a texture.
    pub color: [u8; 3],
    pub vertices: &'a [PersonVertex],
    /// Three per triangle, counter-clockwise seen from outside.
    pub indices: &'a [u32],
    /// Lighter triangles over the same vertices for the live view; empty: `indices`.
    pub live: &'a [u32],
}

/// The pixels of a texture: `width × height × 4` bytes, sRGB and alpha. The cut-outs (details and
/// hair) have their color carried into their transparent pixels (the app does it, with the
/// person's module), so that the filtering at an edge does not mix in black.
#[derive(Debug, Clone, Copy)]
pub struct Pixels<'a> {
    pub width: u32,
    pub height: u32,
    pub rgba: &'a [u8],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct PersonUniform {
    right: [f32; 4],
    up: [f32; 4],
    back: [f32; 4],
    tone: [f32; 4],
}

impl PersonUniform {
    fn new(camera: &OrbitCamera, tone: [f32; 3]) -> Self {
        let back = (camera.eye() - camera.target()).normalize_or(glam::DVec3::Z);
        let right = glam::DVec3::Y.cross(back).normalize_or(glam::DVec3::X);
        let up = back.cross(right);
        let pack = |v: glam::DVec3| v.as_vec3().extend(0.0).to_array();
        Self {
            right: pack(right),
            up: pack(up),
            back: pack(back),
            tone: [tone[0], tone[1], tone[2], 1.0],
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct SurfaceUniform {
    color: [f32; 4],
}

/// A surface on the GPU.
#[derive(Debug)]
struct Drawn {
    material: PersonMaterial,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
    live: Option<(wgpu::Buffer, u32)>,
    uniform: wgpu::Buffer,
}

#[derive(Debug)]
struct Textures {
    kind: u32,
    skin: wgpu::TextureView,
    detail: wgpu::TextureView,
    hair: wgpu::TextureView,
}

/// The pipelines of the person and what it draws now.
#[derive(Debug)]
pub(crate) struct PersonDraw {
    layout: wgpu::BindGroupLayout,
    /// Skin, eyes, brows and lashes, hair, shoes.
    pipelines: [wgpu::RenderPipeline; 5],
    sampler: wgpu::Sampler,
    uniform: wgpu::Buffer,
    pub(crate) tone: [f32; 3],
    textures: Option<Textures>,
    kind: u32,
    surfaces: Vec<Drawn>,
    /// Where the left foot stands (x, z; the right one mirrors it): the middle of its shoe.
    pub(crate) feet: Option<[f32; 2]>,
    /// One per surface; made when the textures and the surfaces are of the same kind.
    bindings: Vec<wgpu::BindGroup>,
}

impl PersonDraw {
    pub(crate) fn new(
        device: &wgpu::Device,
        frame_layout: &wgpu::BindGroupLayout,
        format: wgpu::TextureFormat,
        samples: u32,
        depth_format: wgpu::TextureFormat,
    ) -> Self {
        let uniform_entry = |binding: u32, size: usize| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: wgpu::BufferSize::new(size as u64),
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("person"),
            entries: &[
                uniform_entry(0, std::mem::size_of::<PersonUniform>()),
                uniform_entry(1, std::mem::size_of::<SurfaceUniform>()),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("person"),
            source: wgpu::ShaderSource::Wgsl(format!("{PERSON_SHADER}{PERSON_LIVE}").into()),
        });
        let pipelines = Self::make_pipelines(
            device,
            &layout,
            Config {
                shader: &shader,
                format,
                samples,
                studio: None,
                shade: true,
                ground: "",
                ground_behind: false,
            },
            frame_layout,
            depth_format,
            None,
        );
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("person"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 1,
            ..Default::default()
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("person"),
            size: std::mem::size_of::<PersonUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            layout,
            pipelines,
            sampler,
            uniform,
            tone: [1.0; 3],
            textures: None,
            kind: 0,
            surfaces: Vec::new(),
            feet: None,
            bindings: Vec::new(),
        }
    }

    /// The pipelines of one set of passes.
    pub(crate) fn make_pipelines(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        config: Config<'_>,
        frame_layout: &wgpu::BindGroupLayout,
        depth_format: wgpu::TextureFormat,
        // Without shading, the fragment stage that still cuts the hair out.
        depth_cut: Option<&str>,
    ) -> PersonPipelines {
        let mut groups = vec![Some(frame_layout), Some(layout)];
        if let Some(studio) = config.studio {
            groups.push(Some(studio));
        }
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("person"),
            bind_group_layouts: &groups,
            immediate_size: 0,
        });
        let attributes = wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32, 4 => Float32x3
        ];
        // Cut by the samples, the color replaces what is behind, but the alpha (the share of the
        // samples) must not: it would leave holes in the skin and the background behind the hair.
        const CUT_BLEND: wgpu::BlendState = wgpu::BlendState {
            color: wgpu::BlendComponent::REPLACE,
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        };
        // Blended by the alpha of what is drawn already. Where that is empty past the figure's
        // outline (a final picture; a still without a background) a card leaves nothing there: a
        // thin dark card was a pale wisp against a light background. Over an opaque background
        // (the live view; a quick picture with a background color) this is a plain alpha blend,
        // and a card's tip past the outline shows. The color comes premultiplied.
        const ON_TOP: wgpu::BlendState = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::DstAlpha,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        };
        // One function for all five (a table): `blend`, over what is drawn, without a depth of
        // its own; `cut`, by the samples.
        const PIPELINES: [(&str, Option<wgpu::Face>, bool, bool); 5] = [
            ("skin_fs", Some(wgpu::Face::Back), false, false),
            ("eyes_fs", None, false, false),
            ("card_fs", None, true, false),
            ("hair_fs", None, false, true),
            ("shoes_fs", None, false, false),
        ];
        PIPELINES.map(|(entry, cull, blend, cut)| {
            let targets = [Some(wgpu::ColorTargetState {
                format: config.format,
                blend: if blend {
                    Some(ON_TOP)
                } else {
                    (cut && config.samples > 1).then_some(CUT_BLEND)
                },
                write_mask: wgpu::ColorWrites::ALL,
            })];
            // The fragment stage and its targets: with shading, the surface's own; without, only
            // the one that cuts the hair out.
            let fragment = if config.shade {
                Some((entry, &targets[..]))
            } else {
                depth_cut.filter(|_| cut).map(|entry| (entry, &[][..]))
            };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: config.shader,
                    entry_point: Some("person_vs"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<PersonVertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &attributes,
                    })],
                },
                primitive: wgpu::PrimitiveState {
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: cull,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: depth_format,
                    depth_write_enabled: Some(!blend),
                    depth_compare: Some(if blend {
                        wgpu::CompareFunction::GreaterEqual
                    } else {
                        wgpu::CompareFunction::Greater
                    }),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: config.samples,
                    alpha_to_coverage_enabled: cut && config.samples > 1,
                    ..Default::default()
                },
                fragment: fragment.map(|(entry, targets)| wgpu::FragmentState {
                    module: config.shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets,
                }),
                multiview_mask: None,
                cache: None,
            })
        })
    }

    pub(crate) fn pipelines(&self) -> &PersonPipelines {
        &self.pipelines
    }

    pub(crate) fn layout(&self) -> &wgpu::BindGroupLayout {
        &self.layout
    }

    /// The textures of one kind of person.
    pub(crate) fn set_textures(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        kind: u32,
        [skin, detail, hair]: [Pixels<'_>; 3],
    ) {
        let view = |p: Pixels<'_>| {
            image_texture(device, queue, p.width, p.height, p.rgba).create_view(&Default::default())
        };
        self.textures = Some(Textures {
            kind,
            skin: view(skin),
            detail: view(detail),
            hair: view(hair),
        });
        self.bind(device);
    }

    /// The surfaces of a fitted person of `kind`, or none.
    pub(crate) fn set_surfaces(
        &mut self,
        device: &wgpu::Device,
        kind: u32,
        surfaces: &[PersonSurface<'_>],
    ) {
        let buffer = |contents: &[u8], usage: wgpu::BufferUsages| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("person"),
                contents,
                usage,
            })
        };
        let index = wgpu::BufferUsages::INDEX;
        self.kind = kind;
        self.feet = left_foot(surfaces);
        self.surfaces = surfaces
            .iter()
            .filter(|s| !s.indices.is_empty() && !s.vertices.is_empty())
            .map(|s| {
                let color = crate::viewport::fabric_color(s.color);
                Drawn {
                    material: s.material,
                    vertices: buffer(bytemuck::cast_slice(s.vertices), wgpu::BufferUsages::VERTEX),
                    indices: buffer(bytemuck::cast_slice(s.indices), index),
                    count: s.indices.len() as u32,
                    live: (!s.live.is_empty()).then(|| {
                        (
                            buffer(bytemuck::cast_slice(s.live), index),
                            s.live.len() as u32,
                        )
                    }),
                    uniform: buffer(
                        bytemuck::bytes_of(&SurfaceUniform { color }),
                        wgpu::BufferUsages::UNIFORM,
                    ),
                }
            })
            .collect();
        self.bind(device);
    }

    pub(crate) fn clear(&mut self) {
        self.surfaces.clear();
        self.bindings.clear();
    }

    fn bind(&mut self, device: &wgpu::Device) {
        self.bindings.clear();
        let Some(textures) = self.textures.as_ref().filter(|t| t.kind == self.kind) else {
            return;
        };
        self.bindings = self
            .surfaces
            .iter()
            .map(|surface| {
                let image = match surface.material {
                    PersonMaterial::Hair => &textures.hair,
                    PersonMaterial::Skin => &textures.skin,
                    _ => &textures.detail,
                };
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("person"),
                    layout: &self.layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: self.uniform.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: surface.uniform.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::TextureView(image),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: wgpu::BindingResource::Sampler(&self.sampler),
                        },
                    ],
                })
            })
            .collect();
    }

    /// Whether there is a person to draw: surfaces and the textures of their kind.
    pub(crate) fn ready(&self) -> bool {
        !self.surfaces.is_empty() && self.bindings.len() == self.surfaces.len()
    }

    /// The camera and the skin tone of this frame.
    pub(crate) fn prepare(&self, queue: &wgpu::Queue, camera: &OrbitCamera) {
        queue.write_buffer(
            &self.uniform,
            0,
            bytemuck::bytes_of(&PersonUniform::new(camera, self.tone)),
        );
    }

    /// Draws the opaque surfaces and the hair (`blended` false), or the blended cards over all
    /// that is drawn (`blended` true). `full`: all triangles (a picture), not the live view's.
    /// The frame's bind group is at 0.
    pub(crate) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipelines: &PersonPipelines,
        full: bool,
        blended: bool,
    ) {
        for (surface, binding) in self.surfaces.iter().zip(&self.bindings) {
            let (pipeline, cards) = match surface.material {
                PersonMaterial::Skin => (0, false),
                PersonMaterial::Eyes => (1, false),
                PersonMaterial::Brows | PersonMaterial::Lashes => (2, true),
                PersonMaterial::Hair => (3, false),
                PersonMaterial::Shoes => (4, false),
            };
            if cards != blended {
                continue;
            }
            let (indices, count) = match &surface.live {
                Some((indices, count)) if !full => (indices, *count),
                _ => (&surface.indices, surface.count),
            };
            pass.set_pipeline(&pipelines[pipeline]);
            pass.set_bind_group(1, binding, &[]);
            pass.set_vertex_buffer(0, surface.vertices.slice(..));
            pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..count, 0, 0..1);
        }
    }
}

/// The middle (x, z) of what the shoes cover on the left side (+x); `None` without shoes.
fn left_foot(surfaces: &[PersonSurface<'_>]) -> Option<[f32; 2]> {
    let (low, high) = surfaces
        .iter()
        .filter(|s| s.material == PersonMaterial::Shoes)
        .flat_map(|s| s.vertices)
        .map(|v| glam::Vec3::from(v.position))
        .filter(|p| p.x > 0.0)
        .fold((glam::Vec3::MAX, glam::Vec3::MIN), |(low, high), p| {
            (low.min(p), high.max(p))
        });
    (low.x <= high.x).then(|| [(low.x + high.x) / 2.0, (low.z + high.z) / 2.0])
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENTRIES: [(&str, naga::ShaderStage); 6] = [
        ("person_vs", naga::ShaderStage::Vertex),
        ("skin_fs", naga::ShaderStage::Fragment),
        ("eyes_fs", naga::ShaderStage::Fragment),
        ("card_fs", naga::ShaderStage::Fragment),
        ("hair_fs", naga::ShaderStage::Fragment),
        ("shoes_fs", naga::ShaderStage::Fragment),
    ];

    fn module() -> (naga::Module, naga::valid::ModuleInfo) {
        let module = naga::front::wgsl::parse_str(&format!("{PERSON_SHADER}{PERSON_LIVE}"))
            .expect("the WGSL parses");
        let info = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .expect("the WGSL is valid");
        (module, info)
    }

    #[test]
    fn the_shader_writes_as_glsl_es_300_for_webgl2() {
        let (module, info) = module();
        crate::assert_writes_glsl_es_300(&module, &info, &ENTRIES);
    }

    #[test]
    fn the_feet_are_the_middle_of_the_left_shoe() {
        let at = |x, z| PersonVertex {
            position: [x, 0.0, z],
            ..Default::default()
        };
        let vertices = [at(0.05, -0.1), at(0.15, 0.2), at(-0.3, 0.9)];
        let shoes = PersonSurface {
            material: PersonMaterial::Shoes,
            color: [0; 3],
            vertices: &vertices,
            indices: &[],
            live: &[],
        };
        assert_eq!(left_foot(std::slice::from_ref(&shoes)), Some([0.1, 0.05]));
        let skin = PersonSurface {
            material: PersonMaterial::Skin,
            ..shoes
        };
        assert_eq!(left_foot(&[skin]), None);
    }

    #[test]
    fn the_uniform_layouts_match_the_shader() {
        let (module, _) = module();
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
        assert_eq!(
            size_of("Frame"),
            std::mem::size_of::<crate::viewport::FrameUniform>()
        );
        assert_eq!(size_of("Person"), std::mem::size_of::<PersonUniform>());
        assert_eq!(size_of("Surface"), std::mem::size_of::<SurfaceUniform>());
    }
}
