//! The cloth of a 3D canvas: on the GPU with WebGPU ([`GpuCloth`], ticket 13), on the CPU in the
//! cloth worker without it ([`CpuCloth`], ticket 41). The simulation, the drag, the fit map and the
//! export use this one interface; the two solvers compute the same positions.

use std::future::Future;
use std::pin::Pin;

use glam::Vec3;
use toile_render::MeshBuffers;
use toile_render::StrainCloth;
use toile_sim::gpu::{GpuCloth, Motion, Readback, vec3_positions};
use toile_sim::{ClothSetup, ClothState, Drag, SimParams};

use crate::cpu_cloth::CpuCloth;
use crate::gpu::GpuShared;

/// Bytes on their way back from the GPU or the worker.
pub(crate) type Read = Pin<Box<dyn Future<Output = Result<Vec<u8>, String>>>>;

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

    /// One animation frame of the simulation; true if there is a new frame to draw. The GPU
    /// steps one frame if it finished the last step. The CPU takes the frame that came back
    /// from the cloth worker, if one did, and sends one step for it; without a frame it sends
    /// steps until two are out. So the worker has the next step while the page takes a frame,
    /// and never runs ahead of the display. Neither steps while `holds` (the state is being read
    /// for a re-mesh, ticket 19).
    pub(crate) fn advance(&mut self, gpu: &GpuShared, holds: bool) -> bool {
        match self {
            Cloth::Gpu(cloth) => {
                if cloth.busy() || holds {
                    return false;
                }
                cloth.step(&gpu.device, &gpu.queue, 1);
                true
            }
            Cloth::Cpu(cloth) => {
                let fresh = cloth.take_frame();
                if !holds {
                    while !cloth.busy() {
                        cloth.step(1);
                        if fresh {
                            break;
                        }
                    }
                }
                fresh
            }
        }
    }

    /// Before each draw: on the CPU the newest frame goes into the mesh. Nothing on the GPU (the
    /// 3D view draws the solver's buffers).
    pub(crate) fn before_draw(&mut self, queue: &wgpu::Queue) {
        if let Cloth::Cpu(cloth) = self {
            cloth.take_frame();
            cloth.write(queue);
        }
    }

    /// Simulates `frames` frames whether or not the last step is done (tests).
    pub(crate) fn step(&mut self, gpu: &GpuShared, frames: u32) {
        match self {
            Cloth::Gpu(cloth) => cloth.step(&gpu.device, &gpu.queue, frames),
            Cloth::Cpu(cloth) => cloth.step(frames),
        }
    }

    /// Gives `each` the motion readings that came back since the last call, in order (the GPU:
    /// at most one).
    pub(crate) fn motions(&mut self, each: impl FnMut(Motion)) {
        match self {
            Cloth::Gpu(cloth) => cloth.motion().into_iter().for_each(each),
            Cloth::Cpu(cloth) => cloth.motions(each),
        }
    }

    /// True while the cloth worker has all its steps out (without WebGPU, ticket 41): the frame
    /// that comes back wakes the view, so the loop needs no animation frame until then. The GPU's
    /// progress is seen only in the animation frames.
    pub(crate) fn waits(&self) -> bool {
        match self {
            Cloth::Gpu(_) => false,
            Cloth::Cpu(cloth) => cloth.busy(),
        }
    }

    /// Why the solver stopped (without WebGPU: the cloth worker failed, ticket 41), if it did.
    pub(crate) fn error(&self) -> Option<String> {
        match self {
            Cloth::Gpu(_) => None,
            Cloth::Cpu(cloth) => cloth.error(),
        }
    }

    /// Without WebGPU: the cloth worker's mean time for one frame of this cloth, ms, once it is
    /// measured (ticket 41); `None` on the GPU.
    pub(crate) fn frame_ms(&self) -> Option<f64> {
        match self {
            Cloth::Gpu(_) => None,
            Cloth::Cpu(cloth) => cloth.frame_ms(),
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

    /// A new cloth goes on from `state` (ticket 19), or starts still at its first positions: the
    /// GPU makes the normals of that shape; a CPU cloth shows them from its start (the worker
    /// does not build its solver twice).
    pub(crate) fn start(&mut self, gpu: &GpuShared, state: Option<&ClothState>) {
        match (self, state) {
            (cloth, Some(state)) => cloth.set_state(gpu, state),
            (Cloth::Gpu(cloth), None) => cloth.reset(&gpu.device, &gpu.queue),
            (Cloth::Cpu(_), None) => {}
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

    /// The positions that the 3D view shows, for the drag's pick: the GPU reads them back; on
    /// the CPU they are the last frame's, at once.
    pub(crate) fn shown_positions(
        &self,
        gpu: &GpuShared,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<Vec3>, String>>>> {
        match self {
            Cloth::Gpu(_) => {
                let read = self.read_positions(gpu);
                Box::pin(async move { Ok(vec3_positions(&read.await?)) })
            }
            Cloth::Cpu(cloth) => Box::pin(std::future::ready(Ok(cloth.positions().to_vec()))),
        }
    }

    /// What the fit map draws, with the positions it was made of (tests). On the GPU the
    /// strain kernel (`kernel`, the renderer's) runs on the solver's positions now, and the
    /// positions and the strains come back in one readback. On the CPU both are the page's: the
    /// positions that the view shows and the strains last made of them for the renderer.
    pub(crate) fn read_fit(&self, gpu: &GpuShared, kernel: Option<&StrainCloth>) -> FitRead {
        match self {
            Cloth::Gpu(cloth) => {
                let Some(kernel) = kernel else {
                    return Box::pin(std::future::ready(Err("no strain kernel".to_owned())));
                };
                let mut encoder =
                    gpu.device
                        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                            label: Some("fit map read"),
                        });
                kernel.encode(&mut encoder);
                let count = cloth.setup().vertex_count();
                let at = (count * std::mem::size_of::<[f32; 4]>()) as u64;
                let read = Readback::after(
                    &gpu.device,
                    &gpu.queue,
                    encoder,
                    &[
                        (cloth.positions(), at),
                        (kernel.strains(), (count * 4) as u64),
                    ],
                );
                Box::pin(async move {
                    let bytes = read.await.map_err(|e| e.to_string())?;
                    let (positions, strains) = bytes.split_at(at as usize);
                    Ok((
                        vec3_positions(positions),
                        bytemuck::pod_collect_to_vec(strains),
                    ))
                })
            }
            Cloth::Cpu(cloth) => Box::pin(std::future::ready(
                cloth
                    .shown_fit()
                    .map(|(positions, strains)| (positions.to_vec(), strains.to_vec()))
                    .ok_or_else(|| {
                        "The fit map did not draw the cloth's positions yet.".to_owned()
                    }),
            )),
        }
    }
}

/// `vec4` positions (as `readClothPositions` and [`toile_sim::gpu::vec4_positions`]) as points.
pub(crate) fn points(positions: &[f32]) -> Vec<Vec3> {
    positions
        .chunks_exact(4)
        .map(|p| Vec3::new(p[0], p[1], p[2]))
        .collect()
}

fn gpu_read(read: toile_sim::gpu::Readback) -> Read {
    Box::pin(async move { read.await.map_err(|e| e.to_string()) })
}
