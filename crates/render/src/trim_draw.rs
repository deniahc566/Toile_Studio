//! The GPU side of the buttons and zippers (v2 ticket 17, [`crate::trim`]): the shapes, the
//! instances of each mesh, the copies of the anchors' corners before a frame's pass and the
//! draws in it.

use wgpu::util::DeviceExt;

use crate::trim::{SHAPES, Shape, TrimRun};

/// Which positions a batch of trims sits on: the cloth's, or a placed piece's (its index in the
/// last [`crate::ViewportRenderer::set_pieces`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrimSource {
    Cloth,
    Piece(usize),
}

/// The trims on one mesh, for [`crate::ViewportRenderer::set_trims`].
#[derive(Debug, Clone, PartialEq)]
pub struct TrimBatch {
    pub source: TrimSource,
    pub runs: Vec<TrimRun>,
}

/// The bytes of one `vec4<f32>` position, of the three corners of an anchor, and of one
/// instance.
const VEC4: u64 = 16;
const POINT: u64 = 3 * VEC4;
const INSTANCE: u64 = 6 * VEC4;

#[derive(Debug)]
struct GpuShape {
    positions: wgpu::Buffer,
    normals: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
}

#[derive(Debug)]
struct Draw {
    shape: usize,
    /// Where its anchors start in the batch's points, and its instances in the instances, bytes.
    points: u64,
    instances: u64,
    count: u32,
}

#[derive(Debug)]
struct Batch {
    source: TrimSource,
    /// The corners of each anchor, copied each frame.
    points: wgpu::Buffer,
    instances: wgpu::Buffer,
    /// The vertex of the source for each `vec4` of `points`, in order.
    corners: Vec<Option<u32>>,
    draws: Vec<Draw>,
}

#[derive(Debug)]
pub(crate) struct TrimDraw {
    shapes: Vec<GpuShape>,
    batches: Vec<Batch>,
}

impl TrimDraw {
    /// The pipeline of the trims (of one set of [`crate::passes::Passes`]).
    pub(crate) fn pipeline(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
        targets: &[Option<wgpu::ColorTargetState>],
        primitive: wgpu::PrimitiveState,
        depth_stencil: Option<wgpu::DepthStencilState>,
        multisample: wgpu::MultisampleState,
    ) -> wgpu::RenderPipeline {
        let attributes: Vec<wgpu::VertexAttribute> = (0..14)
            .map(|location: u32| {
                // Shape position and normal, three corners twice, six of the instance.
                let offset = match location {
                    0 | 1 => 0,
                    2..=4 => u64::from(location - 2) * VEC4,
                    5..=7 => u64::from(location - 5) * VEC4,
                    _ => u64::from(location - 8) * VEC4,
                };
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x4,
                    offset,
                    shader_location: location,
                }
            })
            .collect();
        let buffer = |range: std::ops::Range<usize>, stride, step_mode| {
            Some(wgpu::VertexBufferLayout {
                array_stride: stride,
                step_mode,
                attributes: &attributes[range],
            })
        };
        let (vertex, instance) = (wgpu::VertexStepMode::Vertex, wgpu::VertexStepMode::Instance);
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("viewport trim"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("trim_vs"),
                compilation_options: Default::default(),
                buffers: &[
                    buffer(0..1, VEC4, vertex),
                    buffer(1..2, VEC4, vertex),
                    buffer(2..5, POINT, instance),
                    buffer(5..8, POINT, instance),
                    buffer(8..14, INSTANCE, instance),
                ],
            },
            primitive,
            depth_stencil,
            multisample,
            fragment: (!targets.is_empty()).then_some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("trim_fs"),
                compilation_options: Default::default(),
                targets,
            }),
            multiview_mask: None,
            cache: None,
        });
        pipeline
    }

    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let shapes = SHAPES
            .iter()
            .map(|shape| {
                let mesh = shape.mesh();
                let buffer = |contents: &[u8], usage| {
                    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("trim shape"),
                        contents,
                        usage,
                    })
                };
                GpuShape {
                    positions: buffer(
                        bytemuck::cast_slice(&mesh.positions),
                        wgpu::BufferUsages::VERTEX,
                    ),
                    normals: buffer(
                        bytemuck::cast_slice(&mesh.normals),
                        wgpu::BufferUsages::VERTEX,
                    ),
                    indices: buffer(
                        bytemuck::cast_slice(&mesh.indices),
                        wgpu::BufferUsages::INDEX,
                    ),
                    index_count: mesh.indices.len() as u32,
                }
            })
            .collect();
        Self {
            shapes,
            batches: Vec::new(),
        }
    }

    /// Replaces the trims.
    pub(crate) fn set(&mut self, device: &wgpu::Device, batches: &[TrimBatch]) {
        self.batches = batches
            .iter()
            .filter_map(|batch| {
                let mut corners = Vec::new();
                let mut instances: Vec<[[f32; 4]; 6]> = Vec::new();
                let mut draws = Vec::new();
                for run in &batch.runs {
                    let count = run.instances();
                    if count == 0 {
                        continue;
                    }
                    draws.push(Draw {
                        shape: shape_index(run.shape),
                        points: corners.len() as u64 * VEC4,
                        instances: instances.len() as u64 * INSTANCE,
                        count: count as u32,
                    });
                    for anchor in &run.anchors {
                        corners.extend(anchor.vertices.map(Some));
                    }
                    // The second anchor of the last instance of a shape with one anchor.
                    corners.extend([None; 3]);
                    instances.extend(run.instance_data());
                }
                if draws.is_empty() {
                    return None;
                }
                let points = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("trim anchors"),
                    size: corners.len() as u64 * VEC4,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                let instances = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("trim instances"),
                    contents: bytemuck::cast_slice(&instances),
                    usage: wgpu::BufferUsages::VERTEX,
                });
                Some(Batch {
                    source: batch.source,
                    points,
                    instances,
                    corners,
                    draws,
                })
            })
            .collect();
    }

    /// How many shapes it draws.
    pub(crate) fn instance_count(&self) -> u32 {
        self.batches
            .iter()
            .flat_map(|b| &b.draws)
            .map(|d| d.count)
            .sum()
    }

    /// Copies the corners of every anchor from its source's positions: record it before the
    /// pass. Nothing comes back to the CPU.
    pub(crate) fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        source: impl Fn(TrimSource) -> Option<wgpu::Buffer>,
    ) {
        for batch in &self.batches {
            let Some(positions) = source(batch.source) else {
                continue;
            };
            let size = positions.size();
            // Vertices that follow each other go in one copy.
            let mut run: Option<(u64, u64, u64)> = None;
            let mut flush = |run: &mut Option<(u64, u64, u64)>| {
                if let Some((from, to, bytes)) = run.take() {
                    encoder.copy_buffer_to_buffer(&positions, from, &batch.points, to, bytes);
                }
            };
            for (i, vertex) in batch.corners.iter().enumerate() {
                let from = vertex
                    .map(|v| u64::from(v) * VEC4)
                    .filter(|&f| f + VEC4 <= size);
                let Some(from) = from else {
                    flush(&mut run);
                    continue;
                };
                let to = i as u64 * VEC4;
                match &mut run {
                    Some((f, t, bytes)) if *f + *bytes == from && *t + *bytes == to => {
                        *bytes += VEC4;
                    }
                    _ => {
                        flush(&mut run);
                        run = Some((from, to, VEC4));
                    }
                }
            }
            flush(&mut run);
        }
    }

    /// Draws the trims (the frame's bind group is set). `drawn`: true if the source is drawn.
    pub(crate) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipeline: &wgpu::RenderPipeline,
        drawn: impl Fn(TrimSource) -> bool,
    ) {
        for batch in &self.batches {
            if !drawn(batch.source) {
                continue;
            }
            pass.set_pipeline(pipeline);
            for draw in &batch.draws {
                let shape = &self.shapes[draw.shape];
                pass.set_vertex_buffer(0, shape.positions.slice(..));
                pass.set_vertex_buffer(1, shape.normals.slice(..));
                // WebGL2 has no first instance: each draw starts at its own offset.
                pass.set_vertex_buffer(2, batch.points.slice(draw.points..));
                pass.set_vertex_buffer(3, batch.points.slice(draw.points + POINT..));
                pass.set_vertex_buffer(4, batch.instances.slice(draw.instances..));
                pass.set_index_buffer(shape.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..shape.index_count, 0, 0..draw.count);
            }
        }
    }
}

fn shape_index(shape: Shape) -> usize {
    SHAPES.iter().position(|&s| s == shape).expect("a shape")
}
