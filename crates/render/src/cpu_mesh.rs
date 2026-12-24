//! A mesh whose vertices come from the CPU (ticket 40): `queue.write_buffer` writes its positions
//! and normals into `VERTEX | COPY_DST | COPY_SRC` buffers in the 3D view's vertex layout (`vec4<f32>` per
//! vertex, 16-byte stride), on WebGPU and on WebGL2 alike.
//!
//! This is the one path for CPU positions into the 3D view: the placed pieces (ticket 14,
//! `toile_engine::placed_positions`) use it now, and without WebGPU the CPU solver's cloth (ticket
//! 41) writes its positions and normals here each frame ([`CpuMesh::set_vertices`]) and gives the
//! renderer [`CpuMesh::buffers`] as its cloth. The GPU solver's cloth (WebGPU) draws its own
//! storage buffers instead (`MeshBuffers` from `toile_sim::gpu::GpuCloth`).

use crate::viewport::MeshBuffers;

/// Vertex and index buffers that grow when a larger mesh is written. Empty buffers cannot be
/// bound, so each has room for one element at least.
#[derive(Debug)]
pub struct CpuMesh {
    label: String,
    positions: wgpu::Buffer,
    normals: wgpu::Buffer,
    indices: wgpu::Buffer,
    vertex_count: u32,
    index_count: u32,
    /// The `vec4` copy of the last positions or normals written (kept to save allocations).
    scratch: Vec<[f32; 4]>,
}

const VEC4: u64 = 16;
const INDEX: u64 = 4;

impl CpuMesh {
    /// Buffers with room for `vertices` vertices and `indices` indices (one at least).
    pub fn new(device: &wgpu::Device, label: &str, vertices: usize, indices: usize) -> Self {
        Self {
            label: label.to_owned(),
            positions: vertex_buffer(device, label, vertices),
            normals: vertex_buffer(device, label, vertices),
            indices: index_buffer(device, label, indices),
            vertex_count: 0,
            index_count: 0,
            scratch: Vec::new(),
        }
    }

    /// Writes a whole mesh (positions in metres, unit normals, three indices per triangle). The
    /// buffers grow if the mesh is larger than they are; then [`Self::buffers`] gives new ones.
    pub fn write(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        positions: &[[f32; 3]],
        normals: &[[f32; 3]],
        indices: &[u32],
    ) {
        if positions.len() as u64 * VEC4 > self.positions.size() {
            self.positions = vertex_buffer(device, &self.label, positions.len());
            self.normals = vertex_buffer(device, &self.label, positions.len());
        }
        if indices.len() as u64 * INDEX > self.indices.size() {
            self.indices = index_buffer(device, &self.label, indices.len());
        }
        if !indices.is_empty() {
            queue.write_buffer(&self.indices, 0, bytemuck::cast_slice(indices));
        }
        self.index_count = indices.len() as u32;
        self.set_vertices(queue, positions, normals);
    }

    /// Writes new positions and normals for the same vertices (the triangles do not change): a
    /// cloth's frame. The buffers must have room for them ([`Self::write`] first).
    ///
    /// # Panics
    /// If there are more vertices than the buffers hold, or not one normal per position.
    pub fn set_vertices(
        &mut self,
        queue: &wgpu::Queue,
        positions: &[[f32; 3]],
        normals: &[[f32; 3]],
    ) {
        self.set_vertices_with(queue, positions, normals, &[]);
    }

    /// As [`Self::set_vertices`], with the normal of each vertex of `replaced` in place of its
    /// own, `w` too: a second normal at a cloth's fold line (`viewport.wgsl` `second_side`).
    pub fn set_vertices_with(
        &mut self,
        queue: &wgpu::Queue,
        positions: &[[f32; 3]],
        normals: &[[f32; 3]],
        replaced: &[(u32, [f32; 4])],
    ) {
        assert_eq!(positions.len(), normals.len(), "one normal per position");
        assert!(
            positions.len() as u64 * VEC4 <= self.positions.size(),
            "the mesh has room for {} vertices, not {}",
            self.positions.size() / VEC4,
            positions.len()
        );
        self.vertex_count = positions.len() as u32;
        if positions.is_empty() {
            return;
        }
        for (buffer, values, w, replaced) in [
            (&self.positions, positions, 1.0, &[][..]),
            (&self.normals, normals, 0.0, replaced),
        ] {
            self.scratch.clear();
            self.scratch
                .extend(values.iter().map(|&[x, y, z]| [x, y, z, w]));
            for &(vertex, value) in replaced {
                self.scratch[vertex as usize] = value;
            }
            queue.write_buffer(buffer, 0, bytemuck::cast_slice(&self.scratch));
        }
    }

    /// The number of vertices of the last write.
    pub fn vertex_count(&self) -> u32 {
        self.vertex_count
    }

    /// The number of indices of the last write (three per triangle).
    pub fn index_count(&self) -> u32 {
        self.index_count
    }

    /// The buffers as the renderer draws them (handles to the same GPU buffers: a later
    /// [`Self::set_vertices`] changes what they draw).
    pub fn buffers(&self) -> MeshBuffers {
        MeshBuffers {
            positions: self.positions.clone(),
            normals: self.normals.clone(),
            indices: self.indices.clone(),
            index_count: self.index_count,
        }
    }
}

fn vertex_buffer(device: &wgpu::Device, label: &str, count: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: count.max(1) as u64 * VEC4,
        // COPY_SRC: the anchors of the trims (v2 ticket 17) are copied from the positions.
        usage: wgpu::BufferUsages::VERTEX
            | wgpu::BufferUsages::COPY_DST
            | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    })
}

fn index_buffer(device: &wgpu::Device, label: &str, count: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: count.max(1) as u64 * INDEX,
        usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
