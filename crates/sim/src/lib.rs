//! Toile sim: the cloth solver (tickets 13, 15, 16, 17 and 19).
//!
//! Vertex Block Descent (VBD, Chen et al. 2024): implicit Euler, minimised vertex by vertex with a
//! 3 × 3 Newton step, Gauss–Seidel over a graph colouring. Each vertex gathers the forces of its
//! own elements (no scatter, no float atomics), so the GPU runs one dispatch per colour.
//!
//! - [`Fabric`]: the material in physical units (N/m, N·m, g/m², mm).
//! - [`ClothSetup`]: the system built from the pieces' meshes (pure; shared by both solvers):
//!   slots by colour, elements, adjacency, masses, pins. [`ClothPiece::placed`] starts a piece
//!   where the arrangement (ticket 14) put it; [`place`] has its pins and the avatar-free first
//!   position of the native tests.
//! - [`Body`]: the avatar's signed distance field on a 1 cm grid (f16) and the floor, that the
//!   cloth collides with (ticket 15); [`Contact`] per slot (contact distance from the fabric's
//!   thickness, friction, stiffness).
//! - [`sew`]: the seams (ticket 16). [`cloth_seams`] finds the seams between the pieces of the
//!   cloth, [`ClothSetup::sewn`] makes a zero-length [`Spring`] per sewn pair of vertices whose
//!   stiffness rises until the edges meet, and [`unpin_sewn`] takes the pins off sewn pieces.
//! - [`CpuSolver`]: the reference (native tests, and the browser's GPU vs CPU check).
//! - [`gpu::GpuCloth`]: the WGSL compute pipelines (`solver.wgsl`) on a wgpu device; the viewport
//!   draws its position and normal buffers without a copy.
//! - [`collar`]: the hanging part of a collar, laid on the draped garment by geometry (v2 ticket
//!   21): [`CollarLeaf`].
//! - [`Drag`]: the springs that pull a small patch of the cloth toward the pointer (tickets 17
//!   and 34), in both solvers; [`drag::pick`] finds the cloth under a ray, [`drag::Grip`] the
//!   patch around it.
//! - [`lab`]: the test pieces of the fabric lab (ticket 25), for the native lab tests and the
//!   browser's GPU check of the cantilever (ticket 18).
//! - [`remesh`]: the pattern is edited while the cloth simulates (ticket 19): [`carry_state`]
//!   moves the [`ClothState`] (positions, velocities, seams) to the new meshes.
//! - [`strain`]: the strain of the cloth for the fit map (ticket 33): the CPU reference of the
//!   GPU kernel in `toile-render`.
//! - [`collide`]: the cloth collides with itself and with its other pieces, and the pieces have
//!   layers (ticket 46): vertex–triangle and edge–edge contacts, the broad phase by patches.
//! - [`under`]: a garment worn over another one (v2 ticket 34): the inner one is held still and
//!   added to the body's field.
//!
//! Units: metres, kilograms, seconds; y up (the 3D view's world).

pub mod body;
pub mod collar;
pub mod collide;
pub mod color;
mod cpu;
pub mod drag;
mod drawn;
pub mod energy;
mod fabric;
pub mod fold;
pub mod gpu;
pub mod lab;
pub mod lie;
mod params;
mod piece_folds;
pub mod place;
pub mod remesh;
mod setup;
pub mod sew;
pub mod stage;
mod stiffen;
pub mod strain;
pub mod under;

pub use body::Body;
pub use collar::CollarLeaf;
pub use cpu::CpuSolver;
pub use drag::Drag;
pub use fabric::Fabric;
pub use lie::lay;
pub use params::{
    Marks, REST_MAX_SPEED, REST_RMS_SPEED, REST_TIME, STILL_REACH, STILL_TIME, SimParams, is_calm,
};
pub use piece_folds::add_piece_folds;
pub use remesh::{Carried, ClothState, Moved, carry_state, opens_seams};
pub use setup::{
    BEND_RATIO, ClothPiece, ClothSetup, Contact, CreaseNormals, Hinge, KIND_HINGE, KIND_SPRING,
    KIND_TRIANGLE, MAX_ELEMENTS, PieceSlots, SeamSide, Spring, Triangle, entry, mirrored_grain,
    pack_normal, split_entry,
};
pub use sew::{ClothSeam, SewnSide, cloth_seams, unpin_sewn};
pub use stiffen::interfacing;
