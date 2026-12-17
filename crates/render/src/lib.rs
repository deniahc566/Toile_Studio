//! Draws Toile engine data with wgpu. It takes engine data (piece outlines), UI state (the
//! selection, the outline that the user draws now) and a [`View`], and records draw calls in a
//! render pass that the caller owns. The caller (toile-web) owns the
//! GPU device and the surfaces; this crate has no web code.
//!
//! - [`view`]: the 2D view math (mm, CSS px, device px; zoom, pan, fit). Pure.
//! - [`grid`], [`strokes`], [`palette`]: what the 2D view draws, as plain data. Pure.
//! - [`pattern`]: the wgpu pipelines of the 2D pattern view.
//! - [`camera`]: the 3D orbit camera (metres, y up). Pure.
//! - [`viewport`]: the wgpu pipelines of the 3D viewport (ground, lit meshes).
//! - [`fit_map`]: the cloth's fit map (ticket 33): the fit levels, the strain kernel.

pub mod camera;
pub mod fit_map;
pub mod grid;
pub mod palette;
pub mod pattern;
pub mod strokes;
pub mod view;
pub mod viewport;

pub use fit_map::{FIT_SCALE, FitClothData, FitLevel, FitScale, FitTriangle, StrainCloth};
pub use palette::{Palette, SEAM_BANDS, SEAM_MARKS, StrokeStyle};
pub use pattern::{Layer, LayerKey, PatternRenderer};
pub use strokes::Strokes;
pub use toile_tokens::Theme;
pub use view::View;
pub use viewport::{
    ClothPart, MeshBuffers, MeshData, PieceMesh, ViewportPalette, ViewportRenderer, fabric_color,
};
