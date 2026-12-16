//! The 2D pattern view on the GPU: the grid and the piece outlines.
//!
//! The caller owns the device, the surface and the frame (toile-web). For each frame it calls
//! [`PatternRenderer::prepare`] (uniforms, and the line instances if the pattern or the zoom
//! level changed), then [`PatternRenderer::draw`] in a render pass on a target of the format
//! given to [`PatternRenderer::new`].

use bytemuck::{Pod, Zeroable};
use toile_engine::geometry::Path;
use wgpu::util::DeviceExt;

use crate::grid::{grid_levels, grid_line_width};
use crate::palette::{Palette, STYLE_COUNT, StrokeStyle};
use crate::strokes::{SegmentInstance, add_path, flatten_tolerance};
use crate::view::View;

/// The WGSL source of the 2D pattern view.
pub const SHADER: &str = include_str!("pattern.wgsl");

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(crate) struct StyleUniform {
    color: [f32; 4],
    width: f32,
    _pad: [f32; 3],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(crate) struct FrameUniform {
    center: [f32; 2],
    scale: [f32; 2],
    viewport: [f32; 2],
    pixel_ratio: f32,
    grid_step: f32,
    grid_alpha: f32,
    grid_width: f32,
    _pad: [f32; 2],
    background: [f32; 4],
    grid: [f32; 4],
    grid_major: [f32; 4],
    styles: [StyleUniform; STYLE_COUNT],
}

impl FrameUniform {
    pub(crate) fn new(view: &View, palette: &Palette) -> Self {
        let ratio = view.pixel_ratio();
        let device_scale = view.device_scale();
        let pixels = view.pixels();
        let levels = grid_levels(view.scale());
        let mean_ratio = 0.5 * (ratio[0] + ratio[1]);
        let mut styles = [StyleUniform::zeroed(); STYLE_COUNT];
        for (uniform, stroke) in styles.iter_mut().zip(&palette.strokes) {
            uniform.color = stroke.color;
            uniform.width = stroke.width;
        }
        let center = view.center();
        Self {
            center: [center.x as f32, center.y as f32],
            scale: [device_scale[0] as f32, device_scale[1] as f32],
            viewport: [pixels[0] as f32, pixels[1] as f32],
            pixel_ratio: mean_ratio as f32,
            grid_step: levels.minor_step as f32,
            grid_alpha: levels.minor_alpha as f32,
            grid_width: grid_line_width(mean_ratio) as f32,
            _pad: [0.0; 2],
            background: palette.background,
            grid: palette.grid,
            grid_major: palette.grid_major,
            styles,
        }
    }
}

/// The pipelines and buffers of one 2D pattern canvas.
#[derive(Debug)]
pub struct PatternRenderer {
    grid_pipeline: wgpu::RenderPipeline,
    stroke_pipeline: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    segments: wgpu::Buffer,
    segment_count: u32,
    /// The pattern revision and the flattening key of the segments in `segments`.
    cached: Option<(u64, i32)>,
    scratch: Vec<SegmentInstance>,
}

impl PatternRenderer {
    /// `format` is the format of the render target view (an *Srgb format).
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("pattern"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("pattern frame"),
            size: std::mem::size_of::<FrameUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("pattern frame"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(
                        std::mem::size_of::<FrameUniform>() as u64
                    ),
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("pattern frame"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pattern"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });

        let pipeline = |label: &str,
                        vs: &str,
                        fs: &str,
                        buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
                        topology: wgpu::PrimitiveTopology,
                        blend: Option<wgpu::BlendState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: wgpu::PrimitiveState {
                    topology,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };

        let grid_pipeline = pipeline(
            "pattern grid",
            "grid_vs",
            "grid_fs",
            &[],
            wgpu::PrimitiveTopology::TriangleList,
            None,
        );
        let segment_attributes = wgpu::vertex_attr_array![
            0 => Float32x2, 1 => Float32x2, 2 => Float32x2, 3 => Float32x2, 4 => Uint32, 5 => Uint32
        ];
        let stroke_pipeline = pipeline(
            "pattern strokes",
            "stroke_vs",
            "stroke_fs",
            &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<SegmentInstance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &segment_attributes,
            })],
            wgpu::PrimitiveTopology::TriangleStrip,
            Some(wgpu::BlendState::ALPHA_BLENDING),
        );

        let segments = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("pattern segments"),
            contents: bytemuck::bytes_of(&SegmentInstance::zeroed()),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });

        Self {
            grid_pipeline,
            stroke_pipeline,
            uniforms,
            bind_group,
            segments,
            segment_count: 0,
            cached: None,
            scratch: Vec::new(),
        }
    }

    /// Writes this frame's uniforms. Makes the line instances again if `revision` (the
    /// engine revision) or the zoom level changed; `outlines` is only read then.
    pub fn prepare<'a>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view: &View,
        palette: &Palette,
        revision: u64,
        outlines: impl IntoIterator<Item = &'a Path>,
    ) {
        queue.write_buffer(
            &self.uniforms,
            0,
            bytemuck::bytes_of(&FrameUniform::new(view, palette)),
        );

        let scale = view.device_scale();
        let (tolerance, key) = flatten_tolerance(scale[0].max(scale[1]));
        if self.cached == Some((revision, key)) {
            return;
        }
        self.scratch.clear();
        for outline in outlines {
            add_path(&mut self.scratch, outline, StrokeStyle::Outline, tolerance);
        }
        let bytes: &[u8] = bytemuck::cast_slice(&self.scratch);
        if bytes.len() as u64 > self.segments.size() {
            self.segments = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("pattern segments"),
                size: (bytes.len() as u64).next_power_of_two(),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        if !bytes.is_empty() {
            queue.write_buffer(&self.segments, 0, bytes);
        }
        self.segment_count = self.scratch.len() as u32;
        self.cached = Some((revision, key));
    }

    /// Records the draw calls: the grid (it paints every pixel), then the lines.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_pipeline(&self.grid_pipeline);
        pass.draw(0..3, 0..1);
        if self.segment_count > 0 {
            pass.set_pipeline(&self.stroke_pipeline);
            pass.set_vertex_buffer(0, self.segments.slice(..));
            pass.draw(0..4, 0..self.segment_count);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use toile_tokens::Theme;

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
        for entry in ["grid_vs", "grid_fs", "stroke_vs", "stroke_fs"] {
            assert!(
                module.entry_points.iter().any(|e| e.name == entry),
                "{entry}"
            );
        }
    }

    #[test]
    fn the_uniform_layout_matches_the_shader() {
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
        assert_eq!(size_of("Style"), std::mem::size_of::<StyleUniform>());
    }

    #[test]
    fn the_frame_uniform_follows_the_view_and_the_theme() {
        let mut view = View::new();
        view.set_size([400.0, 300.0], [800, 600]);
        let palette = Palette::for_theme(Theme::Light);
        let frame = FrameUniform::new(&view, &palette);
        assert_eq!(frame.viewport, [800.0, 600.0]);
        assert_eq!(frame.pixel_ratio, 2.0);
        assert_eq!(frame.grid_width, 2.0);
        assert_eq!(frame.grid_step, 10.0);
        assert!((frame.scale[0] - (2.0 * 96.0 / 25.4) as f32).abs() < 1e-5);
        assert_eq!(frame.background, toile_tokens::light::CANVAS_BG);
        assert_eq!(frame.styles[0].color, toile_tokens::light::CANVAS_OUTLINE);
        assert_eq!(frame.styles[0].width, 1.5);
    }
}
