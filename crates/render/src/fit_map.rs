//! The fit map (ticket 33): the 3D view colors the cloth by its strain, so the person sees where
//! a garment is tight.
//!
//! - [`FIT_SCALE`]: the one table of the fit levels (ok, tight, over) and the color scale; the
//!   legend of the app gets it from here (toile-web `fitMapScale()`).
//! - [`StrainPipeline`] and [`StrainCloth`]: a compute pass (`fit_map.wgsl`, `slot_strain`) that
//!   computes the strain of each slot of the cloth, in %, from the solver's position buffer as it
//!   is (no copy, no readback) and each triangle's rest shape ([`FitTriangle`]); the result is a
//!   buffer of one `f32` per slot (`STORAGE | VERTEX`). [`crate::ViewportRenderer`] runs it in
//!   each frame it draws with the map on, before its render pass, and draws the cloth with it as a
//!   vertex attribute (`viewport.wgsl`, `fit_vs` and `fit_fs`).
//!
//! The strain of a triangle is the larger stretch along the warp or the weft, `(max(|F_warp|,
//! |F_weft|) − 1) × 100`; a slot has the rest-area-weighted mean of its triangles. The CPU
//! reference is `toile_sim::strain` (the same operations; the browser test compares them).
//!
//! Storage buffers in `slot_strain`: 4 (positions, triangles, adjacency, strain) of WebGPU's
//! default 8, and one uniform buffer.
//!
//! WebGL2 (ticket 40) has no compute shaders and no storage buffers: [`StrainPipeline::supported`]
//! is false there and the renderer makes no kernel. The fit pipeline itself (the strain as a
//! vertex attribute) works on WebGL2; a CPU cloth (ticket 41) can give it strains from
//! `toile_sim::strain` in a `VERTEX | COPY_DST` buffer instead of the kernel's.

use bytemuck::{Pod, Zeroable};
use toile_tokens::Rgba;
use wgpu::util::DeviceExt;

/// The WGSL source of the strain kernel.
pub const SHADER: &str = include_str!(concat!(env!("OUT_DIR"), "/fit_map.wgsl"));
/// Threads per workgroup of `slot_strain`.
pub const WORKGROUP: u32 = 64;

/// The fit levels of a strain, as the legend names them: "Fits", "Tight", "Too tight".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FitLevel {
    Ok,
    Tight,
    Over,
}

/// The fit levels and the color scale of the map, in % of strain.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FitScale {
    /// The strain where "tight" starts: below it the cloth fits.
    pub tight: f32,
    /// The strain where "over" (too tight) starts.
    pub over: f32,
    /// The strain at the top of the color scale (`map-4`); 0 % is `map-0`, the other map colors
    /// are evenly spaced between. A larger strain has the top color.
    pub max: f32,
    /// The number of values under the legend's scale (0, 5, 10, 15, 20 %).
    pub ticks: u32,
    /// For a fabric with a stretch limit (v2 ticket 37): the same three levels, in % of the
    /// limit that the cloth uses.
    pub knit_tight: f32,
    pub knit_over: f32,
    pub knit_max: f32,
}

/// The one table of the fit map: under 3 % the cloth fits, 3 to 10 % it is tight, from 10 % it is
/// too tight; the colors go from 0 to 20 %. The README ("Fit map") gives the same numbers.
pub const FIT_SCALE: FitScale = FitScale {
    tight: 3.0,
    over: 10.0,
    max: 20.0,
    ticks: 5,
    knit_tight: 50.0,
    knit_over: 80.0,
    knit_max: 100.0,
};

/// A value at or above half of this is a knit's share of its stretch limit plus this
/// (`toile_sim::strain::KNIT_OFFSET`, and the same number in the two shaders).
pub const KNIT_OFFSET: f32 = 1000.0;

impl FitScale {
    /// The level of a strain (%).
    pub fn level(&self, strain: f32) -> FitLevel {
        let (strain, tight, over) = if strain >= 0.5 * KNIT_OFFSET {
            (strain - KNIT_OFFSET, self.knit_tight, self.knit_over)
        } else {
            (strain, self.tight, self.over)
        };
        if strain >= over {
            FitLevel::Over
        } else if strain >= tight {
            FitLevel::Tight
        } else {
            FitLevel::Ok
        }
    }
}

/// The hatching of the fit levels, CSS px: 1 px lines (`stroke-hatch`) every 5 px
/// (`size-hatch-gap`), as the design system's hatching (a native test reads the tokens).
pub const HATCH_WIDTH: f32 = toile_tokens::stroke::HATCH;
pub const HATCH_GAP: f32 = 5.0;
/// How much of the cloth's lighting the map takes (0: flat colors, 1: lit like the cloth).
pub const FIT_SHADING: f32 = 0.55;

/// One triangle for the strain kernel (32 bytes, the GPU layout): the slots of its corners (the
/// fourth is 0) and the inverse of its rest shape in the warp/weft frame, row by row
/// (`toile_sim::Triangle::dm_inv`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct FitTriangle {
    pub v: [u32; 4],
    pub dm_inv: [f32; 4],
}

/// The rest shape of a cloth for the strain kernel.
#[derive(Debug, Clone, Copy)]
pub struct FitClothData<'a> {
    pub triangles: &'a [FitTriangle],
    /// `slot_count + 1` offsets into this array, then the triangle indices of each slot
    /// (`toile_sim::strain::triangle_adjacency`).
    pub adjacency: &'a [u32],
}

impl FitClothData<'_> {
    /// The slot count.
    pub fn slots(&self) -> usize {
        self.adjacency
            .first()
            .map_or(0, |&first| (first as usize).saturating_sub(1))
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(crate) struct ParamsUniform {
    count: u32,
    pad: [u32; 3],
}

/// The `Fit` uniform of `viewport.wgsl`: the scale's colors and limits, the hatching.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(crate) struct FitUniform {
    colors: [[f32; 4]; 5],
    scale: [f32; 4],
    knit: [f32; 4],
    hatch: [f32; 4],
}

impl FitUniform {
    pub(crate) fn new(colors: [Rgba; 5], scale: &FitScale) -> Self {
        Self {
            colors,
            scale: [scale.tight, scale.over, scale.max, 0.0],
            knit: [
                scale.knit_tight,
                scale.knit_over,
                scale.knit_max,
                KNIT_OFFSET,
            ],
            hatch: [HATCH_WIDTH, HATCH_GAP, FIT_SHADING, 0.0],
        }
    }
}

/// The compute pipeline of the strain kernel (one per device or renderer).
#[derive(Debug, Clone)]
pub struct StrainPipeline {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::ComputePipeline,
}

impl StrainPipeline {
    /// True if a device with these limits runs the kernel: compute shaders with 4 storage buffers
    /// in one stage (WebGPU's defaults; WebGL2 has none).
    pub fn supported(limits: &wgpu::Limits) -> bool {
        limits.max_storage_buffers_per_shader_stage >= 4
            && limits.max_compute_invocations_per_workgroup >= WORKGROUP
            && limits.max_compute_workgroup_size_x >= WORKGROUP
    }

    pub fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("fit map"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let storage = |binding: u32, read_only: bool| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fit map"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(
                            std::mem::size_of::<ParamsUniform>() as u64,
                        ),
                    },
                    count: None,
                },
                storage(1, true),
                storage(2, true),
                storage(3, true),
                storage(4, false),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fit map"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("fit map"),
            layout: Some(&pipeline_layout),
            module: &shader,
            entry_point: Some("slot_strain"),
            compilation_options: Default::default(),
            cache: None,
        });
        Self { layout, pipeline }
    }
}

/// The strain kernel's buffers for one cloth: its rest shape and the strain of each slot.
#[derive(Debug)]
pub struct StrainCloth {
    pipeline: wgpu::ComputePipeline,
    bind_group: wgpu::BindGroup,
    strain: wgpu::Buffer,
    count: u32,
}

impl StrainCloth {
    /// The kernel on `positions` (`vec4<f32>` per slot, `STORAGE` usage; the solver's buffer) for
    /// the cloth `data`. The strains are 0 until the first [`StrainCloth::encode`].
    pub fn new(
        device: &wgpu::Device,
        pipeline: &StrainPipeline,
        positions: &wgpu::Buffer,
        data: FitClothData<'_>,
    ) -> Self {
        let count = data.slots() as u32;
        // An empty buffer cannot be bound: keep at least one element.
        let init = |label: &str, contents: &[u8], usage: wgpu::BufferUsages| {
            let padded;
            let contents = if contents.len() < 32 {
                padded = [contents, &[0u8; 32][contents.len()..]].concat();
                &padded[..]
            } else {
                contents
            };
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            })
        };
        let params = init(
            "fit map params",
            bytemuck::bytes_of(&ParamsUniform { count, pad: [0; 3] }),
            wgpu::BufferUsages::UNIFORM,
        );
        let storage = wgpu::BufferUsages::STORAGE;
        let triangles = init(
            "fit map triangles",
            bytemuck::cast_slice(data.triangles),
            storage,
        );
        let adjacency = init(
            "fit map adjacency",
            bytemuck::cast_slice(data.adjacency),
            storage,
        );
        let strain = init(
            "fit map strain",
            bytemuck::cast_slice(&vec![0.0f32; count as usize]),
            storage | wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_SRC,
        );
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("fit map"),
            layout: &pipeline.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: positions.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: triangles.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: adjacency.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: strain.as_entire_binding(),
                },
            ],
        });
        Self {
            pipeline: pipeline.pipeline.clone(),
            bind_group,
            strain,
            count,
        }
    }

    /// Records the kernel: the strain of every slot at the positions then.
    pub fn encode(&self, encoder: &mut wgpu::CommandEncoder) {
        if self.count == 0 {
            return;
        }
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("fit map"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.dispatch_workgroups(self.count.div_ceil(WORKGROUP), 1, 1);
    }

    /// The strain of each slot, % (`f32`; `STORAGE | VERTEX | COPY_SRC`).
    pub fn strains(&self) -> &wgpu::Buffer {
        &self.strain
    }

    /// The slot count.
    pub fn count(&self) -> u32 {
        self.count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn module(source: &str) -> naga::Module {
        naga::front::wgsl::parse_str(source).expect("the WGSL parses")
    }

    #[test]
    fn the_kernel_is_valid_wgsl_with_its_layouts() {
        let module = module(SHADER);
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .expect("the WGSL is valid");
        assert!(module.entry_points.iter().any(|e| e.name == "slot_strain"));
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
        assert_eq!(size_of("Params"), std::mem::size_of::<ParamsUniform>());
        assert_eq!(size_of("FitTriangle"), std::mem::size_of::<FitTriangle>());
        // The workgroup size in the shader is WORKGROUP.
        assert!(SHADER.contains(&format!("const WORKGROUP: u32 = {WORKGROUP}u;")));
    }

    #[test]
    fn the_fit_uniform_matches_the_shader() {
        let module = module(&format!(
            "{}{}",
            crate::viewport::SHADER,
            crate::viewport::LIVE_LIGHT
        ));
        let mut layouter = naga::proc::Layouter::default();
        layouter.update(module.to_ctx()).unwrap();
        let (handle, _) = module
            .types
            .iter()
            .find(|(_, ty)| ty.name.as_deref() == Some("Fit"))
            .unwrap();
        assert_eq!(
            layouter[handle].size as usize,
            std::mem::size_of::<FitUniform>()
        );
    }

    #[test]
    fn the_kernel_needs_webgpu_not_webgl2() {
        assert!(StrainPipeline::supported(&wgpu::Limits::default()));
        assert!(StrainPipeline::supported(
            &wgpu::Limits::downlevel_defaults()
        ));
        assert!(!StrainPipeline::supported(
            &wgpu::Limits::downlevel_webgl2_defaults()
        ));
    }

    #[test]
    fn the_levels_follow_the_table() {
        let scale = FIT_SCALE;
        assert_eq!(scale.level(-2.0), FitLevel::Ok);
        assert_eq!(scale.level(2.99), FitLevel::Ok);
        assert_eq!(scale.level(3.0), FitLevel::Tight);
        assert_eq!(scale.level(9.99), FitLevel::Tight);
        assert_eq!(scale.level(10.0), FitLevel::Over);
        assert_eq!(scale.level(50.0), FitLevel::Over);
        // A knit (v2 ticket 37): 40 % of its limit fits, 60 % is tight, 90 % too tight.
        assert_eq!(scale.level(KNIT_OFFSET - 3.0), FitLevel::Ok);
        assert_eq!(scale.level(KNIT_OFFSET + 40.0), FitLevel::Ok);
        assert_eq!(scale.level(KNIT_OFFSET + 60.0), FitLevel::Tight);
        assert_eq!(scale.level(KNIT_OFFSET + 90.0), FitLevel::Over);
        assert!(scale.tight < scale.over && scale.over < scale.max);
    }

    #[test]
    fn the_hatching_is_the_design_systems() {
        // The tokens of the hatching (build/toile.css, made from tokens/toile.tokens.json).
        let css = include_str!("../../../build/toile.css");
        let token = |name: &str| {
            let start = css.find(&format!("--{name}:")).expect(name) + name.len() + 3;
            let value = css[start..].split(';').next().unwrap().trim();
            value.trim_end_matches("px").parse::<f32>().expect(value)
        };
        assert_eq!(token("stroke-hatch"), HATCH_WIDTH);
        assert_eq!(token("size-hatch-gap"), HATCH_GAP);
    }

    #[test]
    fn the_slot_count_comes_from_the_offsets() {
        let adjacency = [3, 4, 5, 0, 0];
        let data = FitClothData {
            triangles: &[],
            adjacency: &adjacency,
        };
        assert_eq!(data.slots(), 2);
        let empty = FitClothData {
            triangles: &[],
            adjacency: &[],
        };
        assert_eq!(empty.slots(), 0);
    }
}
