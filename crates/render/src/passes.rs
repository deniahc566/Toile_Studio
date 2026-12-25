//! The pipelines that draw the 3D view's meshes, made for the view, for the passes of a final
//! picture and for their shadow maps (studio.rs): the same vertices and the same draws.

use crate::trim_draw::TrimDraw;
use crate::viewport::DEPTH_FORMAT;

/// What a set of pipelines draws into.
#[derive(Clone, Copy)]
pub(crate) struct Config<'a> {
    pub(crate) shader: &'a wgpu::ShaderModule,
    pub(crate) format: wgpu::TextureFormat,
    pub(crate) samples: u32,
    /// The studio's bind group (group 2), for a final picture.
    pub(crate) studio: Option<&'a wgpu::BindGroupLayout>,
    /// False: depth only (a shadow map).
    pub(crate) shade: bool,
    /// The ground's fragment stage.
    pub(crate) ground: &'static str,
}

/// The bind group layouts of the meshes.
#[derive(Debug)]
pub(crate) struct Layouts {
    pub(crate) frame: wgpu::BindGroupLayout,
    pub(crate) material: wgpu::BindGroupLayout,
    pub(crate) cloth: wgpu::BindGroupLayout,
    pub(crate) stitch: wgpu::BindGroupLayout,
    pub(crate) fit: wgpu::BindGroupLayout,
}

#[derive(Debug)]
pub(crate) struct Passes {
    pub(crate) ground: wgpu::RenderPipeline,
    pub(crate) mesh: wgpu::RenderPipeline,
    pub(crate) cloth: wgpu::RenderPipeline,
    pub(crate) logo: wgpu::RenderPipeline,
    pub(crate) material: wgpu::RenderPipeline,
    pub(crate) material_logo: wgpu::RenderPipeline,
    /// Topstitch (v2 ticket 17): over the cloth and its logos, blended like them.
    pub(crate) stitch: wgpu::RenderPipeline,
    /// The buttons and zippers (v2 ticket 17).
    pub(crate) trim: wgpu::RenderPipeline,
    pub(crate) fit: wgpu::RenderPipeline,
    /// With fragment stages. Without (a shadow map), what only paints over the cloth is not drawn.
    pub(crate) shaded: bool,
}

impl Passes {
    pub(crate) fn new(device: &wgpu::Device, layouts: &Layouts, config: Config<'_>) -> Self {
        let (shader, format) = (config.shader, config.format);
        let layout = |label: &str, group: Option<&wgpu::BindGroupLayout>| {
            let mut groups = vec![Some(&layouts.frame), group];
            if let Some(studio) = config.studio {
                groups.push(Some(studio));
            }
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &groups,
                immediate_size: 0,
            })
        };
        let ground_layout = layout("viewport ground", None);
        let mesh_layout = layout("viewport mesh", Some(&layouts.material));
        let cloth_pipeline_layout = layout("viewport cloth", Some(&layouts.cloth));
        let stitch_pipeline_layout = layout("viewport stitch", Some(&layouts.stitch));
        let fit_pipeline_layout = layout("viewport fit", Some(&layouts.fit));
        let targets = [Some(wgpu::ColorTargetState {
            format,
            blend: None,
            write_mask: wgpu::ColorWrites::ALL,
        })];
        let multisample = wgpu::MultisampleState {
            count: config.samples,
            ..Default::default()
        };

        let ground_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("viewport ground"),
            layout: Some(&ground_layout),
            vertex: wgpu::VertexState {
                module: shader,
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
            fragment: config.shade.then_some(wgpu::FragmentState {
                module: shader,
                entry_point: Some(config.ground),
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
                module: shader,
                entry_point: Some("mesh_vs"),
                compilation_options: Default::default(),
                buffers: &[Some(vec4_buffer(0)), Some(vec4_buffer(1))],
            },
            primitive,
            depth_stencil: depth_stencil.clone(),
            multisample,
            fragment: config.shade.then_some(wgpu::FragmentState {
                module: shader,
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
                module: shader,
                entry_point: Some("cloth_vs"),
                compilation_options: Default::default(),
                buffers: &cloth_buffers,
            },
            primitive,
            depth_stencil: depth_stencil.clone(),
            multisample,
            fragment: config.shade.then_some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("cloth_fs"),
                compilation_options: Default::default(),
                targets: &targets,
            }),
            multiview_mask: None,
            cache: None,
        });
        // The thick materials (v2 ticket 36): the same draws with their own fragment stages.
        let material_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("viewport material cloth"),
            layout: Some(&cloth_pipeline_layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("cloth_vs"),
                compilation_options: Default::default(),
                buffers: &cloth_buffers,
            },
            primitive,
            depth_stencil: depth_stencil.clone(),
            multisample,
            fragment: config.shade.then_some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("material_fs"),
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
                module: shader,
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
            fragment: config.shade.then_some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("logo_fs"),
                compilation_options: Default::default(),
                targets: &logo_targets,
            }),
            multiview_mask: None,
            cache: None,
        });
        let material_logo_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("viewport material logo"),
                layout: Some(&cloth_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: shader,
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
                fragment: config.shade.then_some(wgpu::FragmentState {
                    module: shader,
                    entry_point: Some("material_logo_fs"),
                    compilation_options: Default::default(),
                    targets: &logo_targets,
                }),
                multiview_mask: None,
                cache: None,
            });
        let stitch_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("viewport stitch"),
            layout: Some(&stitch_pipeline_layout),
            vertex: wgpu::VertexState {
                module: shader,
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
            fragment: config.shade.then_some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("stitch_fs"),
                compilation_options: Default::default(),
                targets: &logo_targets,
            }),
            multiview_mask: None,
            cache: None,
        });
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
        let trim = TrimDraw::pipeline(
            device,
            shader,
            &layout("viewport trim", None),
            if config.shade { &targets } else { &[] },
            primitive,
            depth_stencil.clone(),
            multisample,
        );
        let fit_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("viewport fit"),
            layout: Some(&fit_pipeline_layout),
            vertex: wgpu::VertexState {
                module: shader,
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
            fragment: config.shade.then_some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("fit_fs"),
                compilation_options: Default::default(),
                targets: &targets,
            }),
            multiview_mask: None,
            cache: None,
        });

        Self {
            shaded: config.shade,
            ground: ground_pipeline,
            mesh: mesh_pipeline,
            cloth: cloth_pipeline,
            logo: logo_pipeline,
            material: material_pipeline,
            material_logo: material_logo_pipeline,
            stitch: stitch_pipeline,
            trim,
            fit: fit_pipeline,
        }
    }
}
