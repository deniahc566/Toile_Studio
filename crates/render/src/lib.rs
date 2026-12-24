//! Draws Toile engine data with wgpu: WebGPU, or WebGL2 through wgpu's GL backend (ticket 40). It
//! takes engine data (piece outlines), UI state (the selection, the outline that the user draws
//! now) and a [`View`], and records draw calls in a render pass that the caller owns. The caller
//! (toile-web) owns the GPU device and the surfaces; this crate has no web code.
//!
//! - [`view`]: the 2D view math (mm, CSS px, device px; zoom, pan, fit). Pure.
//! - [`grid`], [`strokes`], [`palette`]: what the 2D view draws, as plain data. Pure.
//! - [`pattern`]: the wgpu pipelines of the 2D pattern view.
//! - [`camera`]: the 3D orbit camera (metres, y up). Pure.
//! - [`viewport`]: the wgpu pipelines of the 3D viewport (ground, lit meshes).
//! - [`person`]: the person that the viewport draws in place of the mannequin (v2 ticket 22).
//! - [`cpu_mesh`]: a 3D mesh whose vertices come from the CPU (`queue.write_buffer`; ticket 40).
//! - [`fit_map`]: the cloth's fit map (ticket 33): the fit levels, the strain kernel.
//! - [`look`]: the look of a fabric, its print and logos (v2 ticket 11). Pure.
//! - [`still`]: images of the 3D view for mockups and videos (v2 ticket 10).
//! - [`texture`]: image textures with CPU mip levels (v2 ticket 11).
//! - [`trim`]: buttons and zippers on the cloth (v2 ticket 17). Pure.

pub mod camera;
pub mod cpu_mesh;
pub mod fit_map;
pub mod grid;
pub mod look;
pub mod palette;
pub mod pattern;
pub mod person;
pub mod still;
pub mod strokes;
pub mod texture;
pub mod trim;
mod trim_draw;
pub mod view;
pub mod viewport;

pub use cpu_mesh::CpuMesh;
pub use fit_map::{FIT_SCALE, FitClothData, FitLevel, FitScale, FitTriangle, StrainCloth};
pub use look::{FabricLook, Surface, TextureMap, Weave, logo_map, print_map};
pub use palette::{Palette, SEAM_BANDS, SEAM_MARKS, StrokeStyle};
pub use pattern::{Layer, LayerKey, PatternRenderer};
pub use person::{PersonMaterial, PersonSurface, PersonVertex, Pixels};
pub use still::{Still, framing, still_pixels};
pub use strokes::Strokes;
pub use toile_tokens::Theme;
pub use trim_draw::{TrimBatch, TrimSource};
pub use view::View;
pub use viewport::{
    ClothPart, MeshBuffers, MeshData, PieceMesh, ViewportPalette, ViewportRenderer, ViewportTarget,
    fabric_color,
};
