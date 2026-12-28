//! The solver on the GPU: `solver.wgsl` in its compute pipelines ([`ClothPipelines`], made once
//! per device) and the buffers of one [`ClothSetup`] ([`GpuCloth`]).
//!
//! **Buffers** (one bind group per entry point, group 0; every layout has only what its entry
//! point uses, so the storage buffers per stage stay within WebGPU's default 8):
//!
//! | binding | buffer | per slot | usage | predict | solve | elements | update | limit | sew | normals | motion |
//! |---|---|---|---|---|---|---|---|---|---|---|---|
//! | 0 | params (uniform) | | | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
//! | 1 | colour range (uniform, dynamic offset) | | | | ✓ | | | | | | |
//! | 2 | positions `vec4` (w = 1) | 16 B | VERTEX, STORAGE | rw | rw | r | r | | r | r | |
//! | 3 | slots (velocity, previous, inertia) | 48 B | STORAGE | rw | r | r | rw | rw | | | r |
//! | 4 | vertices (mass, gravity share, pinned) | 16 B | STORAGE | r | | | | r | | | r |
//! | 5 | adjacency (offsets, entries) | | STORAGE | | r | | r | | | r | |
//! | 6 | triangles | | STORAGE | | r | r | | | | r | |
//! | 7 | hinges | | STORAGE | | r | r | | | | | |
//! | 8 | normals `vec4` (w = 0) | 16 B | VERTEX, STORAGE | | | | | | | rw | |
//! | 9 | motion (three `vec4`: a reading; the energy check's excess and slack; the farthest from the marks) | | STORAGE, COPY_SRC, COPY_DST | | | | | rw | | | rw |
//! | 10 | body (uniform: the field's grid, the floor, friction range) | | | ✓ | ✓ | | | | | | |
//! | 11 | field (`r16float` 3D texture, `textureLoad`) | | TEXTURE_BINDING, COPY_DST | r | r | | | | | | |
//! | 12 | contacts (distance, friction, stiffness) | 16 B | STORAGE | r | r | | | | | | |
//! | 13 | springs (seams, ticket 16: slots, weights, stiffness, last gap) | | STORAGE, COPY_DST, COPY_SRC | | r | r | | | rw | | |
//! | 14 | changes (ticket 42: the change of each element's energy in a step; springs, triangles, hinges) | 4 B per element | STORAGE | | | rw | r | | | | |
//! | 15 | collisions (ticket 46: each slot's contacts, the snapshot, the patches' bounds and candidates, the triangles' boxes) | 800 B | STORAGE | r | r | | rw | | | | |
//! | 16 | drag (uniform, 2064 B: up to 64 held vertices; tickets 17 and 34) | | UNIFORM, COPY_DST | | ✓ | | ✓ | | | | |
//! | 17 | shape (ticket 46: the broad phase's data that does not change) | | STORAGE | | | | | | | | |
//! | 18 | marks (v2 ticket 19: the rest rule's two marks of each slot, `vec4`) | 32 B | STORAGE, COPY_DST | | | | | | | | rw |
//!
//! Storage buffers per stage: predict 5, solve 8, elements 6, update 4, limit 3, sew 2, normals 5,
//! motion 5 (`solve` uses all of the default 8 since ticket 46; the drag of tickets 17 and 34 is a
//! uniform). The cloth's contacts with itself (ticket 46, [`crate::collide`]) have four more entry
//! points: `patch_bounds` (bindings 0, 2, 3, 6, 15, 17), `patch_pairs` (0, 15, 17), `find_contacts`
//! (0, 2, 5, 6, 10, 11, 12, 15, 17: 6 storage buffers) and `snapshot` (0, 2, 15); `predict` and
//! `update` read and write it too (the start of a step against the nearest contact). A cloth that
//! does not collide with itself runs `predict`, `solve` and `update` made with the shader's
//! `COLLIDE` false: their pipelines have no contact code.
//! Uniform buffers per stage: 4 in `solve` (params for the seams' damper of ticket 31, colour
//! range, body, drag; the default is 12; the drag's 2064 B are far within the default 64 KiB per
//! binding). The index buffer (u32, the triangles' corners) is for drawing only.
//! The body's field (ticket 15) is a texture, not a storage buffer: it is made once per body and
//! device ([`ClothPipelines`] keeps the last one, so a cloth built again does not upload it
//! again) and filled by the first frame that uses it (a copy from a staging buffer).
//!
//! **A frame** ([`GpuCloth::step`]): one compute pass; with the cloth's contacts with itself
//! (ticket 46) first `patch_bounds`, `patch_pairs` and `find_contacts`; then for each of the
//! `substeps` steps: `predict`, `iterations` × (`snapshot` with the contacts, then `solve` once per
//! colour, the colour's slot range at its dynamic offset),
//! `element_energy` (one thread per element: the change of its energy; ticket 42), `update` (the
//! velocities, and the change of the energy each slot owns: its motion, its drag springs and the
//! elements whose first corner it is), `limit_energy` (one workgroup: if the step gained energy,
//! the velocities are scaled so that it did not; ticket 42), and `sew` if the cloth has seams (the stiffness of the open ones that close slowly
//! rises: it is GPU state, so frames can be recorded many at a time); then `vertex_normals`.
//! Every few frames also `measure_motion` and a copy of the motion buffer into a mappable buffer,
//! mapped without waiting ([`GpuCloth::motion`] picks it up in a later frame; one read in
//! flight). Nothing else comes back from the GPU in a frame.
//!
//! **A staged drape** (v2 ticket 47, [`crate::stage`]): in its first frames `find_contacts` is the
//! one made with `STAGING` (no contacts between the pieces of a pair), and at the end of the last of
//! them `snapshot` and `lay_stage` run once for each layer of a chain (cpu.rs `lay`).
//!
//! **A drag** (tickets 17 and 34, [`Drag`]): [`GpuCloth::set_drag`] writes the drag uniform (the
//! held slots with their targets and stiffness, and the reach of their springs) when the pointer
//! moves; `solve` looks for its slot among the held ones and adds their springs to its block. The
//! patch lives in that uniform (at most [`MAX_POINTS`] vertices): no storage buffer and no binding
//! more. The pick that finds the patch reads the positions back once, when the pointer goes down
//! ([`GpuCloth::read_positions`]).
//!
//! **A re-mesh** (ticket 19): [`GpuCloth::read_state`] reads the positions, the slots and the
//! springs back in one copy; the new cloth starts from the state that [`crate::carry_state`] made
//! of it ([`GpuCloth::set_state`]).

use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::{Context, Poll, Waker};

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

use crate::body::{Body, CONTACT_RANGE, FRICTION_SPEED, HARD_SHARE};
use crate::collide::{BOUNDS, CANDIDATES, Collision, LIST};
use crate::drag::{Drag, MAX_POINTS};
use crate::drawn::Drawn;
use crate::energy::energy_slack;
use crate::params::{REST_MAX_SPEED, REST_TIME, STILL_REACH, STILL_TIME, SimParams, is_calm};
use crate::remesh::ClothState;
use crate::setup::{ClothSetup, Contact, Spring};
use crate::sew::seam_ramp;
use crate::stage::STAGE_FRAMES;

/// The WGSL source of the solver.
pub const SHADER: &str = include_str!(concat!(env!("OUT_DIR"), "/solver.wgsl"));
/// Threads per workgroup of the per-slot entry points (`WORKGROUP` in the shader).
pub const WORKGROUP: u32 = 64;
/// Threads of the one `measure_motion` and `limit_energy` workgroup (`MOTION_WORKGROUP`).
pub const MOTION_WORKGROUP: u32 = 256;
/// The most storage buffers one entry point binds (`solve`).
pub const STORAGE_BUFFERS_PER_STAGE: u32 = 8;
/// The most uniform buffers one entry point binds (`solve`: params, colour range, body, drag).
pub const UNIFORM_BUFFERS_PER_STAGE: u32 = 4;
/// The largest binding number (the marks of the rest rule, v2 ticket 19).
const LAST_BINDING: u32 = MARKS_BINDING;
/// Workgroup memory of `measure_motion`, bytes: three sums, a `vec2` of the farthest from the
/// marks and two words of the marks to set (`limit_energy` uses four sums).
const MOTION_WORKGROUP_BYTES: u32 = 5 * 4 * MOTION_WORKGROUP + 16;
/// Frames between two motion readings (a reading takes one or two frames to come back).
pub const MOTION_EVERY: u64 = 6;
/// The binding of the drag uniform (ticket 17).
pub const DRAG_BINDING: u32 = 16;
/// The binding of the cloth's contacts with itself in a step (ticket 46).
pub const COLLISIONS_BINDING: u32 = 15;
/// The binding of the broad phase's data that does not change (ticket 46).
pub const SHAPE_BINDING: u32 = 17;
/// The binding of the rest rule's marks (v2 ticket 19: two `vec4` per slot).
pub const MARKS_BINDING: u32 = 18;

/// `Params` in the shader.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct ParamsUniform {
    /// xyz: g h² (m); w: h (s).
    pub gravity: [f32; 4],
    pub count: u32,
    /// (1 − air drag h) h.
    pub keep_h: f32,
    /// The seam spring count (ticket 16).
    pub springs: u32,
    /// The triangle count (ticket 42: `element_energy`).
    pub triangles: u32,
    /// The seams' stiffness ramp and damping ([`seam_ramp`]).
    pub seam: [f32; 4],
    /// The hinge count (ticket 42: `element_energy`).
    pub hinges: u32,
    /// The patches of the cloth's contacts with itself (ticket 46; 0: it does not collide with
    /// itself).
    pub patches: u32,
    /// The largest reach of a contact, m ([`crate::collide::Collision::reach`]).
    pub reach: f32,
    /// A frame's length, s (the cloth's contacts are found once a frame).
    pub frame: f32,
    /// Where the parts of `shape` start after the slots' words ([`Collision::starts`]): the
    /// slots' seams, the triangles' flags, the patches, their slots, their triangles, the
    /// patches' links and regions; and the words of a row of the links.
    pub seams_at: u32,
    pub flags_at: u32,
    pub patches_at: u32,
    pub patch_slots_at: u32,
    pub patch_triangles_at: u32,
    pub links_at: u32,
    pub regions_at: u32,
    pub link_row: u32,
    /// Where the parts of `collisions` start after the lists, `vec4`s
    /// ([`CollisionsLayout`]): the snapshot, the patches' bounds and candidates, the triangles'
    /// boxes.
    pub snapshot_at: u32,
    pub bounds_at: u32,
    pub candidates_at: u32,
    pub boxes_at: u32,
    /// The staged drape (v2 ticket 47, [`Collision::stage_pairs`] and
    /// [`Collision::stage_points`]): their counts and where they are in `shape`.
    pub stage_pairs: u32,
    pub stage_pairs_at: u32,
    pub stage_points: u32,
    pub stage_points_at: u32,
}

impl ParamsUniform {
    /// The same numbers as `CpuSolver::step`, and the counts of `setup` and of its broad phase's
    /// data (ticket 46; `None`: it does not collide with itself).
    pub fn new(params: &SimParams, setup: &ClothSetup, collision: Option<&Collision>) -> Self {
        let h = params.step();
        let gravity = params.gravity * (h * h);
        let keep = (1.0 - params.air_damping * h).max(0.0);
        let mut uniform = Self {
            gravity: [gravity.x, gravity.y, gravity.z, h],
            count: setup.vertex_count() as u32,
            keep_h: keep * h,
            springs: setup.springs.len() as u32,
            triangles: setup.triangles.len() as u32,
            seam: seam_ramp(params),
            hinges: setup.hinges.len() as u32,
            patches: collision.map_or(0, |c| c.patch_count() as u32),
            reach: collision.map_or(0.0, |c| c.reach),
            frame: params.frame_time,
            ..Self::zeroed()
        };
        if let Some(c) = collision {
            let [
                _,
                seams,
                flags,
                patches,
                slots,
                triangles,
                links,
                regions,
                pairs,
                points,
            ] = c.starts();
            uniform.stage_pairs = c.stage_pairs.len() as u32;
            uniform.stage_pairs_at = pairs;
            uniform.stage_points = c.stage_points.len() as u32;
            uniform.stage_points_at = points;
            let layout = CollisionsLayout::new(setup, c);
            uniform.seams_at = seams;
            uniform.flags_at = flags;
            uniform.patches_at = patches;
            uniform.patch_slots_at = slots;
            uniform.patch_triangles_at = triangles;
            uniform.links_at = links;
            uniform.regions_at = regions;
            uniform.link_row = c.row() as u32;
            uniform.snapshot_at = layout.snapshot;
            uniform.bounds_at = layout.bounds;
            uniform.candidates_at = layout.candidates;
            uniform.boxes_at = layout.boxes;
        }
        uniform
    }
}

/// The parts of the `collisions` buffer (ticket 46), `vec4`s: per slot its list ([`LIST`]),
/// then the snapshot (one per slot), per patch its bounds ([`BOUNDS`]) and its candidates
/// ([`CANDIDATES`]), per triangle its box (2).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CollisionsLayout {
    pub snapshot: u32,
    pub bounds: u32,
    pub candidates: u32,
    pub boxes: u32,
    /// The `vec4`s of the buffer.
    pub len: u32,
}

impl CollisionsLayout {
    pub fn new(setup: &ClothSetup, collision: &Collision) -> Self {
        let (count, patches) = (setup.vertex_count(), collision.patch_count());
        let snapshot = count * LIST;
        let bounds = snapshot + count;
        let candidates = bounds + patches * BOUNDS;
        let boxes = candidates + patches * CANDIDATES;
        let len = boxes + 2 * setup.triangles.len();
        Self {
            snapshot: snapshot as u32,
            bounds: bounds as u32,
            candidates: candidates as u32,
            boxes: boxes as u32,
            len: len as u32,
        }
    }
}

/// `Body` in the shader (ticket 15).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct BodyUniform {
    /// xyz: grid node (0, 0, 0), m; w: 1 / the grid step.
    pub origin: [f32; 4],
    /// xyz: the nodes along x, y, z; w: 1 if the cloth collides.
    pub size: [u32; 4],
    /// x: the floor height, m; y: the static friction range of a step, `FRICTION_SPEED` h (m);
    /// z: `CONTACT_RANGE` (m); w: `HARD_SHARE`.
    pub contact: [f32; 4],
}

impl BodyUniform {
    /// The same numbers as the CPU step (`Body::sample`, `CpuSolver`). `None`: no body.
    pub fn new(body: Option<&Body>, params: &SimParams) -> Self {
        let Some(body) = body else {
            // The friction and contact ranges are also the cloth's contacts' (ticket 46).
            return Self {
                origin: [0.0, 0.0, 0.0, 1.0],
                size: [1, 1, 1, 0],
                contact: [
                    0.0,
                    FRICTION_SPEED * params.step(),
                    CONTACT_RANGE,
                    HARD_SHARE,
                ],
            };
        };
        let [nx, ny, nz] = body.size;
        Self {
            origin: [body.origin.x, body.origin.y, body.origin.z, 1.0 / body.cell],
            size: [nx, ny, nz, 1],
            contact: [
                body.floor,
                FRICTION_SPEED * params.step(),
                CONTACT_RANGE,
                HARD_SHARE,
            ],
        }
    }
}

/// `Range` in the shader.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct RangeUniform {
    pub start: u32,
    pub count: u32,
    pub pad: [u32; 2],
}

/// `DragPoint` in the shader (ticket 34): goal xyz the target (m), w the stiffness (N/m).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct DragPointUniform {
    pub goal: [f32; 4],
    pub slot: u32,
    pub pad: [u32; 3],
}

/// `Drag` in the shader (tickets 17 and 34): the held vertices (`count` of them, 0: no drag) and
/// the reach of their springs (m).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct DragUniform {
    pub count: u32,
    pub reach: f32,
    pub pad: [u32; 2],
    pub points: [DragPointUniform; MAX_POINTS],
}

impl DragUniform {
    /// The uniform of a drag (`None`: no drag; at most [`MAX_POINTS`] points).
    pub fn new(drag: Option<&Drag>) -> Self {
        let mut uniform = Self::zeroed();
        if let Some(drag) = drag {
            let points = &drag.points[..drag.points.len().min(MAX_POINTS)];
            uniform.count = points.len() as u32;
            uniform.reach = drag.reach;
            for (to, p) in uniform.points.iter_mut().zip(points) {
                *to = DragPointUniform {
                    goal: [p.target.x, p.target.y, p.target.z, p.stiffness],
                    slot: p.slot,
                    pad: [0; 3],
                };
            }
        }
        uniform
    }
}

/// `Slot` in the shader.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct SlotState {
    pub velocity: [f32; 4],
    pub previous: [f32; 4],
    pub inertia: [f32; 4],
}

/// Why the solver cannot run on a device.
#[derive(Debug, Clone, PartialEq)]
pub struct LimitError(pub String);

impl std::fmt::Display for LimitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "This GPU cannot run the cloth simulation: {}", self.0)
    }
}

impl std::error::Error for LimitError {}

/// Checks that the device's limits fit the solver (they always do with WebGPU's defaults).
pub fn check_limits(limits: &wgpu::Limits) -> Result<(), LimitError> {
    let need = |ok: bool, what: &str| {
        if ok {
            Ok(())
        } else {
            Err(LimitError(what.to_owned()))
        }
    };
    need(
        limits.max_storage_buffers_per_shader_stage >= STORAGE_BUFFERS_PER_STAGE,
        "it allows fewer than 8 storage buffers per shader stage",
    )?;
    need(
        limits.max_sampled_textures_per_shader_stage >= 1,
        "it allows no texture in a compute shader",
    )?;
    need(
        limits.max_uniform_buffers_per_shader_stage >= UNIFORM_BUFFERS_PER_STAGE,
        "it allows fewer than 4 uniform buffers per shader stage",
    )?;
    need(
        limits.max_uniform_buffer_binding_size >= std::mem::size_of::<DragUniform>() as u64,
        "its uniform buffers hold less than 2 KB",
    )?;
    need(
        limits.max_dynamic_uniform_buffers_per_pipeline_layout >= 1,
        "it allows no dynamic uniform buffer",
    )?;
    need(
        limits.max_bindings_per_bind_group > LAST_BINDING,
        "it allows fewer than 19 bindings per bind group",
    )?;
    need(
        limits.max_compute_invocations_per_workgroup >= MOTION_WORKGROUP
            && limits.max_compute_workgroup_size_x >= MOTION_WORKGROUP,
        "its compute workgroups are smaller than 256 threads",
    )?;
    need(
        limits.max_compute_workgroup_storage_size >= MOTION_WORKGROUP_BYTES,
        "its compute workgroup memory is smaller than 4 KB",
    )
}

/// The compute pipelines of the solver on one device (made once; every [`GpuCloth`] on the
/// device uses them; cloning shares them).
#[derive(Debug, Clone)]
pub struct ClothPipelines {
    predict: Kernel,
    solve: Kernel,
    elements: Kernel,
    update: Kernel,
    limit: Kernel,
    sew: Kernel,
    normals: Kernel,
    motion: Kernel,
    /// The cloth's contacts with itself (ticket 46).
    bounds: Kernel,
    pairs: Kernel,
    find: Kernel,
    snapshot: Kernel,
    /// The staged drape (v2 ticket 47): the lay, and `find` without the contacts of its pairs,
    /// made for the first cloth with a stage.
    find_staging: Arc<Mutex<Option<wgpu::ComputePipeline>>>,
    lay: Kernel,
    /// `predict`, `solve` and `update` without the code of the cloth's contacts (`COLLIDE` false
    /// in the shader; ticket 46), for a cloth that does not collide with itself. Their layouts are
    /// those of the kernels with it, so the same bind groups serve both.
    predict_alone: Kernel,
    solve_alone: Kernel,
    update_alone: Kernel,
    /// The solver's code and the kernels of a cloth with folds (v2 ticket 23), made for the
    /// first such cloth.
    module: wgpu::ShaderModule,
    folds: Arc<Mutex<Option<FoldKernels>>>,
    /// The kernel that draws the layers of pressed pleats apart (v2 ticket 24), made for the
    /// first such cloth.
    lift: Arc<Mutex<Option<wgpu::ComputePipeline>>>,
    /// The stride of the colour ranges in the uniform buffer (the device's uniform offset
    /// alignment).
    range_stride: u64,
    /// The last body field made on this device (ticket 15): a cloth built again with the same
    /// body uses it again.
    body: Arc<Mutex<Option<Arc<BodyTexture>>>>,
}

/// `solve` (with and without the cloth's contacts) and `element_energy` with the code of the
/// folds (`FOLDS` true in the shader; v2 ticket 23). Their layouts are those of the kernels
/// without it.
#[derive(Debug, Clone)]
struct FoldKernels {
    solve: Kernel,
    solve_alone: Kernel,
    elements: Kernel,
    normals: Kernel,
}

/// The pipeline of `entry` of the solver with these override constants.
fn compute_pipeline(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    entry: &'static str,
    layout: &wgpu::BindGroupLayout,
    constants: &[(&str, f64)],
) -> wgpu::ComputePipeline {
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(entry),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(entry),
        layout: Some(&pipeline_layout),
        module,
        entry_point: Some(entry),
        compilation_options: wgpu::PipelineCompilationOptions {
            constants,
            ..Default::default()
        },
        cache: None,
    })
}

/// A body's signed distance field on the GPU: an `r16float` 3D texture (no sampler: the shader
/// interpolates with `textureLoad`), filled by the first frame that uses it from a staging
/// buffer (rows padded to 256 bytes), because [`GpuCloth::new`] has no queue. Without a body:
/// a 1 × 1 × 1 texture (WebGPU clears it to zero) that the shader does not read.
#[derive(Debug)]
struct BodyTexture {
    body: Option<Arc<Body>>,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    /// The field's bytes and their row length, until a frame copies them.
    staging: Mutex<Option<(wgpu::Buffer, u32)>>,
}

impl BodyTexture {
    fn new(device: &wgpu::Device, body: Option<&Arc<Body>>) -> Result<Self, LimitError> {
        let [nx, ny, nz] = body.map_or([1, 1, 1], |b| b.size);
        let max = device.limits().max_texture_dimension_3d;
        if nx.max(ny).max(nz) > max {
            return Err(LimitError(format!(
                "the avatar's field needs a 3D texture of {nx} × {ny} × {nz}"
            )));
        }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("body field"),
            size: wgpu::Extent3d {
                width: nx,
                height: ny,
                depth_or_array_layers: nz,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::R16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D3),
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let staging = body.map(|body| {
            let row = nx as usize * 2;
            let stride = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize);
            let mut bytes = vec![0u8; stride * (ny * nz) as usize];
            for (line, values) in body.values.chunks_exact(nx as usize).enumerate() {
                let out = &mut bytes[line * stride..line * stride + row];
                out.copy_from_slice(bytemuck::cast_slice(values));
            }
            let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("body field staging"),
                contents: &bytes,
                usage: wgpu::BufferUsages::COPY_SRC,
            });
            (buffer, stride as u32)
        });
        Ok(Self {
            body: body.cloned(),
            texture,
            view,
            staging: Mutex::new(staging),
        })
    }

    /// Records the copy of the field into the texture, the first time only.
    fn upload(&self, encoder: &mut wgpu::CommandEncoder) {
        let Some((buffer, stride)) = lock(&self.staging).take() else {
            return;
        };
        let size = self.texture.size();
        encoder.copy_buffer_to_texture(
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: Some(size.height),
                },
            },
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            size,
        );
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Debug, Clone)]
struct Kernel {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::ComputePipeline,
    bindings: &'static [u32],
}

/// The type of each binding (see the table in the module docs).
fn binding_type(binding: u32) -> wgpu::BindingType {
    let storage = |read_only| wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Storage { read_only },
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    match binding {
        0 => wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<ParamsUniform>() as u64),
        },
        1 => wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: true,
            min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<RangeUniform>() as u64),
        },
        10 => wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<BodyUniform>() as u64),
        },
        11 => wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D3,
            multisampled: false,
        },
        2 | 3 | 8 | 9 | 13 | 14 | COLLISIONS_BINDING | MARKS_BINDING => storage(false),
        DRAG_BINDING => wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<DragUniform>() as u64),
        },
        _ => storage(true),
    }
}

impl ClothPipelines {
    /// Compiles the solver. Fails with a clear message if the device's limits are too small.
    pub fn new(device: &wgpu::Device) -> Result<Self, LimitError> {
        let limits = device.limits();
        check_limits(&limits)?;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("cloth solver"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline =
            |entry: &'static str, layout: &wgpu::BindGroupLayout, constants: &[(&str, f64)]| {
                compute_pipeline(device, &module, entry, layout, constants)
            };
        let kernel = |entry: &'static str, bindings: &'static [u32]| {
            let entries: Vec<wgpu::BindGroupLayoutEntry> = bindings
                .iter()
                .map(|&binding| wgpu::BindGroupLayoutEntry {
                    binding,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: binding_type(binding),
                    count: None,
                })
                .collect();
            let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(entry),
                entries: &entries,
            });
            Kernel {
                pipeline: pipeline(entry, &layout, &[]),
                layout,
                bindings,
            }
        };
        let alone = |entry: &'static str, with: &Kernel| Kernel {
            pipeline: pipeline(entry, &with.layout, &[("COLLIDE", 0.0)]),
            ..with.clone()
        };
        let predict = kernel("predict", &PREDICT);
        let solve = kernel("solve", &SOLVE);
        let update = kernel("update", &UPDATE);
        let find = kernel("find_contacts", &FIND_CONTACTS);
        Ok(Self {
            find_staging: Arc::default(),
            lay: kernel("lay_stage", &LAY_STAGE),
            predict_alone: alone("predict", &predict),
            solve_alone: alone("solve", &solve),
            update_alone: alone("update", &update),
            predict,
            solve,
            elements: kernel("element_energy", &ELEMENTS),
            update,
            limit: kernel("limit_energy", &LIMIT),
            sew: kernel("sew", &SEW),
            normals: kernel("vertex_normals", &NORMALS),
            motion: kernel("measure_motion", &MOTION),
            bounds: kernel("patch_bounds", &PATCH_BOUNDS),
            pairs: kernel("patch_pairs", &PATCH_PAIRS),
            find,
            snapshot: kernel("snapshot", &SNAPSHOT),
            folds: Arc::default(),
            lift: Arc::default(),
            module: module.clone(),
            range_stride: (limits.min_uniform_buffer_offset_alignment as u64)
                .max(std::mem::size_of::<RangeUniform>() as u64),
            body: Arc::default(),
        })
    }

    /// The kernels of a cloth with folds.
    fn fold_kernels(&self, device: &wgpu::Device) -> FoldKernels {
        let make = |with: &Kernel, entry: &'static str, constants: &[(&str, f64)]| Kernel {
            pipeline: compute_pipeline(device, &self.module, entry, &with.layout, constants),
            ..with.clone()
        };
        lock(&self.folds)
            .get_or_insert_with(|| FoldKernels {
                solve: make(&self.solve, "solve", &[("FOLDS", 1.0)]),
                solve_alone: make(&self.solve, "solve", &[("COLLIDE", 0.0), ("FOLDS", 1.0)]),
                elements: make(&self.elements, "element_energy", &[("FOLDS", 1.0)]),
                normals: make(&self.normals, "vertex_normals", &[("FOLDS", 1.0)]),
            })
            .clone()
    }

    /// The kernel of a cloth that is drawn apart from where the solver has it.
    fn lift_pipeline(&self, device: &wgpu::Device) -> wgpu::ComputePipeline {
        lock(&self.lift)
            .get_or_insert_with(|| crate::drawn::pipeline(device))
            .clone()
    }

    /// `find_contacts` without the contacts of the pairs of the stage (v2 ticket 47).
    fn staging_pipeline(&self, device: &wgpu::Device) -> wgpu::ComputePipeline {
        lock(&self.find_staging)
            .get_or_insert_with(|| {
                let staging = [("STAGING", 1.0)];
                compute_pipeline(
                    device,
                    &self.module,
                    "find_contacts",
                    &self.find.layout,
                    &staging,
                )
            })
            .clone()
    }

    /// The GPU field of `body`: the last one if it is the same body, else a new one.
    fn body_texture(
        &self,
        device: &wgpu::Device,
        body: Option<&Arc<Body>>,
    ) -> Result<Arc<BodyTexture>, LimitError> {
        let Some(body) = body else {
            return BodyTexture::new(device, None).map(Arc::new);
        };
        let mut last = lock(&self.body);
        if let Some(texture) = last.as_ref()
            && texture.body.as_ref().is_some_and(|b| Arc::ptr_eq(b, body))
        {
            return Ok(texture.clone());
        }
        let texture = Arc::new(BodyTexture::new(device, Some(body))?);
        *last = Some(texture.clone());
        Ok(texture)
    }
}

/// The bindings of each entry point (the table in the module docs).
pub const PREDICT: [u32; 8] = [0, 2, 3, 4, 10, 11, 12, COLLISIONS_BINDING];
pub const SOLVE: [u32; 13] = [
    0,
    1,
    2,
    3,
    5,
    6,
    7,
    10,
    11,
    12,
    13,
    COLLISIONS_BINDING,
    DRAG_BINDING,
];
pub const ELEMENTS: [u32; 7] = [0, 2, 3, 6, 7, 13, 14];
pub const UPDATE: [u32; 7] = [0, 2, 3, 5, 14, COLLISIONS_BINDING, DRAG_BINDING];
pub const LIMIT: [u32; 4] = [0, 3, 4, 9];
pub const SEW: [u32; 3] = [0, 2, 13];
pub const NORMALS: [u32; 6] = [0, 2, 5, 6, 7, 8];
pub const MOTION: [u32; 6] = [0, 2, 3, 4, 9, MARKS_BINDING];
pub const PATCH_BOUNDS: [u32; 6] = [0, 2, 3, 6, COLLISIONS_BINDING, SHAPE_BINDING];
pub const PATCH_PAIRS: [u32; 3] = [0, COLLISIONS_BINDING, SHAPE_BINDING];
pub const FIND_CONTACTS: [u32; 9] = [0, 2, 5, 6, 10, 11, 12, COLLISIONS_BINDING, SHAPE_BINDING];
pub const SNAPSHOT: [u32; 3] = [0, 2, COLLISIONS_BINDING];
pub const LAY_STAGE: [u32; 7] = [0, 2, 3, 10, 11, COLLISIONS_BINDING, SHAPE_BINDING];

/// One reading of the cloth's motion (at the end of a frame).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Motion {
    /// The frame it was measured after (frames since the start or the last reset).
    pub frame: u64,
    /// Mass-weighted RMS speed, m/s.
    pub rms_speed: f32,
    /// The fastest vertex, m/s.
    pub max_speed: f32,
    /// The farthest vertex from each mark of [`STILL_REACH`], m. The mark that it has left is set
    /// again after the reading.
    pub moved: [f32; 2],
}

/// Decides when the cloth is at rest from readings that come every few frames ([`STILL_REACH`]):
/// no vertex farther than 4 mm from a mark over [`REST_TIME`] of simulated time; or calm (see
/// [`is_calm`]) in every reading over that time and no vertex farther than 12 mm from a mark over
/// 1 s.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RestWatch {
    calm_since: Option<u64>,
    still_since: [Option<u64>; 2],
}

impl RestWatch {
    /// Takes a reading; returns true if the cloth is at rest.
    pub fn observe(&mut self, motion: &Motion, frame_time: f32) -> bool {
        let held = |since: Option<u64>, time: f32| {
            since.is_some_and(|since| (motion.frame - since) as f32 * frame_time >= time - 1.0e-4)
        };
        for ((since, &moved), reach) in self
            .still_since
            .iter_mut()
            .zip(&motion.moved)
            .zip(STILL_REACH)
        {
            if moved >= reach {
                *since = Some(motion.frame);
            } else {
                since.get_or_insert(motion.frame);
            }
        }
        if is_calm(motion.rms_speed, motion.max_speed) {
            self.calm_since.get_or_insert(motion.frame);
        } else {
            self.calm_since = None;
        }
        let [near, wide] = self.still_since;
        held(near, STILL_TIME[0]) || held(self.calm_since, REST_TIME) && held(wide, STILL_TIME[1])
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

/// A buffer read that is on its way (map_async). Poll it with [`Readback::take`] (never blocks)
/// or await it.
#[derive(Debug)]
pub struct Readback {
    buffer: wgpu::Buffer,
    state: Arc<Mutex<ReadState>>,
    /// The buffer is of this read alone: it is destroyed once read (WebGPU frees nothing on drop).
    own: bool,
}

#[derive(Debug, Default)]
struct ReadState {
    result: Option<Result<(), wgpu::BufferAsyncError>>,
    waker: Option<Waker>,
}

impl Readback {
    /// Copies `size` bytes of `source` into a new mappable buffer (one submit) and maps it.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        source: &wgpu::Buffer,
        size: u64,
    ) -> Readback {
        let encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("cloth readback"),
        });
        Readback::after(device, queue, encoder, &[(source, size)])
    }

    /// At the end of `encoder`, copies the first bytes of each source (their sizes given, each a
    /// multiple of 4) one after the other into a new mappable buffer; then submits it and maps
    /// the buffer: what the encoder's work wrote, in one readback.
    pub fn after(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mut encoder: wgpu::CommandEncoder,
        sources: &[(&wgpu::Buffer, u64)],
    ) -> Readback {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("cloth readback"),
            size: sources.iter().map(|&(_, size)| size).sum::<u64>().max(4),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut at = 0;
        for &(source, size) in sources {
            if size > 0 {
                encoder.copy_buffer_to_buffer(source, 0, &buffer, at, size);
            }
            at += size;
        }
        queue.submit([encoder.finish()]);
        Readback::map(buffer)
    }

    /// Maps `buffer` (after the submit that filled it).
    fn map(buffer: wgpu::Buffer) -> Readback {
        let state = Arc::new(Mutex::new(ReadState::default()));
        let done = state.clone();
        buffer.map_async(wgpu::MapMode::Read, .., move |result| {
            let mut state = done.lock().unwrap_or_else(|e| e.into_inner());
            state.result = Some(result);
            if let Some(waker) = state.waker.take() {
                waker.wake();
            }
        });
        Readback {
            buffer,
            state,
            own: true,
        }
    }

    /// The bytes if the map is done (then the buffer is unmapped), `None` while it is not.
    pub fn take(&self) -> Option<Result<Vec<u8>, wgpu::BufferAsyncError>> {
        let result = self
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .result
            .take()?;
        Some(result.and_then(|()| {
            let bytes = self
                .buffer
                .get_mapped_range(..)
                .map(|view| view.to_vec())
                .map_err(|_| wgpu::BufferAsyncError);
            self.buffer.unmap();
            if self.own {
                self.buffer.destroy();
            }
            bytes
        }))
    }
}

impl Future for Readback {
    type Output = Result<Vec<u8>, wgpu::BufferAsyncError>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        if let Some(result) = self.take() {
            return Poll::Ready(result);
        }
        self.state.lock().unwrap_or_else(|e| e.into_inner()).waker = Some(cx.waker().clone());
        // The callback may have run between `take` and storing the waker.
        match self.take() {
            Some(result) => Poll::Ready(result),
            None => Poll::Pending,
        }
    }
}

/// One cloth system on the GPU.
#[derive(Debug)]
pub struct GpuCloth {
    pipelines: ClothPipelines,
    /// For a cloth with folds (v2 ticket 23): its kernels.
    folds: Option<FoldKernels>,
    setup: ClothSetup,
    params: SimParams,
    positions: wgpu::Buffer,
    /// For a cloth that is drawn away from where the solver has it (v2 ticket 24).
    drawn: Option<Drawn>,
    normals: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
    slots: wgpu::Buffer,
    /// The seam springs (ticket 16): their stiffness changes as the cloth runs.
    springs: wgpu::Buffer,
    motion: wgpu::Buffer,
    motion_read: wgpu::Buffer,
    /// The rest rule's marks (v2 ticket 19): written by `measure_motion` and by a new state.
    marks: wgpu::Buffer,
    /// The body's field (ticket 15; a stand-in without a body).
    body: Arc<BodyTexture>,
    predict: wgpu::BindGroup,
    solve: wgpu::BindGroup,
    elements: wgpu::BindGroup,
    update: wgpu::BindGroup,
    limit: wgpu::BindGroup,
    sew: wgpu::BindGroup,
    normals_group: wgpu::BindGroup,
    motion_group: wgpu::BindGroup,
    /// The cloth's contacts with itself (ticket 46): the bind groups and the patch count (0:
    /// none).
    bounds_group: wgpu::BindGroup,
    pairs_group: wgpu::BindGroup,
    find_group: wgpu::BindGroup,
    snapshot_group: wgpu::BindGroup,
    lay_group: wgpu::BindGroup,
    /// The frames of the staged drape of this cloth (v2 ticket 47; 0: it has none), and the
    /// frame count at which its upper layers are laid since the last start (0: they are).
    stage_frames: u64,
    staged_until: u64,
    /// The `find_contacts` of the frames of the stage, and the passes of its lay.
    find_staging: Option<wgpu::ComputePipeline>,
    lays: u32,
    patches: u32,
    /// The dynamic offset of each colour's range.
    range_offsets: Vec<u32>,
    frames: u64,
    /// The motion read in flight, and the frame it measures.
    reading: Option<(Readback, u64, u64)>,
    /// Bumped by `reset`: readings from before are dropped.
    epoch: u64,
    busy: Arc<AtomicBool>,
    /// The drag uniform and the drag in it (ticket 17).
    drag_buffer: wgpu::Buffer,
    drag: Option<Drag>,
    /// Every buffer that this cloth made, for [`GpuCloth::destroy`].
    made: Vec<wgpu::Buffer>,
}

/// The bytes of the positions, the slots and the springs of a cloth of `setup`.
fn state_sizes(setup: &ClothSetup) -> [u64; 3] {
    let count = setup.vertex_count() as u64;
    [
        count * 16,
        count * std::mem::size_of::<SlotState>() as u64,
        (setup.springs.len() * std::mem::size_of::<Spring>()) as u64,
    ]
}

/// The state in the bytes of [`GpuCloth::read_state`] of a cloth of `setup` (a cloth that is gone
/// meanwhile: v2 ticket 12); `None` if they are not its.
pub fn parse_state(setup: &ClothSetup, bytes: &[u8]) -> Option<ClothState> {
    let [positions, slots, springs] = state_sizes(setup).map(|n| n as usize);
    if bytes.len() < positions + slots + springs {
        return None;
    }
    let states: Vec<SlotState> = bytemuck::pod_collect_to_vec(&bytes[positions..positions + slots]);
    let springs: Vec<Spring> =
        bytemuck::pod_collect_to_vec(&bytes[positions + slots..positions + slots + springs]);
    Some(ClothState {
        positions: vec3_positions(&bytes[..positions]),
        velocities: states
            .iter()
            .map(|s| glam::Vec3::new(s.velocity[0], s.velocity[1], s.velocity[2]))
            .collect(),
        springs,
    })
}

impl GpuCloth {
    /// Uploads `setup` (it must not be empty), with the broad phase's data of its contacts with
    /// itself if it collides (ticket 46). The cloth starts at the setup's first positions.
    pub fn new(
        device: &wgpu::Device,
        pipelines: &ClothPipelines,
        setup: ClothSetup,
        params: SimParams,
    ) -> Result<Self, LimitError> {
        let count = setup.vertex_count();
        let collision = setup.collide.then(|| Collision::new(&setup)).flatten();
        let shape = collision.as_ref().map(Collision::words).unwrap_or_default();
        let patches = collision.as_ref().map_or(0, |c| c.patch_count() as u32);
        let limits = device.limits();
        let stage_frames = match &collision {
            Some(c) if setup.body.is_some() && !c.stage_points.is_empty() => {
                u64::from(STAGE_FRAMES)
            }
            _ => 0,
        };
        let largest = [
            count * std::mem::size_of::<SlotState>(),
            setup.adjacency.len() * 4,
            setup.triangles.len() * std::mem::size_of::<crate::Triangle>(),
            setup.hinges.len() * std::mem::size_of::<crate::Hinge>(),
            setup.springs.len() * std::mem::size_of::<Spring>(),
            element_count(&setup) * 4,
            collisions_size(&setup, collision.as_ref()),
            shape.len() * 4,
        ]
        .into_iter()
        .max()
        .unwrap_or(0) as u64;
        if largest
            > limits
                .max_storage_buffer_binding_size
                .min(limits.max_buffer_size)
        {
            return Err(LimitError(format!(
                "the cloth ({count} vertices) needs a {largest}-byte buffer"
            )));
        }
        if count
            .max(element_count(&setup))
            .div_ceil(WORKGROUP as usize)
            > limits.max_compute_workgroups_per_dimension as usize
        {
            return Err(LimitError(format!(
                "the cloth has too many vertices ({count})"
            )));
        }

        let made = std::cell::RefCell::new(Vec::new());
        let init = |label: &str, contents: &[u8], usage: wgpu::BufferUsages| {
            let padded;
            let contents = if contents.len() < MIN_BUFFER_BYTES {
                padded = [contents, &[0u8; MIN_BUFFER_BYTES][contents.len()..]].concat();
                &padded[..]
            } else {
                contents
            };
            let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            });
            made.borrow_mut().push(buffer.clone());
            buffer
        };
        let storage = wgpu::BufferUsages::STORAGE;
        let positions = init(
            "cloth positions",
            bytemuck::cast_slice(&vec4_positions(&setup.positions)),
            storage
                | wgpu::BufferUsages::VERTEX
                | wgpu::BufferUsages::COPY_SRC
                | wgpu::BufferUsages::COPY_DST,
        );
        let normals = init(
            "cloth normals",
            bytemuck::cast_slice(&vec![[0.0f32, 0.0, 1.0, 0.0]; count]),
            storage | wgpu::BufferUsages::VERTEX,
        );
        let draw = setup.draw_indices();
        let indices = init(
            "cloth indices",
            bytemuck::cast_slice(&draw),
            wgpu::BufferUsages::INDEX,
        );
        let slots = init(
            "cloth slots",
            bytemuck::cast_slice(&first_slots(&setup)),
            storage | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
        );
        let vertices: Vec<[f32; 4]> = (0..count)
            .map(|i| {
                [
                    setup.masses[i],
                    setup.gravity_start[i],
                    if setup.pinned[i] { 1.0 } else { 0.0 },
                    0.0,
                ]
            })
            .collect();
        let vertices = init("cloth vertices", bytemuck::cast_slice(&vertices), storage);
        let adjacency = init(
            "cloth adjacency",
            bytemuck::cast_slice(&setup.adjacency),
            storage,
        );
        let triangles = init(
            "cloth triangles",
            bytemuck::cast_slice(&setup.triangles),
            storage,
        );
        let hinges = init("cloth hinges", bytemuck::cast_slice(&setup.hinges), storage);
        let folds = setup
            .hinges
            .iter()
            .any(crate::fold::is_fold)
            .then(|| pipelines.fold_kernels(device));
        let springs = init(
            "cloth springs",
            bytemuck::cast_slice(&setup.springs),
            storage | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
        );
        // wgpu gives a new buffer zeroed.
        let changes = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("cloth energy changes"),
            size: (element_count(&setup) * 4).max(MIN_BUFFER_BYTES) as u64,
            usage: storage,
            mapped_at_creation: false,
        });
        let motion = init(
            "cloth motion",
            bytemuck::cast_slice(&motion_start(&setup)),
            storage | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
        );
        let marks = init(
            "cloth marks",
            bytemuck::cast_slice(&marks_start(&setup.positions)),
            storage | wgpu::BufferUsages::COPY_DST,
        );
        let contacts = init(
            "cloth contacts",
            bytemuck::cast_slice::<Contact, u8>(&setup.contacts),
            storage,
        );
        // The cloth's contacts with itself (ticket 46): written by the kernels.
        let collisions = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("cloth collisions"),
            size: collisions_size(&setup, collision.as_ref()).max(MIN_BUFFER_BYTES) as u64,
            usage: storage,
            mapped_at_creation: false,
        });
        let shape = init("cloth shape", bytemuck::cast_slice(&shape), storage);
        let body = pipelines.body_texture(device, setup.body.as_ref())?;
        let body_uniform = init(
            "cloth body",
            bytemuck::bytes_of(&BodyUniform::new(setup.body.as_deref(), &params)),
            wgpu::BufferUsages::UNIFORM,
        );
        let motion_read = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("cloth motion read"),
            size: MOTION_BYTES,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // The uniforms: the params at 0, the colour ranges after, one per stride.
        let stride = pipelines.range_stride as usize;
        let mut uniforms = vec![0u8; stride * (1 + setup.colors.len())];
        uniforms[..std::mem::size_of::<ParamsUniform>()].copy_from_slice(bytemuck::bytes_of(
            &ParamsUniform::new(&params, &setup, collision.as_ref()),
        ));
        let mut range_offsets = Vec::with_capacity(setup.colors.len());
        for (c, colour) in setup.colors.iter().enumerate() {
            let offset = stride * (1 + c);
            let range = RangeUniform {
                start: colour.start,
                count: colour.end - colour.start,
                pad: [0; 2],
            };
            uniforms[offset..offset + std::mem::size_of::<RangeUniform>()]
                .copy_from_slice(bytemuck::bytes_of(&range));
            range_offsets.push(offset as u32);
        }
        let uniforms = init("cloth uniforms", &uniforms, wgpu::BufferUsages::UNIFORM);
        let drag_buffer = init(
            "cloth drag",
            bytemuck::bytes_of(&DragUniform::new(None)),
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        );

        let resource = |binding: u32| -> wgpu::BindingResource<'_> {
            match binding {
                0 => wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &uniforms,
                    offset: 0,
                    size: wgpu::BufferSize::new(std::mem::size_of::<ParamsUniform>() as u64),
                }),
                1 => wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &uniforms,
                    offset: 0,
                    size: wgpu::BufferSize::new(std::mem::size_of::<RangeUniform>() as u64),
                }),
                2 => positions.as_entire_binding(),
                3 => slots.as_entire_binding(),
                4 => vertices.as_entire_binding(),
                5 => adjacency.as_entire_binding(),
                6 => triangles.as_entire_binding(),
                7 => hinges.as_entire_binding(),
                8 => normals.as_entire_binding(),
                10 => body_uniform.as_entire_binding(),
                11 => wgpu::BindingResource::TextureView(&body.view),
                12 => contacts.as_entire_binding(),
                13 => springs.as_entire_binding(),
                14 => changes.as_entire_binding(),
                COLLISIONS_BINDING => collisions.as_entire_binding(),
                SHAPE_BINDING => shape.as_entire_binding(),
                DRAG_BINDING => drag_buffer.as_entire_binding(),
                MARKS_BINDING => marks.as_entire_binding(),
                _ => motion.as_entire_binding(),
            }
        };
        let group = |kernel: &Kernel| {
            let entries: Vec<wgpu::BindGroupEntry<'_>> = kernel
                .bindings
                .iter()
                .map(|&binding| wgpu::BindGroupEntry {
                    binding,
                    resource: resource(binding),
                })
                .collect();
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("cloth"),
                layout: &kernel.layout,
                entries: &entries,
            })
        };
        let predict = group(&pipelines.predict);
        let solve = group(&pipelines.solve);
        let elements = group(&pipelines.elements);
        let update = group(&pipelines.update);
        let limit = group(&pipelines.limit);
        let sew = group(&pipelines.sew);
        let normals_group = group(&pipelines.normals);
        let motion_group = group(&pipelines.motion);
        let bounds_group = group(&pipelines.bounds);
        let pairs_group = group(&pipelines.pairs);
        let find_group = group(&pipelines.find);
        let snapshot_group = group(&pipelines.snapshot);
        let lay_group = group(&pipelines.lay);

        let drawn = (!setup.lifts.is_empty()).then(|| {
            let lift = pipelines.lift_pipeline(device);
            Drawn::new(device, lift, &positions, &setup)
        });

        let mut made = made.into_inner();
        made.extend([changes.clone(), collisions.clone(), motion_read.clone()]);
        made.extend(drawn.iter().flat_map(Drawn::buffers));
        Ok(Self {
            made,
            pipelines: pipelines.clone(),
            drawn,
            folds,
            index_count: draw.len() as u32,
            setup,
            params,
            positions,
            normals,
            indices,
            slots,
            springs,
            motion,
            motion_read,
            marks,
            body,
            predict,
            solve,
            elements,
            update,
            limit,
            sew,
            normals_group,
            motion_group,
            bounds_group,
            pairs_group,
            find_group,
            snapshot_group,
            lay_group,
            stage_frames,
            staged_until: stage_frames,
            find_staging: (stage_frames > 0).then(|| pipelines.staging_pipeline(device)),
            lays: collision.as_ref().map_or(0, Collision::lays),
            patches,
            range_offsets,
            frames: 0,
            reading: None,
            epoch: 0,
            busy: Arc::new(AtomicBool::new(false)),
            drag_buffer,
            drag: None,
        })
    }

    pub fn setup(&self) -> &ClothSetup {
        &self.setup
    }

    /// Frees the cloth's buffers at once (the finer cloth of a picture, v2 ticket 32). Only for a
    /// cloth that no view draws: the view's bind groups would point to them.
    pub fn destroy(self) {
        for buffer in &self.made {
            buffer.destroy();
        }
    }

    pub fn params(&self) -> &SimParams {
        &self.params
    }

    /// Frames simulated since the start or the last reset.
    pub fn frames(&self) -> u64 {
        self.frames
    }

    /// The positions (`vec4<f32>` per slot, w = 1): the vertex buffer to draw. For a cloth with
    /// [`ClothSetup::lifts`], where it is drawn; [`GpuCloth::read_positions`] stays the
    /// solver's.
    pub fn positions(&self) -> &wgpu::Buffer {
        self.drawn
            .as_ref()
            .map_or(&self.positions, |d| &d.positions)
    }

    /// The unit normals (`vec4<f32>` per slot, w = 0), made at the end of every [`step`].
    ///
    /// [`step`]: GpuCloth::step
    pub fn normals(&self) -> &wgpu::Buffer {
        &self.normals
    }

    /// The triangles' corners (u32 slots).
    pub fn indices(&self) -> &wgpu::Buffer {
        &self.indices
    }

    pub fn index_count(&self) -> u32 {
        self.index_count
    }

    /// True while the GPU has not finished the last [`GpuCloth::step`]. Step again only when it
    /// is false, so the queue never grows: on a slow GPU the cloth moves in slow motion.
    pub fn busy(&self) -> bool {
        self.busy.load(Ordering::Acquire)
    }

    /// Simulates `frames` frames (one submit), and every [`MOTION_EVERY`] frames starts a motion
    /// reading if none is in flight.
    pub fn step(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, frames: u32) {
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("cloth"),
        });
        self.encode(&mut encoder, frames);
        let measure = self.reading.is_none()
            && (self.frames / MOTION_EVERY) != ((self.frames - frames as u64) / MOTION_EVERY);
        if measure {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("cloth motion"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipelines.motion.pipeline);
            pass.set_bind_group(0, &self.motion_group, &[]);
            pass.dispatch_workgroups(1, 1, 1);
            drop(pass);
            encoder.copy_buffer_to_buffer(&self.motion, 0, &self.motion_read, 0, MOTION_BYTES);
        }
        self.busy.store(true, Ordering::Release);
        queue.submit([encoder.finish()]);
        let busy = self.busy.clone();
        queue.on_submitted_work_done(move || busy.store(false, Ordering::Release));
        if measure {
            self.reading = Some((
                // The buffer is the cloth's, for the next read.
                Readback {
                    own: false,
                    ..Readback::map(self.motion_read.clone())
                },
                self.frames,
                self.epoch,
            ));
        }
    }

    /// Records `frames` frames into `encoder` (one compute pass, then the normals).
    pub fn encode(&mut self, encoder: &mut wgpu::CommandEncoder, frames: u32) {
        self.body.upload(encoder);
        let pipelines = &self.pipelines;
        let count = self.setup.vertex_count() as u32;
        let groups = count.div_ceil(WORKGROUP);
        let springs = self.setup.springs.len() as u32;
        let elements = element_count(&self.setup) as u32;
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("cloth"),
            timestamp_writes: None,
        });
        let patches = self.patches;
        // Without the cloth's contacts, the kernels without their code (ticket 46).
        let [predict, solve, update] = if patches > 0 {
            [&pipelines.predict, &pipelines.solve, &pipelines.update]
        } else {
            [
                &pipelines.predict_alone,
                &pipelines.solve_alone,
                &pipelines.update_alone,
            ]
        };
        let (solve, element_energy) = match &self.folds {
            Some(f) if patches > 0 => (&f.solve, &f.elements),
            Some(f) => (&f.solve_alone, &f.elements),
            None => (solve, &pipelines.elements),
        };
        for k in 0..u64::from(frames) {
            let frame = self.frames + k;
            if patches > 0 {
                // The cloth's contacts with itself where the frame starts (ticket 46).
                pass.set_pipeline(&pipelines.bounds.pipeline);
                pass.set_bind_group(0, &self.bounds_group, &[]);
                pass.dispatch_workgroups(patches.div_ceil(WORKGROUP), 1, 1);
                pass.set_pipeline(&pipelines.pairs.pipeline);
                pass.set_bind_group(0, &self.pairs_group, &[]);
                pass.dispatch_workgroups(patches.div_ceil(WORKGROUP), 1, 1);
                let find = match &self.find_staging {
                    Some(staging) if frame < self.staged_until => staging,
                    _ => &pipelines.find.pipeline,
                };
                pass.set_pipeline(find);
                pass.set_bind_group(0, &self.find_group, &[]);
                pass.dispatch_workgroups(groups, 1, 1);
            }
            for _ in 0..self.params.substeps.max(1) {
                pass.set_pipeline(&predict.pipeline);
                pass.set_bind_group(0, &self.predict, &[]);
                pass.dispatch_workgroups(groups, 1, 1);
                for _ in 0..self.params.iterations {
                    if patches > 0 {
                        pass.set_pipeline(&pipelines.snapshot.pipeline);
                        pass.set_bind_group(0, &self.snapshot_group, &[]);
                        pass.dispatch_workgroups(groups, 1, 1);
                    }
                    pass.set_pipeline(&solve.pipeline);
                    for (colour, &offset) in self.setup.colors.iter().zip(&self.range_offsets) {
                        let n = colour.end - colour.start;
                        if n == 0 {
                            continue;
                        }
                        pass.set_bind_group(0, &self.solve, &[offset]);
                        pass.dispatch_workgroups(n.div_ceil(WORKGROUP), 1, 1);
                    }
                }
                if elements > 0 {
                    pass.set_pipeline(&element_energy.pipeline);
                    pass.set_bind_group(0, &self.elements, &[]);
                    pass.dispatch_workgroups(elements.div_ceil(WORKGROUP), 1, 1);
                }
                pass.set_pipeline(&update.pipeline);
                pass.set_bind_group(0, &self.update, &[]);
                pass.dispatch_workgroups(groups, 1, 1);
                pass.set_pipeline(&pipelines.limit.pipeline);
                pass.set_bind_group(0, &self.limit, &[]);
                pass.dispatch_workgroups(1, 1, 1);
                if springs > 0 {
                    pass.set_pipeline(&pipelines.sew.pipeline);
                    pass.set_bind_group(0, &self.sew, &[]);
                    pass.dispatch_workgroups(springs.div_ceil(WORKGROUP), 1, 1);
                }
            }
            // The staged drape: the upper layers are laid at the end of its last frame, one pass
            // for each layer (cpu.rs `lay`).
            if frame + 1 == self.staged_until {
                for _ in 0..self.lays {
                    pass.set_pipeline(&pipelines.snapshot.pipeline);
                    pass.set_bind_group(0, &self.snapshot_group, &[]);
                    pass.dispatch_workgroups(groups, 1, 1);
                    pass.set_pipeline(&pipelines.lay.pipeline);
                    pass.set_bind_group(0, &self.lay_group, &[]);
                    pass.dispatch_workgroups(groups, 1, 1);
                }
            }
        }
        let normals = self
            .folds
            .as_ref()
            .map_or(&pipelines.normals, |f| &f.normals);
        pass.set_pipeline(&normals.pipeline);
        pass.set_bind_group(0, &self.normals_group, &[]);
        pass.dispatch_workgroups(groups, 1, 1);
        if let Some(drawn) = &self.drawn {
            drawn.dispatch(&mut pass);
        }
        drop(pass);
        self.frames += frames as u64;
    }

    /// The motion reading that came back since the last call, if any (never waits).
    pub fn motion(&mut self) -> Option<Motion> {
        let (readback, frame, epoch) = self.reading.as_ref()?;
        let bytes = readback.take()?;
        let (frame, epoch) = (*frame, *epoch);
        self.reading = None;
        let bytes = bytes.ok()?;
        if epoch != self.epoch || bytes.len() < MOTION_BYTES as usize {
            return None;
        }
        let [[energy, mass, fastest, _], _, [near, wide, ..]]: [[f32; 4]; 3] =
            bytemuck::pod_read_unaligned(&bytes[..MOTION_BYTES as usize]);
        // Before the staged drape is laid the cloth is not at rest (cpu.rs `max_speed`,
        // `motion`).
        let staging = frame < self.staged_until;
        let max_speed = fastest.max(0.0).sqrt();
        let moved = [near.max(0.0).sqrt(), wide.max(0.0).sqrt()];
        Some(Motion {
            frame,
            rms_speed: if mass > 0.0 {
                (energy / mass).max(0.0).sqrt()
            } else {
                0.0
            },
            max_speed: if staging {
                max_speed.max(REST_MAX_SPEED)
            } else {
                max_speed
            },
            moved: if staging { [f32::MAX; 2] } else { moved },
        })
    }

    /// Pulls the held vertices toward their targets (tickets 17 and 34), or lets the cloth go
    /// (`None`), from the next [`step`](GpuCloth::step) on. The drag is made safe first
    /// ([`Drag::for_setup`]); returns the drag the solver uses. Only a uniform write (2 KB, when
    /// the drag changed): call it at each pointer move.
    pub fn set_drag(&mut self, queue: &wgpu::Queue, drag: Option<Drag>) -> Option<&Drag> {
        let drag = drag.and_then(|d| d.for_setup(&self.setup));
        if drag != self.drag {
            queue.write_buffer(
                &self.drag_buffer,
                0,
                bytemuck::bytes_of(&DragUniform::new(drag.as_ref())),
            );
            self.drag = drag;
        }
        self.drag.as_ref()
    }

    /// The drag that the solver uses now.
    pub fn drag(&self) -> Option<&Drag> {
        self.drag.as_ref()
    }

    /// Back to the first positions, at rest (and the normals of that shape). A drag stays.
    pub fn reset(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        self.set_state(device, queue, &ClothState::first(&self.setup));
        self.staged_until = self.stage_frames;
    }

    /// True until the upper layers are laid on their pieces (v2 ticket 47): the cloth is not at
    /// rest before that.
    pub fn staging(&self) -> bool {
        self.frames < self.staged_until
    }

    /// Starts from `state` (ticket 19: the cloth's state before a re-mesh, [`crate::carry_state`])
    /// instead of the first positions, and makes its normals. A state that does not fit the setup
    /// is ignored. The energy check starts again (ticket 42) and frames count from 0 (a reading
    /// from before is dropped); [`GpuCloth::reset`] still goes back to the first positions.
    pub fn set_state(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, state: &ClothState) {
        if !state.fits(&self.setup) {
            return;
        }
        queue.write_buffer(
            &self.positions,
            0,
            bytemuck::cast_slice(&vec4_positions(&state.positions)),
        );
        let slots: Vec<SlotState> = state
            .positions
            .iter()
            .zip(&state.velocities)
            .zip(&self.setup.pinned)
            .map(|((p, v), &pinned)| slot_state(*p, *v, pinned))
            .collect();
        queue.write_buffer(&self.slots, 0, bytemuck::cast_slice(&slots));
        if !state.springs.is_empty() {
            queue.write_buffer(&self.springs, 0, bytemuck::cast_slice(&state.springs));
        }
        queue.write_buffer(
            &self.motion,
            16,
            bytemuck::cast_slice(&motion_start(&self.setup)[1]),
        );
        queue.write_buffer(
            &self.marks,
            0,
            bytemuck::cast_slice(&marks_start(&state.positions)),
        );
        self.frames = 0;
        // A cloth that goes on from a drape has its layers where they are.
        self.staged_until = 0;
        self.epoch += 1;
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("cloth state"),
        });
        self.encode(&mut encoder, 0);
        queue.submit([encoder.finish()]);
    }

    /// Puts pinned slots at other places, from the next step on, and makes the normals again: the
    /// hanging part of a collar, laid on the garment (v2 ticket 21, [`crate::CollarLeaf`]). A slot
    /// that is not pinned stays.
    pub fn move_slots(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        moves: &[(u32, glam::Vec3)],
    ) {
        let mut moves: Vec<(u32, [f32; 4])> = moves
            .iter()
            .filter(|&&(slot, _)| self.setup.pinned.get(slot as usize) == Some(&true))
            .map(|&(slot, p)| (slot, [p.x, p.y, p.z, 1.0]))
            .collect();
        moves.sort_unstable_by_key(|&(slot, _)| slot);
        // One write for each run of slots side by side.
        for run in moves.chunk_by(|a, b| a.0 + 1 == b.0) {
            let at: Vec<[f32; 4]> = run.iter().map(|&(_, p)| p).collect();
            let offset = u64::from(run[0].0) * 16;
            queue.write_buffer(&self.positions, offset, bytemuck::cast_slice(&at));
        }
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("cloth moves"),
        });
        self.encode(&mut encoder, 0);
        queue.submit([encoder.finish()]);
    }

    /// Reads the cloth's state back (ticket 19): the positions, the slots (velocities) and the
    /// springs, in one copy and one map. [`GpuCloth::parse_state`] makes a [`ClothState`] of the
    /// bytes. Once per re-mesh, never in each frame.
    pub fn read_state(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> Readback {
        let [positions, slots, springs] = self.state_sizes();
        let size = (positions + slots + springs).max(16);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("cloth state read"),
            size,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("cloth state read"),
        });
        encoder.copy_buffer_to_buffer(&self.positions, 0, &buffer, 0, positions);
        encoder.copy_buffer_to_buffer(&self.slots, 0, &buffer, positions, slots);
        if springs > 0 {
            encoder.copy_buffer_to_buffer(&self.springs, 0, &buffer, positions + slots, springs);
        }
        queue.submit([encoder.finish()]);
        Readback::map(buffer)
    }

    /// The state in the bytes of [`GpuCloth::read_state`]; `None` if they are not this cloth's.
    pub fn parse_state(&self, bytes: &[u8]) -> Option<ClothState> {
        parse_state(&self.setup, bytes)
    }

    /// The bytes of the positions, the slots and the springs.
    fn state_sizes(&self) -> [u64; 3] {
        state_sizes(&self.setup)
    }

    /// Reads the positions back (`vec4<f32>` per slot): for tests, and once when the pointer
    /// goes down for a drag (ticket 17); never in each frame.
    pub fn read_positions(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> Readback {
        Readback::new(
            device,
            queue,
            &self.positions,
            (self.setup.vertex_count().max(1) * 16) as u64,
        )
    }

    /// Reads a few positions back, those of `slots` in their order (`vec4<f32>` each): 16 bytes
    /// a slot, so it can go with a frame (the handles on the garment, v2 ticket 08).
    pub fn read_slots(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        slots: &[u32],
    ) -> Readback {
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("cloth slots readback"),
        });
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("cloth slots readback"),
            size: (slots.len().max(1) * 16) as u64,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        for (i, &slot) in slots.iter().enumerate() {
            if (slot as usize) < self.setup.vertex_count() {
                encoder.copy_buffer_to_buffer(
                    &self.positions,
                    u64::from(slot) * 16,
                    &buffer,
                    i as u64 * 16,
                    16,
                );
            }
        }
        queue.submit([encoder.finish()]);
        Readback::map(buffer)
    }
}

/// The bytes of the `collisions` buffer of `setup` with its broad phase's data (ticket 46,
/// [`CollisionsLayout`]; 0 without the collision).
fn collisions_size(setup: &ClothSetup, collision: Option<&Collision>) -> usize {
    collision.map_or(0, |c| 16 * CollisionsLayout::new(setup, c).len as usize)
}

/// The elements of `setup` that `element_energy` measures (ticket 42): seam springs, triangles,
/// hinges.
fn element_count(setup: &ClothSetup) -> usize {
    setup.springs.len() + setup.triangles.len() + setup.hinges.len()
}

/// The motion buffer at the start: no reading, and the energy check (ticket 42) with no excess and
/// the slack of the setup's masses ([`energy_slack`]).
fn motion_start(setup: &ClothSetup) -> [[f32; 4]; 3] {
    [
        [0.0; 4],
        [0.0, energy_slack(&setup.masses), 0.0, 0.0],
        [0.0; 4],
    ]
}

/// The size of the motion buffer.
const MOTION_BYTES: u64 = std::mem::size_of::<[[f32; 4]; 3]>() as u64;

/// The two marks of each slot at `positions`.
fn marks_start(positions: &[glam::Vec3]) -> Vec<[f32; 4]> {
    let mut marks = vec4_positions(positions)
        .iter()
        .flat_map(|&p| [p, p])
        .collect::<Vec<_>>();
    // An empty buffer cannot be bound.
    marks.resize(marks.len().max(MIN_BUFFER_BYTES / 16), [0.0; 4]);
    marks
}

/// Positions as the solver's buffer has them (and [`GpuCloth::read_positions`] gives them):
/// `vec4<f32>` per slot, w = 1.
pub fn vec4_positions(positions: &[glam::Vec3]) -> Vec<[f32; 4]> {
    positions.iter().map(|p| [p.x, p.y, p.z, 1.0]).collect()
}

/// The positions in bytes of [`vec4_positions`] (a readback, `readClothPositions`).
pub fn vec3_positions(bytes: &[u8]) -> Vec<glam::Vec3> {
    bytemuck::pod_collect_to_vec::<u8, [f32; 4]>(bytes)
        .iter()
        .map(|p| glam::Vec3::new(p[0], p[1], p[2]))
        .collect()
}

/// The smallest buffer (one element of the largest struct, 48 bytes): an empty buffer cannot be
/// bound.
const MIN_BUFFER_BYTES: usize = 48;

/// The first slot states: at rest, pinned slots marked.
fn first_slots(setup: &ClothSetup) -> Vec<SlotState> {
    setup
        .positions
        .iter()
        .zip(&setup.pinned)
        .map(|(p, &pinned)| slot_state(*p, glam::Vec3::ZERO, pinned))
        .collect()
}

/// The state of a slot at `p` moving at `v` (the next `predict` makes the rest).
fn slot_state(p: glam::Vec3, v: glam::Vec3, pinned: bool) -> SlotState {
    SlotState {
        velocity: [v.x, v.y, v.z, 0.0],
        previous: [p.x, p.y, p.z, 0.0],
        inertia: [p.x, p.y, p.z, if pinned { -1.0 } else { 0.0 }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn module() -> naga::Module {
        naga::front::wgsl::parse_str(SHADER).expect("the WGSL parses")
    }

    #[test]
    fn the_shader_is_valid_wgsl() {
        let module = module();
        let info = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .expect("the WGSL is valid");
        // Each entry point uses exactly the bindings of its layout.
        for (name, bindings) in [
            ("predict", &PREDICT[..]),
            ("solve", &SOLVE[..]),
            ("element_energy", &ELEMENTS[..]),
            ("update", &UPDATE[..]),
            ("limit_energy", &LIMIT[..]),
            ("sew", &SEW[..]),
            ("vertex_normals", &NORMALS[..]),
            ("measure_motion", &MOTION[..]),
            ("patch_bounds", &PATCH_BOUNDS[..]),
            ("patch_pairs", &PATCH_PAIRS[..]),
            ("find_contacts", &FIND_CONTACTS[..]),
            ("snapshot", &SNAPSHOT[..]),
            ("lay_stage", &LAY_STAGE[..]),
        ] {
            let index = module
                .entry_points
                .iter()
                .position(|e| e.name == name)
                .unwrap_or_else(|| panic!("{name}"));
            let function = info.get_entry_point(index);
            let mut used: Vec<u32> = module
                .global_variables
                .iter()
                .filter(|(handle, _)| !function[*handle].is_empty())
                .filter_map(|(_, var)| var.binding.as_ref().map(|b| b.binding))
                .collect();
            used.sort_unstable();
            let mut expected = bindings.to_vec();
            expected.sort_unstable();
            assert_eq!(used, expected, "{name}");
            let storage = expected
                .iter()
                .filter(|&&b| {
                    matches!(
                        binding_type(b),
                        wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Storage { .. },
                            ..
                        }
                    )
                })
                .count() as u32;
            assert!(storage <= STORAGE_BUFFERS_PER_STAGE, "{name}");
            let uniform = expected
                .iter()
                .filter(|&&b| {
                    matches!(
                        binding_type(b),
                        wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            ..
                        }
                    )
                })
                .count() as u32;
            assert!(uniform <= UNIFORM_BUFFERS_PER_STAGE, "{name}");
            // Read-write in the shader exactly where the layout says so.
            for (_, var) in module.global_variables.iter() {
                let Some(binding) = &var.binding else {
                    continue;
                };
                if !expected.contains(&binding.binding) {
                    continue;
                }
                if let naga::AddressSpace::Storage { access } = var.space {
                    let writable = access.contains(naga::StorageAccess::STORE);
                    assert_eq!(
                        binding_type(binding.binding),
                        wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Storage {
                                read_only: !writable
                            },
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        "binding {}",
                        binding.binding
                    );
                }
            }
        }
    }

    #[test]
    fn the_kernels_without_the_cloths_contacts_are_valid() {
        let module = module();
        let info = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .expect("the WGSL is valid");
        let mut constants = naga::back::PipelineConstants::default();
        constants.insert("COLLIDE".to_owned(), 0.0);
        for entry in ["predict", "solve", "update"] {
            naga::back::pipeline_constants::process_overrides(
                &module,
                &info,
                Some((naga::ShaderStage::Compute, entry)),
                &constants,
            )
            .unwrap_or_else(|e| panic!("{entry}: {e}"));
        }
        // With the folds (v2 ticket 23).
        constants.insert("FOLDS".to_owned(), 1.0);
        for entry in ["solve", "element_energy", "vertex_normals"] {
            naga::back::pipeline_constants::process_overrides(
                &module,
                &info,
                Some((naga::ShaderStage::Compute, entry)),
                &constants,
            )
            .unwrap_or_else(|e| panic!("{entry}: {e}"));
        }
    }

    #[test]
    fn the_buffer_layouts_match_the_shader() {
        let module = module();
        let mut layouter = naga::proc::Layouter::default();
        layouter.update(module.to_ctx()).unwrap();
        let size_of = |name: &str| {
            let (handle, _) = module
                .types
                .iter()
                .find(|(_, ty)| ty.name.as_deref() == Some(name))
                .unwrap_or_else(|| panic!("{name}"));
            layouter[handle].size as usize
        };
        assert_eq!(size_of("Params"), std::mem::size_of::<ParamsUniform>());
        assert_eq!(size_of("Range"), std::mem::size_of::<RangeUniform>());
        assert_eq!(size_of("Slot"), std::mem::size_of::<SlotState>());
        assert_eq!(size_of("Triangle"), std::mem::size_of::<crate::Triangle>());
        assert_eq!(size_of("Hinge"), std::mem::size_of::<crate::Hinge>());
        assert_eq!(size_of("Drag"), std::mem::size_of::<DragUniform>());
        assert_eq!(
            size_of("DragPoint"),
            std::mem::size_of::<DragPointUniform>()
        );
        assert_eq!(size_of("Body"), std::mem::size_of::<BodyUniform>());
        assert_eq!(size_of("Contact"), std::mem::size_of::<Contact>());
        assert_eq!(size_of("Spring"), std::mem::size_of::<Spring>());
    }

    #[test]
    fn the_shader_constants_are_the_cpu_ones() {
        let module = module();
        let value = |name: &str| {
            let (_, constant) = module
                .constants
                .iter()
                .find(|(_, c)| c.name.as_deref() == Some(name))
                .unwrap_or_else(|| panic!("{name}"));
            match module.global_expressions[constant.init] {
                naga::Expression::Literal(naga::Literal::F32(v)) => v as f64,
                naga::Expression::Literal(naga::Literal::U32(v)) => v as f64,
                ref other => panic!("{name}: {other:?}"),
            }
        };
        assert_eq!(value("FOLD_CAP"), crate::energy::FOLD_CAP as f64);
        assert_eq!(value("AREA_FLOOR"), crate::energy::AREA_FLOOR as f64);
        assert_eq!(value("ENERGY_SHARE"), crate::energy::ENERGY_SHARE as f64);
        assert_eq!(value("MOTION_WORKGROUP"), MOTION_WORKGROUP as f64);
        assert_eq!(value("STILL_NEAR"), crate::STILL_REACH[0] as f64);
        assert_eq!(value("STILL_WIDE"), crate::STILL_REACH[1] as f64);
        assert_eq!(value("FOLD_REACH"), crate::fold::REACH as f64);
        assert_eq!(value("FOLD_SLIDE"), crate::fold::SLIDE as f64);
        assert_eq!(
            value("FOLD_SLIDE_BETWEEN"),
            crate::fold::SLIDE_BETWEEN as f64
        );
        assert_eq!(value("FOLD_AREA_BETWEEN"), crate::fold::AREA_BETWEEN as f64);
        assert_eq!(value("FOLD_BETWEEN"), crate::fold::BETWEEN as f64);
        assert_eq!(value("FOLD_HOLD"), crate::fold::HOLD as f64);
        assert_eq!(value("FOLD_HOLD_REACH"), crate::fold::HOLD_REACH as f64);
        assert_eq!(value("MAX_DRAG_POINTS"), MAX_POINTS as f64);
        // The cloth's contacts with itself (ticket 46).
        use crate::collide;
        assert_eq!(value("MAX_CONTACTS"), collide::MAX_CONTACTS as f64);
        assert_eq!(value("LIST"), collide::LIST as f64);
        assert_eq!(value("MAX_CANDIDATES"), collide::MAX_CANDIDATES as f64);
        assert_eq!(value("CANDIDATES"), collide::CANDIDATES as f64);
        assert_eq!(value("BOUNDS"), collide::BOUNDS as f64);
        assert_eq!(value("REACH"), collide::REACH as f64);
        assert_eq!(value("REST_SLACK"), collide::REST_SLACK as f64);
        assert_eq!(value("SEAM_SLACK"), collide::SEAM_SLACK as f64);
        assert_eq!(value("NEAR_SEAMS"), collide::NEAR_SEAMS as f64);
        assert_eq!(value("NO_SEAM"), collide::NO_SEAM as f64);
        assert_eq!(value("EDGE_SHARE"), collide::EDGE_SHARE as f64);
        assert_eq!(value("ON_BODY"), collide::ON_BODY as f64);
        assert_eq!(value("PARALLEL"), collide::PARALLEL as f64);
        assert_eq!(value("EDGE_END"), collide::EDGE_END as f64);
        assert_eq!(value("TINY"), collide::TINY as f64);
        assert_eq!(value("CORNER_BITS"), collide::CORNER_BITS as f64);
        assert_eq!(value("RING"), collide::RING as f64);
    }

    #[test]
    fn the_default_limits_are_enough() {
        assert_eq!(check_limits(&wgpu::Limits::default()), Ok(()));
        let small = wgpu::Limits {
            max_storage_buffers_per_shader_stage: 4,
            ..wgpu::Limits::default()
        };
        assert!(
            check_limits(&small)
                .unwrap_err()
                .to_string()
                .contains("storage buffers")
        );
    }

    #[test]
    fn the_params_are_the_cpu_steps_numbers() {
        let params = SimParams::INTERACTIVE;
        let setup = ClothSetup {
            positions: vec![glam::Vec3::ZERO; 7],
            springs: vec![bytemuck::Zeroable::zeroed(); 3],
            triangles: vec![bytemuck::Zeroable::zeroed(); 5],
            hinges: vec![bytemuck::Zeroable::zeroed(); 4],
            ..ClothSetup::default()
        };
        let uniform = ParamsUniform::new(&params, &setup, None);
        let h = params.step();
        assert_eq!(uniform.gravity[3], h);
        assert_eq!(uniform.gravity[1], -9.81 * (h * h));
        assert_eq!(uniform.count, 7);
        assert_eq!(uniform.keep_h, (1.0 - params.air_damping * h) * h);
        assert_eq!(uniform.springs, 3);
        assert_eq!((uniform.triangles, uniform.hinges), (5, 4));
        // An open seam's stiffness doubles in SEAM_DOUBLING seconds while it closes slower than
        // SEAM_SPEED.
        let steps = crate::sew::SEAM_DOUBLING / h;
        assert!((uniform.seam[0].powf(steps) - 2.0).abs() < 1e-4);
        assert_eq!(uniform.seam[1], crate::sew::SEAM_CLOSED);
        assert_eq!(uniform.seam[2], crate::sew::SEAM_SPEED * h);
        // The seams' damper (ticket 31): a gap closes at SEAM_TOP_SPEED at most.
        assert_eq!(uniform.seam[3], 1.0 / (crate::sew::SEAM_TOP_SPEED * h));
    }

    fn reading(frame: u64, speed: f32, moved: f32) -> Motion {
        Motion {
            frame,
            rms_speed: speed,
            max_speed: speed,
            moved: [moved; 2],
        }
    }

    #[test]
    fn rest_is_half_a_second_within_4_mm_whatever_the_speed() {
        let mut watch = RestWatch::default();
        let dt = 1.0 / 60.0;
        // Fast (a tremble), and near the mark.
        assert!(!watch.observe(&reading(6, 0.1, 0.02), dt));
        assert!(!watch.observe(&reading(12, 0.1, 0.001), dt));
        assert!(!watch.observe(&reading(30, 0.1, 0.0039), dt));
        assert!(watch.observe(&reading(36, 0.1, 0.0039), dt));
        // Gone 4 mm: the wait starts again.
        assert!(!watch.observe(&reading(42, 0.1, 0.004), dt));
        assert!(!watch.observe(&reading(66, 0.1, 0.001), dt));
        assert!(watch.observe(&reading(72, 0.1, 0.001), dt));
    }

    #[test]
    fn calm_readings_do_not_stop_a_cloth_that_slides() {
        let mut watch = RestWatch::default();
        let dt = 1.0 / 60.0;
        // Calm, but 6 mm from the near mark at each reading: not the wide one's 12 mm.
        for frame in (6..66).step_by(6) {
            assert!(!watch.observe(&reading(frame, 0.001, 0.006), dt), "{frame}");
        }
        assert!(watch.observe(&reading(66, 0.001, 0.006), dt));
        // Calm, but 12 mm: never.
        watch.clear();
        for frame in (6..600).step_by(6) {
            assert!(!watch.observe(&reading(frame, 0.001, 0.012), dt), "{frame}");
        }
    }
}
