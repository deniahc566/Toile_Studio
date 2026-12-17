//! The cloth of a 3D canvas: on the GPU with WebGPU ([`GpuCloth`], ticket 13), on the CPU in the
//! cloth worker without it ([`CpuCloth`], ticket 41). The simulation, the drag, the fit map and the
//! export use this one interface; the two solvers compute the same positions.

use toile_render::MeshBuffers;
use toile_sim::gpu::{GpuCloth, Motion};
use toile_sim::{ClothSetup, ClothState, Drag, SimParams};

use crate::cpu_cloth::{CpuCloth, Read};
use crate::gpu::GpuShared;

#[derive(Debug)]
#[allow(clippy::large_enum_variant)] // one per 3D canvas
pub(crate) enum Cloth {
    Gpu(GpuCloth),
    Cpu(CpuCloth),
}

impl Cloth {
    pub(crate) fn setup(&self) -> &ClothSetup {
        match self {
            Cloth::Gpu(cloth) => cloth.setup(),
            Cloth::Cpu(cloth) => cloth.setup(),
        }
    }

    pub(crate) fn params(&self) -> &SimParams {
        match self {
            Cloth::Gpu(cloth) => cloth.params(),
            Cloth::Cpu(cloth) => cloth.params(),
        }
    }

    /// Frames simulated since the start or the last reset (on the CPU: of the last frame that
    /// came back).
    pub(crate) fn frames(&self) -> u64 {
        match self {
            Cloth::Gpu(cloth) => cloth.frames(),
            Cloth::Cpu(cloth) => cloth.frames(),
        }
    }

    /// The buffers that the 3D view draws.
    pub(crate) fn buffers(&self) -> MeshBuffers {
        match self {
            Cloth::Gpu(cloth) => MeshBuffers {
                positions: cloth.positions().clone(),
                normals: cloth.normals().clone(),
                indices: cloth.indices().clone(),
                index_count: cloth.index_count(),
            },
            Cloth::Cpu(cloth) => cloth.buffers(),
        }
    }

    /// Simulates `frames` frames whether or not the last step is done (tests).
    pub(crate) fn step(&mut self, gpu: &GpuShared, frames: u32) {
        match self {
            Cloth::Gpu(cloth) => cloth.step(&gpu.device, &gpu.queue, frames),
            Cloth::Cpu(cloth) => cloth.step(frames),
        }
    }

    /// The motion readings that came back since the last call (the GPU: at most one).
    pub(crate) fn motions(&mut self) -> Vec<Motion> {
        match self {
            Cloth::Gpu(cloth) => cloth.motion().into_iter().collect(),
            Cloth::Cpu(cloth) => cloth.motions(),
        }
    }

    /// See [`GpuCloth::set_drag`].
    pub(crate) fn set_drag(&mut self, gpu: &GpuShared, drag: Option<Drag>) -> Option<&Drag> {
        match self {
            Cloth::Gpu(cloth) => cloth.set_drag(&gpu.queue, drag),
            Cloth::Cpu(cloth) => cloth.set_drag(drag),
        }
    }

    pub(crate) fn drag(&self) -> Option<&Drag> {
        match self {
            Cloth::Gpu(cloth) => cloth.drag(),
            Cloth::Cpu(cloth) => cloth.drag(),
        }
    }

    /// Back to the first positions, at rest (a drag stays).
    pub(crate) fn reset(&mut self, gpu: &GpuShared) {
        match self {
            Cloth::Gpu(cloth) => cloth.reset(&gpu.device, &gpu.queue),
            Cloth::Cpu(cloth) => cloth.reset(),
        }
    }

    /// Goes on from `state` (ticket 19).
    pub(crate) fn set_state(&mut self, gpu: &GpuShared, state: &ClothState) {
        match self {
            Cloth::Gpu(cloth) => cloth.set_state(&gpu.device, &gpu.queue, state),
            Cloth::Cpu(cloth) => cloth.set_state(state),
        }
    }

    /// The state's bytes for [`Cloth::parse_state`], after the work sent before.
    pub(crate) fn read_state(&self, gpu: &GpuShared) -> Read {
        match self {
            Cloth::Gpu(cloth) => gpu_read(cloth.read_state(&gpu.device, &gpu.queue)),
            Cloth::Cpu(cloth) => cloth.read_state(),
        }
    }

    pub(crate) fn parse_state(&self, bytes: &[u8]) -> Option<ClothState> {
        match self {
            Cloth::Gpu(cloth) => cloth.parse_state(bytes),
            Cloth::Cpu(cloth) => cloth.parse_state(bytes),
        }
    }

    /// The positions after the work sent before, `vec4<f32>` per slot.
    pub(crate) fn read_positions(&self, gpu: &GpuShared) -> Read {
        match self {
            Cloth::Gpu(cloth) => gpu_read(cloth.read_positions(&gpu.device, &gpu.queue)),
            Cloth::Cpu(cloth) => cloth.read_positions(),
        }
    }

    /// The positions that the 3D view shows, `vec4<f32>` per slot, for the drag's pick: the GPU
    /// reads them back; on the CPU they are the last frame's, at once.
    pub(crate) fn shown_positions(&self, gpu: &GpuShared) -> Read {
        match self {
            Cloth::Gpu(cloth) => gpu_read(cloth.read_positions(&gpu.device, &gpu.queue)),
            Cloth::Cpu(cloth) => {
                let floats: Vec<f32> = cloth
                    .positions()
                    .iter()
                    .flat_map(|p| [p.x, p.y, p.z, 1.0])
                    .collect();
                Box::pin(std::future::ready(Ok(
                    bytemuck::cast_slice(&floats).to_vec()
                )))
            }
        }
    }
}

fn gpu_read(read: toile_sim::gpu::Readback) -> Read {
    Box::pin(async move { read.await.map_err(|e| e.to_string()) })
}
