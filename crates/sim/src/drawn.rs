//! A cloth that is drawn away from where the solver has it ([`crate::fold::DRAWN_GAP`], v2
//! ticket 24): one kernel adds [`crate::ClothSetup::lifts`] to the positions, in the buffer
//! that is drawn, as [`crate::ClothSetup::drawn`] does. Only a cloth with lifts has it.

use wgpu::util::DeviceExt;

use crate::setup::ClothSetup;

const SHADER: &str = "
@group(0) @binding(0) var<storage, read> positions: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read> lifts: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read_write> drawn: array<vec4<f32>>;
@group(0) @binding(3) var<uniform> axis: vec4<f32>;
// lifts: xyz the lift in the first state, w the direction of the vertex from the axis then.
@compute @workgroup_size(64)
fn lift(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x < arrayLength(&drawn) {
        let p = positions[id.x];
        let l = lifts[id.x];
        var out = vec3<f32>(0.0);
        if any(l.xyz != vec3<f32>(0.0)) {
            let turned = atan2(p.x - axis.x, p.z - axis.y) - l.w;
            let c = cos(turned);
            let s = sin(turned);
            out = vec3<f32>(l.x * c + l.z * s, l.y, l.z * c - l.x * s);
        }
        drawn[id.x] = vec4<f32>(p.xyz + out, p.w);
    }
}
";

#[derive(Debug)]
pub(crate) struct Drawn {
    /// The drawn positions, as the solver's: the vertex buffer.
    pub(crate) positions: wgpu::Buffer,
    lifts: wgpu::Buffer,
    axis: wgpu::Buffer,
    pipeline: wgpu::ComputePipeline,
    group: wgpu::BindGroup,
    workgroups: u32,
}

/// The kernel's pipeline, made once for a device ([`crate::gpu::ClothPipelines`]).
pub(crate) fn pipeline(device: &wgpu::Device) -> wgpu::ComputePipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("cloth lifts"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("cloth lifts"),
        layout: None,
        module: &module,
        entry_point: Some("lift"),
        compilation_options: Default::default(),
        cache: None,
    })
}

impl Drawn {
    pub(crate) fn new(
        device: &wgpu::Device,
        pipeline: wgpu::ComputePipeline,
        positions: &wgpu::Buffer,
        setup: &ClothSetup,
    ) -> Drawn {
        let drawn = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("drawn cloth positions"),
            size: positions.size(),
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::VERTEX
                | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let (axis, from) = setup.lift_turns();
        let lifts: Vec<[f32; 4]> = (setup.lifts.iter())
            .zip(from)
            .map(|(l, from)| [l.x, l.y, l.z, from])
            .collect();
        let lifts = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("cloth lifts"),
            contents: bytemuck::cast_slice(&lifts),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let axis = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("cloth lifts axis"),
            contents: bytemuck::cast_slice(&[axis.x, axis.y, 0.0, 0.0]),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cloth lifts"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[positions, &lifts, &drawn, &axis]
                .into_iter()
                .zip(0..)
                .map(|(buffer, binding)| wgpu::BindGroupEntry {
                    binding,
                    resource: buffer.as_entire_binding(),
                })
                .collect::<Vec<_>>(),
        });
        Drawn {
            workgroups: (positions.size() / 16).div_ceil(64) as u32,
            positions: drawn,
            lifts,
            axis,
            pipeline,
            group,
        }
    }

    /// The buffers of its own, for [`crate::gpu::GpuCloth::destroy`].
    pub(crate) fn buffers(&self) -> [wgpu::Buffer; 3] {
        [
            self.positions.clone(),
            self.lifts.clone(),
            self.axis.clone(),
        ]
    }

    pub(crate) fn dispatch(&self, pass: &mut wgpu::ComputePass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.dispatch_workgroups(self.workgroups, 1, 1);
    }
}
