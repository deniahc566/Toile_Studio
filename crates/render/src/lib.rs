//! Draws Toile engine data with wgpu. It takes engine data (piece outlines), UI state (the
//! selection, the outline that the user draws now) and a [`View`], and records draw calls in a
//! render pass that the caller owns. The caller (toile-web) owns the
//! GPU device and the surfaces; this crate has no web code.
//!
//! - [`view`]: the 2D view math (mm, CSS px, device px; zoom, pan, fit). Pure.
//! - [`grid`], [`strokes`], [`palette`]: what the 2D view draws, as plain data. Pure.
//! - [`pattern`]: the wgpu pipelines of the 2D pattern view.

pub mod grid;
pub mod palette;
pub mod pattern;
pub mod strokes;
pub mod view;

pub use palette::{Palette, StrokeStyle};
pub use pattern::{Layer, LayerKey, PatternRenderer};
pub use strokes::Strokes;
pub use toile_tokens::Theme;
pub use view::View;
