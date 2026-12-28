//! The cloth as the solvers read it ([`ClothSetup`]): one system for all the pieces, built once
//! from their meshes (pure Rust, shared by the CPU reference and the GPU solver, so both run the
//! same elements in the same order).
//!
//! - **Slots.** The vertices of all pieces, renumbered by colour: the vertices of colour `c` are
//!   the slots `colors[c]`, a contiguous range, so one GPU dispatch updates `colors[c]` and the
//!   threads read their own vertex at `start + thread`. [`PieceSlots::slots`] maps a mesh vertex
//!   of a piece to its slot (ticket 19 moves the state of a re-meshed piece through it).
//! - **Elements.** [`Triangle`]s (anisotropic membrane), [`Hinge`]s (bending) and [`Spring`]s
//!   (seams, ticket 16: [`ClothSetup::sewn`]), in the layout of the GPU storage buffers
//!   (`#[repr(C)]`, 16-byte aligned). The colouring takes all three, so the two ends of a seam
//!   spring never move in the same dispatch.
//! - **Adjacency.** For each slot, the elements it is in (gather, never scatter): `adjacency[s]
//!   .. adjacency[s + 1]` is the range of its entries in the same array; an entry is
//!   [`entry`]`(kind, corner, element)`. Triangles first, then hinges, then springs, in element
//!   order: the CPU and the GPU sum the forces in the same order.
//! - **Body** (ticket 15): [`ClothSetup::with_body`] adds the avatar ([`Body`]); each slot has
//!   its [`Contact`] numbers (from its piece's fabric) for the contact term.
//! - **Collision** (ticket 46): [`ClothSetup::collide`], whether the cloth collides with itself
//!   ([`crate::collide`]; the solvers make the broad phase's data); each piece has its layer
//!   ([`PieceSlots::layer`]).

use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use glam::{DMat2, DVec2, Quat, Vec2, Vec3};
use toile_engine::geometry::Point;
use toile_engine::{Added, ElasticBand, Engine, Mirror, Piece, PieceId, placed_positions};
use toile_mesher::Mesh;

use crate::body::{Body, CONTACT_STIFFNESS, SKIN_OFFSET};
use crate::collide::CLOTH_GAP;
use crate::color::color_vertices;
use crate::energy::green_lock;
use crate::energy::spring_gap;
use crate::fabric::Fabric;
use crate::fold::{self, Folds, LayerContact};
use crate::place::top_corners;
use crate::remesh::ClothState;
use crate::sew::{
    ClothSeam, SEAM_START, SEAM_STIFFNESS, SewnSide, closed_positions, measure, pair_sides,
    seam_stiffness,
};

/// Without the cloth collision, how much farther from the body a vertex rests for each layer of
/// its piece, metres (v2 ticket 07): the gap that two layers of cloth keep when they collide.
pub const LAYER_LIFT: f32 = CLOTH_GAP;

/// The grid cell of [`ClothSetup::separate_layers`], metres: a vertex looks for the triangles of
/// the lower layers within about this distance.
const LAYER_CELL: f32 = 0.06;

/// Adjacency entry kinds (the top two bits of an entry).
pub const KIND_TRIANGLE: u32 = 0;
pub const KIND_HINGE: u32 = 1;
/// A seam spring (ticket 16).
pub const KIND_SPRING: u32 = 2;
const KIND_SHIFT: u32 = 30;
const CORNER_SHIFT: u32 = 28;
/// The largest element index an adjacency entry can hold.
pub const MAX_ELEMENTS: u32 = (1 << CORNER_SHIFT) - 1;

/// An adjacency entry: the element kind, the vertex's corner in it, the element index.
pub const fn entry(kind: u32, corner: u32, element: u32) -> u32 {
    (kind << KIND_SHIFT) | (corner << CORNER_SHIFT) | element
}

/// The kind, the corner and the element of an adjacency entry.
pub const fn split_entry(entry: u32) -> (u32, u32, u32) {
    (
        entry >> KIND_SHIFT,
        (entry >> CORNER_SHIFT) & 3,
        entry & MAX_ELEMENTS,
    )
}

/// One membrane triangle (48 bytes, the GPU layout).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Triangle {
    /// The slots of its corners (counterclockwise seen from the right side of the fabric); in the
    /// fourth, bit `k` is set if corner `k` is on a fold line and the triangle is on the second of
    /// that line's sides (v2 ticket 23; a drawing gives each side its own normal). Else 0.
    pub v: [u32; 4],
    /// The inverse of the rest shape `[u1 − u0, u2 − u0]` in the warp/weft frame (metres), row
    /// by row: `[a, b, c, d]`. The deformation gradient's warp column is `(x1 − x0) a + (x2 − x0) c`,
    /// its weft column `(x1 − x0) b + (x2 − x0) d`.
    pub dm_inv: [f32; 4],
    /// Rest area × stiffness: warp, weft, shear (N·m); the fourth is the Green strain past which
    /// the cloth gets stiffer (v2 ticket 37, `energy.rs` `green_lock`; 0: never).
    pub stiffness: [f32; 4],
}

/// One record of four vertices (32 bytes, the GPU layout). Three kinds: a **bending hinge**,
/// a **crease** and a **layer contact** (v2 ticket 23; `w[3] < 0`, their `v` and `w` in
/// [`crate::fold`]).
///
/// A bending hinge is the two triangles on an inner edge (ticket 32). With the
/// cotangent weights `w_j` of Bergou et al. 2006 (scaled by `√(k / (A0 + A1))`, flat rest shape),
/// `s = Σ w_j x_j` measures the fold: for two triangles folded by θ without stretching,
/// `|s| = S sin(θ / 2)` with `S = 2 |e| √(k / (A0 + A1))`, whatever their shape. The energy is
/// `½ S² tan²(θ / 2)` through `q = |s|² / S²` ([`crate::energy::hinge_energy`]): the energy of a
/// discrete shell with `2 tan(θ / 2)` for the angle, `½ k |e|² / (A0 + A1) (2 tan(θ / 2))²`, which
/// is the plate energy on a smooth bend and grows without bound as a fold closes. The quadratic
/// model before (`½ |s|²`, sin²(θ / 2)) made a fold over few edges too cheap: at the default 20 mm
/// mesh edge the light fabrics draped far too much.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Hinge {
    /// The two vertices of the edge, then the two opposite vertices.
    pub v: [u32; 4],
    /// Of a bending hinge: the weights of the first three corners, √(N·m)/m (the fourth is minus
    /// their sum, [`crate::energy::hinge_weight`]), then `1 / S²` (1/J; 0 for a hinge without
    /// stiffness).
    pub w: [f32; 4],
}

/// One seam spring (48 bytes, the GPU layout; ticket 16): it pulls a vertex of one side of a seam
/// to its place on the other side, the point at the same fraction of that side's length: a
/// vertex (the meshes of the two sides have matching vertices), or a place between two vertices
/// (if they do not match). Its energy is `½ k |g|²` with the gap `g = Σ w_j x_j`; the gradient
/// for corner `c` is `k w_c g`, the Hessian `k w_c² I` (constant). `k` starts soft and rises
/// while the gap is open and closes slowly ([`crate::energy::sew_stiffness`], after each step),
/// and a damper on the gap keeps the pair from closing faster than
/// [`crate::sew::SEAM_TOP_SPEED`] ([`crate::energy::spring_force`]): the seam pulls the pieces
/// together at a moderate speed, and is as stiff as it needs to be to stay closed.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Spring {
    /// The slots: the vertex of one side, then one or two vertices of the other side; the fourth
    /// is the number of corners (2 or 3). With 2 corners the third slot is the second again, with
    /// weight 0.
    pub v: [u32; 4],
    /// The weights: 1, then −(1 − t) and −t for a place at `t` between the two vertices; the
    /// fourth is 0.
    pub w: [f32; 4],
    /// x: the stiffness now (N/m), y: the full stiffness (N/m), z: the gap after the last step (m;
    /// 0 at the start), w: 0. x and z are state ([`crate::energy::sew_stiffness`]).
    pub stiffness: [f32; 4],
}

impl Spring {
    /// The number of corners (2 or 3).
    pub fn corners(&self) -> usize {
        self.v[3].clamp(2, 3) as usize
    }

    /// Its slots.
    pub fn slots(&self) -> &[u32] {
        &self.v[..self.corners()]
    }
}

/// One side of a seam in the cloth (ticket 46: two points near the same place of a seam do not
/// collide, [`crate::collide`]): its slots in sewing order and the position of each along the
/// seam.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SeamSide {
    /// The seam: its index in the seams of [`ClothSetup::sewn`].
    pub seam: u32,
    pub slots: Vec<u32>,
    /// The position of each slot along the seam, metres: the fraction of the side's length times
    /// the mean length of the seam's two sides, so that two sewn points have the same.
    pub along: Vec<f32>,
}

/// How one slot touches the body and the floor (16 bytes, the GPU layout).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Contact {
    /// How far from the body the vertex rests, metres: [`SKIN_OFFSET`] plus half the fabric's
    /// thickness.
    pub distance: f32,
    /// The fabric's friction coefficient against the body.
    pub friction: f32,
    /// The contact stiffness, N/m: [`CONTACT_STIFFNESS`] times the vertex's area (also against
    /// the cloth, ticket 46).
    pub stiffness: f32,
    /// Its side of a contact with the cloth (ticket 46), metres: half of [`CLOTH_GAP`] and half
    /// the fabric's thickness. Two layers rest the sum of their radii apart.
    pub radius: f32,
}

impl Contact {
    /// The contact of a vertex of `area` square metres of `fabric`.
    pub fn new(fabric: &Fabric, area: f64) -> Contact {
        let half = fabric.thickness_mm.max(0.0) * 0.5e-3;
        Contact {
            // A knit with a stretch limit is pulled tight over round parts, where a flat triangle
            // cuts inside the body between its corners ([`KNIT_LIFT`]).
            distance: SKIN_OFFSET
                + half
                + if fabric.stretch_limit > 0.0 {
                    KNIT_LIFT
                } else {
                    0.0
                },
            friction: fabric.friction.max(0.0),
            stiffness: (CONTACT_STIFFNESS as f64 * area) as f32,
            radius: 0.5 * CLOTH_GAP + half,
        }
    }
}

/// One piece in the system.
#[derive(Debug, Clone, PartialEq)]
pub struct PieceSlots {
    pub piece: PieceId,
    /// The slot of each mesh vertex.
    pub slots: Vec<u32>,
    /// Its triangles in [`ClothSetup::triangles`].
    pub triangles: Range<u32>,
    /// The mesh generation it was built from (`MeshCache::generation`; ticket 19).
    pub generation: u64,
    /// Its layer (ticket 46, [`ClothPiece::layer`]).
    pub layer: u32,
}

/// What the setup needs to know about one piece.
#[derive(Debug, Clone)]
pub struct ClothPiece<'a> {
    pub piece: PieceId,
    /// The rest shape, mm (y down): the piece's mesh.
    pub mesh: &'a Mesh,
    pub generation: u64,
    /// The warp and the weft, unit vectors in the pattern plane (mm, y down).
    pub warp: DVec2,
    pub weft: DVec2,
    /// The fold line of a folded piece (ticket 36; `Piece::image_mirror`: positive on the
    /// mirrored half), or `None`. The triangles of the mirrored half have the mirror images of
    /// the warp and the weft (see [`mirrored_grain`]).
    pub mirror: Option<Mirror>,
    pub fabric: Fabric,
    /// The first 3D position of each mesh vertex, metres (Reset puts them back).
    pub positions: Vec<Vec3>,
    /// Mesh vertices that stay where they are.
    pub pins: Vec<u32>,
    /// The share of gravity in the start point of its vertices (see `cpu.rs`); `None`: 0 if the
    /// piece has pins (it hangs), else 1 (it falls).
    pub gravity_start: Option<f32>,
    /// Its layer (ticket 46, `Piece::layer`): where it overlaps a piece of a lower layer, it stays
    /// outside it, on the side away from the body. 0 by default.
    pub layer: u32,
    /// The elastics of its edges and lines (v2 ticket 37, `Piece::elastic_bands`): the rest
    /// shape of the triangles beside each is shortened to the elastic's length along it.
    pub elastic: Vec<ElasticBand>,
    /// What its interfacing adds to each triangle of the mesh (v2 ticket 27,
    /// [`crate::interfacing`]); empty: none.
    pub interfacing: Vec<Added>,
    /// It is placed on an arm: a sleeve or a part of one (v2 ticket 39, see [`SLEEVED_STRETCH`]).
    pub on_arm: bool,
    /// It is placed on the back of the torso (v2 ticket 46, see [`BACK_BEND`]).
    pub on_back: bool,
    /// It is placed on the torso, front or back (v2 ticket 46: a skirt's pieces are not).
    pub on_torso: bool,
    /// The arrangement point it is placed on (v2 ticket 47: a piece is laid only on a piece of
    /// the same point); `None` where the positions are not from a placement.
    pub placed_on: Option<String>,
}

/// A woven garment with sleeves (v2 ticket 39). A woven hardly stretches (cotton poplin:
/// 3 100 N/m along the warp), and a mesh of 2 cm triangles of such cloth cannot take the round of
/// the back between the armholes: it stays in sharp folds, the left side unlike the right. Its
/// pieces drape with a stretch stiffness of at most [`SLEEVED_STRETCH`] and a bending stiffness of
/// at least [`SLEEVED_BEND`], or more round an armhole ([`ARMHOLE_BEND`], [`BACK_BEND`]; warp,
/// weft): cloth that lies smooth, as a pressed shirt does. The numbers are chosen by the drape,
/// not measured. The shear, the mass, the friction and the seams stay the fabric's. A knit (at
/// most [`WOVEN_STRETCH`]), and any garment without a sleeve, drapes as its fabric says.
pub const SLEEVED_STRETCH: f32 = 300.0;
/// N·m, warp and weft.
pub const SLEEVED_BEND: [f32; 2] = [5.0e-5, 3.2e-5];
/// The same for the sleeves and the back where a sleeve is sewn into the rest of a garment
/// (v2 ticket 46). With less, the folds beside the back armholes are
/// narrower than the mesh can hold: their shape, and on which side they are, changed with a few
/// percent of the mesh size or two degrees of the arm.
pub const BACK_BEND: [f32; 2] = [4.0e-4, 2.6e-4];
/// And for the other pieces of such a garment on the torso (the fronts): with [`BACK_BEND`] on
/// them too, the front covers a Peter Pan collar at size XL. A garment with a pressed fold
/// anywhere (a jacket with a lapel, a turned hem) keeps [`SLEEVED_BEND`] all over: with the stiffer
/// cloth the lapel opens past the limit of its test, and with it on only the unfolded pieces a
/// shirt with a turned hem does not come to rest. So does a piece that is not on the torso or an
/// arm (a skirt).
pub const ARMHOLE_BEND: [f32; 2] = [1.5e-4, 9.6e-5];
/// A fabric stiffer than this along a thread, N/m, is a woven here (the knits of the presets are
/// at most 1 230).
const WOVEN_STRETCH: f32 = 1500.0;

/// The fabric of a piece's triangles and bending hinges: `bend` is the least bending stiffness of
/// a piece of a garment with sleeves, `None` for any other.
fn draped(fabric: &Fabric, bend: Option<[f32; 2]>) -> Fabric {
    match bend {
        Some(bend) if fabric.stretch_warp.max(fabric.stretch_weft) > WOVEN_STRETCH => Fabric {
            stretch_warp: fabric.stretch_warp.min(SLEEVED_STRETCH),
            stretch_weft: fabric.stretch_weft.min(SLEEVED_STRETCH),
            bend_warp: fabric.bend_warp.max(bend[0]),
            bend_weft: fabric.bend_weft.max(bend[1]),
            ..*fabric
        },
        _ => *fabric,
    }
}

/// The pieces of `from`, and every piece that seams join to one: of a piece on an arm, the
/// pieces of a garment with a sleeve.
fn joined(mut from: Vec<bool>, seams: &[ClothSeam]) -> Vec<bool> {
    loop {
        let mut grew = false;
        for seam in seams {
            let (a, b) = (seam.a.piece, seam.b.piece);
            if let (Some(&x), Some(&y)) = (from.get(a), from.get(b))
                && x != y
            {
                (from[a], from[b]) = (true, true);
                grew = true;
            }
        }
        if !grew {
            return from;
        }
    }
}

/// The pieces at an armhole: the two sides of each seam between a piece on an arm and one that
/// is not.
fn armhole_sides(pieces: &[ClothPiece<'_>], seams: &[ClothSeam]) -> Vec<bool> {
    let mut at = vec![false; pieces.len()];
    for seam in seams {
        let (a, b) = (seam.a.piece, seam.b.piece);
        if let (Some(x), Some(y)) = (pieces.get(a), pieces.get(b))
            && x.on_arm != y.on_arm
        {
            (at[a], at[b]) = (true, true);
        }
    }
    at
}

/// An elastic's stiffness along its edge, N/m (on the Green strain): a soft knit elastic, about
/// 200 N/m of width at 30 % stretch (assumed; no elastic was measured).
pub const ELASTIC_STIFFNESS: f64 = 500.0;
/// How much farther from the body a knit with a stretch limit rests, metres (v2 ticket 37): a
/// 20 mm edge over a 35 mm radius sags 1.4 mm, and the tension of a tight garment keeps it there
/// (2.5 mm: the least of the values tried with which no size of the leggings shows the body).
const KNIT_LIFT: f32 = 0.0025;
/// How much stiffer the seams of a knit with a stretch limit are.
const KNIT_SEAM: f32 = 10.0;
/// And the seams that cross an elastic, over the elastic's stiffness.
const ELASTIC_SEAM: f32 = 20.0;
/// How far from its edge the centroid of a triangle takes the elastic, mm: one row of a coarse
/// mesh, a band about 20 mm wide on a fine one. A line has cloth on both sides.
const ELASTIC_REACH_EDGE: f64 = 20.0;
const ELASTIC_REACH_LINE: f64 = 10.0;

/// The elastic that holds the triangle with the centroid `c`: the nearest in reach, with the
/// direction of its edge there (a unit vector in the pattern plane).
fn elastic_at(bands: &[ElasticBand], c: Point) -> Option<(DVec2, f64)> {
    let mut best: Option<(f64, DVec2, f64)> = None;
    for band in bands {
        let reach = if band.edge {
            ELASTIC_REACH_EDGE
        } else {
            ELASTIC_REACH_LINE
        };
        for w in band.path.windows(2) {
            let a = DVec2::new(w[0].x, w[0].y);
            let along = DVec2::new(w[1].x, w[1].y) - a;
            let length = along.length();
            if length < 1.0e-9 {
                continue;
            }
            let p = DVec2::new(c.x, c.y) - a;
            let s = (p.dot(along) / (length * length)).clamp(0.0, 1.0);
            let distance = (p - along * s).length();
            if distance <= reach && best.is_none_or(|(d, ..)| distance < d) {
                best = Some((distance, along / length, band.ratio));
            }
        }
    }
    best.map(|(_, along, ratio)| (along, ratio))
}

impl<'a> ClothPiece<'a> {
    /// A piece placed on `avatar` (ticket 14; ticket 44: the mannequin of the project's
    /// measurements and its arrangement points): it starts where the 3D view shows it
    /// (`toile_engine::placed_positions`, the same function as the preview), pinned at its two
    /// highest outline corners ([`top_corners`]), warp and weft from its grainline, the default
    /// fabric (ticket 18). `None` if the piece has no placement (it stays out of the simulation)
    /// or its point is not an arrangement point of the avatar.
    ///
    /// The pins stay with the body (ticket 15): the arrangement points are on the sides of the
    /// trunk, the arms and the thighs, which are about vertical, so a lone piece without pins
    /// slides down the body to the floor (friction holds cloth on a slope of at most atan μ, 17°
    /// for cotton; `tests/body.rs`). With pins it falls onto the body and rests there (on an arm
    /// it wraps round it; at the front torso it hangs in front of the bust). Seams (ticket 16)
    /// are what holds a garment on the body: [`crate::unpin_sewn`] takes the pins off a piece
    /// sewn to another.
    pub fn placed(
        piece: &Piece,
        mesh: &'a Mesh,
        generation: u64,
        avatar: &toile_avatar::Avatar,
    ) -> Option<Self> {
        let placement = piece.placement()?;
        let point = placement.arrangement_point(avatar)?;
        let positions = placed_positions(&mesh.positions, placement, point);
        Some(Self::starting(piece, mesh, generation, positions))
    }

    /// [`ClothPiece::placed`] for the piece `id` of `engine`, where the 3D view shows it: a piece
    /// worn round the neck (v2 ticket 21, `Engine::worn`) starts there. Hold such pieces
    /// ([`ClothSetup::with_held`]).
    pub fn placed_in(
        engine: &Engine,
        id: PieceId,
        mesh: &'a Mesh,
        generation: u64,
        avatar: &toile_avatar::Avatar,
    ) -> Option<Self> {
        let positions = engine.start_positions(id, &mesh.positions, avatar)?;
        Some(Self::starting(
            engine.piece(id)?,
            mesh,
            generation,
            positions,
        ))
    }

    fn starting(piece: &Piece, mesh: &'a Mesh, generation: u64, positions: Vec<Vec3>) -> Self {
        let pins = top_corners(mesh, &positions);
        let grain = piece.grainline();
        Self {
            piece: piece.id(),
            mesh,
            generation,
            warp: DVec2::new(grain.warp().x, grain.warp().y),
            weft: DVec2::new(grain.weft().x, grain.weft().y),
            mirror: piece.image_mirror(),
            fabric: Fabric::default(),
            positions,
            pins,
            gravity_start: None,
            layer: piece.layer(),
            elastic: piece.elastic_bands(),
            interfacing: crate::stiffen::interfacing(piece, mesh),
            on_arm: piece
                .placement()
                .is_some_and(|p| p.point.starts_with("arm-")),
            on_back: piece.placement().is_some_and(|p| p.point == "torso-back"),
            on_torso: piece
                .placement()
                .is_some_and(|p| p.point.starts_with("torso-")),
            placed_on: piece.placement().map(|p| p.point.clone()),
        }
    }
}

/// Closes the seams of `springs` in the positions `x`: each spring moves those of its corners that
/// `moves` picks by its gap, in the share of their weights. The seams pull on each other's
/// vertices: a few passes settle them.
pub(crate) fn close_seams(
    springs: &[Spring],
    x: &mut [Vec3],
    moves: impl Fn(&Spring, usize) -> bool,
) {
    for _ in 0..8 {
        for spring in springs {
            let gap = spring_gap(spring, [0, 1, 2].map(|k| x[spring.v[k] as usize]));
            let moving = || (0..spring.corners()).filter(|&k| moves(spring, k));
            let weights: f32 = moving().map(|k| spring.w[k] * spring.w[k]).sum();
            if weights > 0.0 {
                for k in moving() {
                    x[spring.v[k] as usize] -= gap * (spring.w[k] / weights);
                }
            }
        }
    }
}

/// The whole cloth system. Build it with [`ClothSetup::build`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ClothSetup {
    /// The first position of each slot, metres.
    pub positions: Vec<Vec3>,
    /// The rest position of each slot in its piece's pattern, mm (y down).
    pub pattern: Vec<[f32; 2]>,
    /// Where each slot lies in the cloth at rest, mm: as `pattern`, but mirrored over its fold in
    /// a turned part (a turned hem lies on the piece). The cloth's collision with itself judges by
    /// it which places are neighbours: what a turned hem lies on is, and the two edges of a seam
    /// that runs across the turn can close.
    pub lies: Vec<[f32; 2]>,
    /// The lumped mass of each slot, kg.
    pub masses: Vec<f32>,
    /// Pinned slots stay where they are.
    pub pinned: Vec<bool>,
    /// How much of a step's gravity drop each slot starts its iterations with, 0–1 (see
    /// `cpu.rs`): 0 for a supported vertex (the piece hangs from pins), 1 for a free one.
    pub gravity_start: Vec<f32>,
    /// How each slot touches the body (ticket 15).
    pub contacts: Vec<Contact>,
    /// The avatar and the floor, if the cloth collides with them ([`ClothSetup::with_body`]).
    pub body: Option<Arc<Body>>,
    pub triangles: Vec<Triangle>,
    pub hinges: Vec<Hinge>,
    /// The seam springs (ticket 16), at their first stiffness.
    pub springs: Vec<Spring>,
    /// The two sides of each seam that has springs (ticket 46).
    pub seam_sides: Vec<SeamSide>,
    /// The slots of each colour, in dispatch order.
    pub colors: Vec<Range<u32>>,
    /// `slot_count + 1` offsets into this array, then the entries (see the module docs).
    pub adjacency: Vec<u32>,
    pub pieces: Vec<PieceSlots>,
    /// The cloth collides with itself and its other pieces (ticket 46): off after
    /// [`ClothSetup::sewn`] (the project's default), set by [`ClothSetup::with_cloth_collision`].
    /// The solvers make the broad phase's data ([`crate::collide::Collision::new`]) where they
    /// run.
    pub collide: bool,
    /// The upper layers that the drape lays on their pieces after it has begun (v2 ticket 47),
    /// run only where the cloth collides with itself and has a body.
    pub stage: crate::stage::Stage,
    /// How far each slot is drawn out from where the solver has it, m ([`crate::fold::DRAWN_GAP`]);
    /// empty (every other cloth): drawn where it is.
    pub lifts: Vec<Vec3>,
    /// The strips that are drawn over the openings of the seams of a lined garment
    /// ([`ClothSetup::with_seam_covers`]): the piece (an index into `pieces`) whose look each
    /// triangle has, and its slots. Drawn only: the solver does not see them.
    pub covers: Vec<(u32, [u32; 3])>,
}

/// The direction of `p` from the upright axis through `axis` (x, z), radians.
fn azimuth(axis: Vec2, p: Vec3) -> f32 {
    (p.x - axis.x).atan2(p.z - axis.y)
}

impl ClothSetup {
    /// `positions` as they are drawn: with [`ClothSetup::lifts`], if the cloth has any. A lift
    /// turns with its vertex about the cloth's upright axis ([`ClothSetup::lift_turns`]), so a
    /// skirt that is dragged round keeps its layers outward.
    pub fn drawn(&self, positions: &[Vec3]) -> Vec<Vec3> {
        let (axis, from) = self.lift_turns();
        positions
            .iter()
            .enumerate()
            .map(|(i, &p)| match self.lifts.get(i) {
                Some(&lift) if lift != Vec3::ZERO => {
                    let turned = azimuth(axis, p) - from[i];
                    p + Quat::from_rotation_y(turned) * lift
                }
                _ => p,
            })
            .collect()
    }

    /// The cloth's upright axis (the middle of its first state, seen from above: x and z) and the
    /// direction of each slot from it in that state, about which [`ClothSetup::drawn`] turns the
    /// lifts.
    pub(crate) fn lift_turns(&self) -> (Vec2, Vec<f32>) {
        let sum: Vec2 = self.positions.iter().map(|p| Vec2::new(p.x, p.z)).sum();
        let axis = sum / self.positions.len().max(1) as f32;
        let from = self.positions.iter().map(|&p| azimuth(axis, p)).collect();
        (axis, from)
    }

    /// Builds the system of `pieces` (in this order), without seams. A piece whose positions do
    /// not match its mesh is skipped.
    pub fn build(pieces: &[ClothPiece<'_>]) -> ClothSetup {
        Self::sewn(pieces, &[])
    }

    /// Builds the system of `pieces` with their seams (ticket 16; [`crate::cloth_seams`]): one
    /// spring per pair of sewn points (see [`Spring`]). A seam on a skipped piece is left out.
    pub fn sewn(pieces: &[ClothPiece<'_>], seams: &[ClothSeam]) -> ClothSetup {
        Self::folded(pieces, seams, &Folds::default())
    }

    /// As [`ClothSetup::sewn`], with the folds of the pieces (v2 ticket 23, [`crate::fold`]): a
    /// hinge on a crease takes the place of the bending hinge there, and each layer contact is
    /// one more element. Without folds the system is the same as before.
    pub fn folded(pieces: &[ClothPiece<'_>], seams: &[ClothSeam], folds: &Folds) -> ClothSetup {
        // 1. All vertices in piece order ("global" indices), elements on them.
        let mut globals = Builder::default();
        let mut bases = Vec::with_capacity(pieces.len());
        let sleeved = joined(pieces.iter().map(|p| p.on_arm).collect(), seams);
        // Every piece of a garment with a pressed fold somewhere.
        let folded = (0..pieces.len())
            .map(|i| folds.creases.iter().any(|c| c.piece == i))
            .collect();
        let pressed = joined(folded, seams);
        let armholes = joined(armhole_sides(pieces, seams), seams);
        for (index, piece) in pieces.iter().enumerate() {
            if piece.positions.len() != piece.mesh.vertex_count() {
                bases.push(None);
                continue;
            }
            let base = globals.positions.len() as u32;
            bases.push(Some(base));
            let creases: Vec<_> = folds.creases.iter().filter(|c| c.piece == index).collect();
            let mut creased = HashMap::new();
            let bridges = folds.bridges.iter().filter(|c| c.piece == index);
            for crease in creases.iter().copied().chain(bridges) {
                for edge in crease.line.windows(2) {
                    let key = (edge[0].min(edge[1]), edge[0].max(edge[1]));
                    creased.insert(key, (crease.angle, crease.strength));
                }
            }
            let contacts: Vec<&LayerContact> = folds
                .contacts
                .iter()
                .filter(|c| c.0 == index)
                .map(|c| &c.1)
                .collect();
            let first = globals.triangles.len();
            let bend = sleeved[index].then_some(
                if !armholes[index] || pressed[index] || !(piece.on_arm || piece.on_torso) {
                    SLEEVED_BEND
                } else if piece.on_arm || piece.on_back {
                    BACK_BEND
                } else {
                    ARMHOLE_BEND
                },
            );
            globals.add_piece(piece, bend, &creased, &contacts);
            for crease in creases {
                mark_side(
                    &mut globals.triangles[first..],
                    piece.mesh,
                    base,
                    &crease.line,
                );
            }
        }
        for (index, seam) in seams.iter().enumerate() {
            globals.add_seam(index as u32, seam, pieces, &bases);
        }
        let mut lies = globals.pattern.clone();
        for &(piece, vertex, at) in &folds.lies {
            if let Some(&Some(base)) = bases.get(piece) {
                lies[(base + vertex) as usize] = at;
            }
        }
        for between in &folds.between {
            globals.add_between(between, pieces, &bases);
        }
        for turn in &folds.turns {
            globals.add_turn(turn, pieces, &bases);
        }
        for &(index, vertex, farther) in &folds.lifted {
            if let Some(&Some(base)) = bases.get(index) {
                globals.contacts[(base + vertex) as usize].distance += farther;
            }
        }
        let count = globals.positions.len();

        // 2. Colours, then slots by colour (and by global index within a colour).
        let colors = color_vertices(
            count,
            globals
                .triangles
                .iter()
                .map(|t| &t.v[..3])
                .chain(globals.hinges.iter().map(|h| &h.v[..]))
                .chain(globals.springs.iter().map(Spring::slots)),
        );
        let color_count = colors.iter().max().map_or(0, |&c| c as usize + 1);
        let mut by_color: Vec<Vec<u32>> = vec![Vec::new(); color_count];
        for (global, &color) in colors.iter().enumerate() {
            by_color[color as usize].push(global as u32);
        }
        let mut slot_of = vec![0u32; count];
        let mut order = Vec::with_capacity(count);
        let mut ranges = Vec::with_capacity(color_count);
        for list in &by_color {
            let start = order.len() as u32;
            for &global in list {
                slot_of[global as usize] = order.len() as u32;
                order.push(global);
            }
            ranges.push(start..order.len() as u32);
        }

        // 3. Everything in slot order.
        let slot = |g: u32| slot_of[g as usize];
        let mut lifts = vec![Vec3::ZERO; if folds.lifts.is_empty() { 0 } else { count }];
        for (index, list) in &folds.lifts {
            if let Some(&Some(base)) = bases.get(*index) {
                for (v, &lift) in (0..).zip(list) {
                    lifts[slot(base + v) as usize] = lift;
                }
            }
        }
        let mut setup = ClothSetup {
            positions: order
                .iter()
                .map(|&g| globals.positions[g as usize])
                .collect(),
            pattern: order.iter().map(|&g| globals.pattern[g as usize]).collect(),
            lies: order.iter().map(|&g| lies[g as usize]).collect(),
            masses: order.iter().map(|&g| globals.masses[g as usize]).collect(),
            pinned: order.iter().map(|&g| globals.pinned[g as usize]).collect(),
            gravity_start: order
                .iter()
                .map(|&g| globals.gravity_start[g as usize])
                .collect(),
            contacts: order
                .iter()
                .map(|&g| globals.contacts[g as usize])
                .collect(),
            body: None,
            triangles: globals
                .triangles
                .iter()
                .map(|t| Triangle {
                    v: [slot(t.v[0]), slot(t.v[1]), slot(t.v[2]), t.v[3]],
                    ..*t
                })
                .collect(),
            hinges: globals
                .hinges
                .iter()
                .map(|h| Hinge {
                    v: h.v.map(slot),
                    ..*h
                })
                .collect(),
            springs: globals
                .springs
                .iter()
                .map(|s| Spring {
                    v: [slot(s.v[0]), slot(s.v[1]), slot(s.v[2]), s.v[3]],
                    ..*s
                })
                .collect(),
            seam_sides: globals
                .seam_sides
                .into_iter()
                .map(|side| SeamSide {
                    slots: side.slots.iter().map(|&g| slot(g)).collect(),
                    ..side
                })
                .collect(),
            colors: ranges,
            adjacency: Vec::new(),
            collide: false,
            stage: Default::default(),
            lifts,
            covers: Vec::new(),
            pieces: globals
                .pieces
                .into_iter()
                .map(|p| PieceSlots {
                    slots: p.slots.iter().map(|&g| slot(g)).collect(),
                    ..p
                })
                .collect(),
        };
        setup.adjacency = adjacency(count, &setup.triangles, &setup.hinges, &setup.springs);
        setup.stage = crate::stage::Stage::new(pieces, seams, folds, &setup.pieces);
        setup
    }

    /// True if a cloth of this setup drapes in two stages from its start (v2 ticket 47).
    pub fn stages(&self) -> bool {
        self.collide && self.body.is_some() && self.staged_pairs().next().is_some()
    }

    /// The pairs of the stage whose upper piece is not held ([`ClothSetup::with_held`]): a
    /// held piece stays where it is.
    pub fn staged_pairs(&self) -> impl Iterator<Item = [u32; 2]> + '_ {
        let held = self.held_slots();
        self.stage.pairs.iter().copied().filter(move |&[upper, _]| {
            let slots = &self.pieces[upper as usize].slots;
            slots.iter().any(|&s| !held[s as usize])
        })
    }

    /// The cloth with its collision with itself and its other pieces on or off (ticket 46: the
    /// project's switch; off after [`ClothSetup::sewn`]). Before [`ClothSetup::with_body`], which
    /// moves the layers apart only in a cloth that collides.
    pub fn with_cloth_collision(mut self, on: bool) -> ClothSetup {
        debug_assert!(
            self.body.is_none(),
            "the cloth collision goes before the body"
        );
        self.collide = on;
        self
    }

    /// Holds the pieces that `holds` picks (the ones worn round the neck, v2 ticket 21) at their
    /// first positions, as pins do: the interfacing of a collar stand keeps its shape, and the
    /// garment is sewn to it.
    pub fn with_held(mut self, holds: impl Fn(PieceId) -> bool) -> ClothSetup {
        for piece in self.pieces.iter().filter(|p| holds(p.piece)) {
            for &slot in &piece.slots {
                self.pinned[slot as usize] = true;
            }
        }
        self.close_held_seams();
        self
    }

    /// True if a piece is held ([`ClothSetup::with_held`]).
    pub fn has_held(&self) -> bool {
        self.held_slots().contains(&true)
    }

    /// Which slots are of a piece that is pinned everywhere ([`ClothSetup::with_held`]).
    pub(crate) fn held_slots(&self) -> Vec<bool> {
        let mut held = vec![false; self.vertex_count()];
        for piece in &self.pieces {
            if piece.slots.iter().all(|&s| self.pinned[s as usize]) {
                for &s in &piece.slots {
                    held[s as usize] = true;
                }
            }
        }
        held
    }

    /// The layer of each slot's piece.
    pub(crate) fn slot_layers(&self) -> Vec<u32> {
        let mut layers = vec![0u32; self.vertex_count()];
        for piece in &self.pieces {
            for &slot in &piece.slots {
                layers[slot as usize] = piece.layer;
            }
        }
        layers
    }

    /// Closes the seams between held pieces (a collar leaf on its stand): neither side moves in
    /// the drape, so the side of the higher layer goes to the other one here. A garment with no
    /// held piece stays as it is.
    fn close_held_seams(&mut self) {
        let held = self.held_slots();
        if !held.contains(&true) {
            return;
        }
        let layers = self.slot_layers();
        let springs: Vec<Spring> = self
            .springs
            .iter()
            .filter(|s| s.slots().iter().all(|&slot| held[slot as usize]))
            .copied()
            .collect();
        close_seams(&springs, &mut self.positions, |spring, k| {
            let layer = |slot: &u32| layers[*slot as usize];
            spring.slots().iter().map(layer).max() == Some(layer(&spring.v[k]))
        });
    }

    /// Puts the held pieces back to their first positions in `state`, a state carried over from
    /// another cloth ([`crate::carry_state`]): after a change of the avatar or of the pattern, a
    /// held piece is where the new cloth has it, and its seams close again from soft.
    pub fn put_back(&self, state: &mut ClothState) {
        let held = self.held_slots();
        for (slot, _) in held.iter().enumerate().filter(|(_, held)| **held) {
            state.positions[slot] = self.positions[slot];
            state.velocities[slot] = Vec3::ZERO;
        }
        for (spring, first) in state.springs.iter_mut().zip(&self.springs) {
            if first.slots().iter().any(|&slot| held[slot as usize]) {
                *spring = *first;
            }
        }
    }

    /// Adds the body: the cloth collides with it and with its floor. Without the cloth collision,
    /// each layer above 0 rests [`LAYER_LIFT`] farther from them, so that a piece that lies on
    /// another one (a collar on a shirt) shows over it (v2 ticket 07). First positions nearer to
    /// them than their contact distance (a piece placed with offset 0, or turned into an arm)
    /// are moved out first, so that no vertex starts inside.
    ///
    /// Then, if the cloth collides with itself, the pieces of each layer are moved outside those
    /// of the lower layers where they lie on them (ticket 46, [`ClothSetup::separate_layers`]).
    pub fn with_body(mut self, body: Arc<Body>) -> ClothSetup {
        if !self.collide {
            for piece in self.pieces.iter().filter(|p| p.layer > 0) {
                for &slot in &piece.slots {
                    self.contacts[slot as usize].distance += piece.layer as f32 * LAYER_LIFT;
                }
            }
        }
        for (x, contact) in self.positions.iter_mut().zip(&self.contacts) {
            *x = body.push_out(*x, contact.distance);
        }
        // The body can push the two sides of a seam between held pieces apart.
        self.close_held_seams();
        if self.collide {
            self.separate_layers(&body);
        }
        self.body = Some(body);
        self
    }

    /// Moves the first positions of the pieces of each layer outside the pieces of the lower
    /// layers (ticket 46), layer by layer from the lowest: a vertex over the face of a triangle of
    /// a lower layer, on the side of the body (between it and the triangle) or outside nearer than
    /// their contact distance, goes out along the triangle's normal (turned away from the body)
    /// to a little more than the contact distance. Two pieces placed at the same point and offset
    /// lie on each other: the one of the higher layer starts outside.
    pub fn separate_layers(&mut self, body: &Body) {
        let layer_of = self.slot_layers();
        // A held piece stays.
        let stays = self.held_slots();
        let mut layers: Vec<u32> = self.pieces.iter().map(|p| p.layer).collect();
        layers.sort_unstable();
        layers.dedup();
        // The triangles a vertex has looked at: a stamp per triangle.
        let mut seen = vec![0u32; self.triangles.len()];
        let mut stamp = 0u32;
        for &layer in layers.iter().skip(1) {
            // The triangles of the lower layers, in a grid of LAYER_CELL cells by their boxes.
            let cell = |p: Vec3| (p / LAYER_CELL).floor().as_ivec3();
            let mut grid: HashMap<glam::IVec3, Vec<u32>> = HashMap::new();
            for (t, triangle) in self.triangles.iter().enumerate() {
                if layer_of[triangle.v[0] as usize] >= layer {
                    continue;
                }
                let [a, b, c] = [0, 1, 2].map(|k| self.positions[triangle.v[k] as usize]);
                let (lo, hi) = (cell(a.min(b).min(c)), cell(a.max(b).max(c)));
                for z in lo.z..=hi.z {
                    for y in lo.y..=hi.y {
                        for x in lo.x..=hi.x {
                            grid.entry(glam::IVec3::new(x, y, z))
                                .or_default()
                                .push(t as u32);
                        }
                    }
                }
            }
            for (slot, &of) in layer_of.iter().enumerate() {
                if of != layer || stays[slot] {
                    continue;
                }
                let x = self.positions[slot];
                // Away from the body there is no outside.
                let o = body.obstacle(x);
                if o.w >= 0.5 * crate::body::FAR {
                    continue;
                }
                let at = cell(x);
                stamp += 1;
                // The largest push out that a triangle under the vertex asks for.
                let mut push = Vec3::ZERO;
                let mut most = 0.0f32;
                for dz in -1..=1 {
                    for dy in -1..=1 {
                        for dx in -1..=1 {
                            let Some(list) = grid.get(&(at + glam::IVec3::new(dx, dy, dz))) else {
                                continue;
                            };
                            for &t in list {
                                if std::mem::replace(&mut seen[t as usize], stamp) == stamp {
                                    continue;
                                }
                                let v = self.triangles[t as usize].v;
                                let [a, b, c] = [0, 1, 2].map(|k| self.positions[v[k] as usize]);
                                let (_, wb, wc) = crate::collide::nearest_on_triangle(x, a, b, c);
                                let q = a + (b - a) * wb + (c - a) * wc;
                                let n = crate::collide::cross3(b - a, c - a).normalize_or_zero();
                                if n == Vec3::ZERO {
                                    continue;
                                }
                                // Over the triangle: the nearest point is under the vertex (to
                                // 0.1 mm), also on an edge or a corner of the triangle.
                                let off = (x - q) - n * n.dot(x - q);
                                if off.length_squared() > 1.0e-8 {
                                    continue;
                                }
                                let under = body.obstacle(q);
                                let n = if n.dot(o.truncate()) < 0.0 { -n } else { n };
                                let gap = n.dot(x - q);
                                let r = self.contacts[slot].radius
                                    + self.contacts[v[0] as usize].radius;
                                let need = r - gap;
                                if gap < r && gap > -(under.w.max(0.0) + r) && need > most {
                                    most = need;
                                    push = n * (need * 1.05 + 1.0e-5);
                                }
                            }
                        }
                    }
                }
                self.positions[slot] = x + push;
            }
        }
    }

    pub fn vertex_count(&self) -> usize {
        self.positions.len()
    }

    pub fn triangle_count(&self) -> usize {
        self.triangles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }

    /// The adjacency entries of a slot.
    pub fn entries(&self, slot: usize) -> &[u32] {
        let start = self.adjacency[slot] as usize;
        let end = self.adjacency[slot + 1] as usize;
        &self.adjacency[start..end]
    }

    /// The edges of the fold lines, as pairs of slots.
    pub fn crease_edges(&self) -> impl Iterator<Item = [u32; 2]> {
        self.hinges
            .iter()
            .filter(|h| crate::fold::is_crease(h))
            .map(|h| [h.v[0], h.v[1]])
    }

    /// The triangles' corners for drawing (u32 indices into the slots): the cloth's, then the
    /// seam covers'.
    pub fn draw_indices(&self) -> Vec<u32> {
        self.triangles
            .iter()
            .flat_map(|t| [t.v[0], t.v[1], t.v[2]])
            .chain(self.covers.iter().flat_map(|c| c.1))
            .collect()
    }

    /// Covers each seam's opening in the drawing (v2 ticket 27): a sewn seam rests under 1 mm
    /// open, and the lining behind it shows as a line of its color. Each cover is a strip from one
    /// side of the seam to the other in the look of a side that is not `lining`; a seam of a
    /// lining to itself gets none.
    pub fn with_seam_covers(mut self, lining: impl Fn(PieceId) -> bool) -> ClothSetup {
        let mut owner = vec![0; self.vertex_count()];
        for (index, piece) in self.pieces.iter().enumerate() {
            for &slot in &piece.slots {
                owner[slot as usize] = index;
            }
        }
        let outer = |side: &SeamSide| {
            let piece = owner[side.slots[0] as usize];
            (!lining(self.pieces[piece].piece)).then_some(piece as u32)
        };
        let edges: std::collections::HashSet<(u32, u32)> = self
            .triangles
            .iter()
            .flat_map(|t| {
                let [a, b, c, _] = t.v;
                [(a, b), (b, c), (c, a)]
            })
            .collect();
        let mut covers = Vec::new();
        // The two sides of a seam follow each other.
        for pair in self.seam_sides.chunks_exact(2) {
            let (a, b) = (&pair[0], &pair[1]);
            let Some(piece) = outer(a).or_else(|| outer(b)) else {
                continue;
            };
            // The cover goes along side A's edge against its triangle, as a neighbour would.
            let back = a
                .slots
                .windows(2)
                .find_map(|w| {
                    if edges.contains(&(w[0], w[1])) {
                        Some(false)
                    } else {
                        edges.contains(&(w[1], w[0])).then_some(true)
                    }
                })
                .unwrap_or(false);
            let (mut i, mut j) = (0, 0);
            while i + 1 < a.slots.len() || j + 1 < b.slots.len() {
                // On to the next point of the side whose next one comes first along the seam.
                let on_a = j + 1 >= b.slots.len()
                    || (i + 1 < a.slots.len() && a.along[i + 1] <= b.along[j + 1]);
                let mut t = if on_a {
                    [a.slots[i + 1], a.slots[i], b.slots[j]]
                } else {
                    [a.slots[i], b.slots[j], b.slots[j + 1]]
                };
                if back {
                    t.swap(1, 2);
                }
                covers.push((piece, t));
                if on_a {
                    i += 1;
                } else {
                    j += 1;
                }
            }
        }
        covers.sort_by_key(|c| c.0);
        self.covers = covers;
        self
    }

    /// Every element as the list of its slots (for the colouring check).
    pub fn elements(&self) -> impl Iterator<Item = &[u32]> {
        self.triangles
            .iter()
            .map(|t| &t.v[..3])
            .chain(self.hinges.iter().map(|h| &h.v[..]))
            .chain(self.springs.iter().map(Spring::slots))
    }

    /// The edges of the triangles (each once) with their rest length, metres.
    pub fn rest_edges(&self) -> Vec<([u32; 2], f32)> {
        let mut edges: Vec<[u32; 2]> = self
            .triangles
            .iter()
            .flat_map(|t| [[t.v[0], t.v[1]], [t.v[1], t.v[2]], [t.v[2], t.v[0]]])
            .map(|[a, b]| [a.min(b), a.max(b)])
            .collect();
        edges.sort_unstable();
        edges.dedup();
        edges
            .into_iter()
            .map(|[a, b]| {
                let [ax, ay] = self.pattern[a as usize];
                let [bx, by] = self.pattern[b as usize];
                ([a, b], ((ax - bx).hypot(ay - by)) * 1.0e-3)
            })
            .collect()
    }
}

/// The elements in piece order before the renumbering.
#[derive(Debug, Default)]
struct Builder {
    positions: Vec<Vec3>,
    pattern: Vec<[f32; 2]>,
    masses: Vec<f32>,
    pinned: Vec<bool>,
    gravity_start: Vec<f32>,
    contacts: Vec<Contact>,
    triangles: Vec<Triangle>,
    hinges: Vec<Hinge>,
    springs: Vec<Spring>,
    seam_sides: Vec<SeamSide>,
    pieces: Vec<PieceSlots>,
}

impl Builder {
    /// The springs and the sides of seam `index` (see [`crate::sew`]), on global indices.
    fn add_seam(
        &mut self,
        index: u32,
        seam: &ClothSeam,
        pieces: &[ClothPiece<'_>],
        bases: &[Option<u32>],
    ) {
        let side = |side: &SewnSide| {
            let piece = pieces.get(side.piece)?;
            let base = (*bases.get(side.piece)?)?;
            let positions = &piece.mesh.positions;
            let vertices = side
                .vertices
                .iter()
                .map(|&v| {
                    let at = positions.get(v as usize)?;
                    Some((base + v, [at.x, at.y]))
                })
                .collect::<Option<Vec<_>>>()?;
            // Over a dart (ticket 47): no length where the side jumps.
            Some(closed_positions(vertices, &side.jumps))
        };
        let (Some(a), Some(b)) = (side(&seam.a), side(&seam.b)) else {
            return;
        };
        // Both pieces exist: their sides resolved.
        let [a_fabric, b_fabric] = [seam.a.piece, seam.b.piece].map(|p| pieces[p].fabric);
        let mut per_metre = seam_stiffness(&a_fabric, &b_fabric);
        // A knit that is cut narrower than the body pulls its seams all the way round (v2
        // ticket 37): they hold it.
        if a_fabric.stretch_limit > 0.0 || b_fabric.stretch_limit > 0.0 {
            per_metre *= KNIT_SEAM;
        }
        let springs = self.springs.len();
        for pair in pair_sides(&a, &b) {
            let [v0, v1, v2] = pair.vertices;
            if v0 == v1 || v0 == v2 {
                continue;
            }
            // A seam that crosses an elastic holds the elastic's pull too (v2 ticket 37).
            let held = |piece: usize, v: u32| {
                let [x, y] = self.pattern[v as usize];
                elastic_at(&pieces[piece].elastic, Point::new(x.into(), y.into())).is_some()
            };
            let per_metre = if held(seam.a.piece, v0) || held(seam.b.piece, v1) {
                per_metre.max(ELASTIC_SEAM * SEAM_STIFFNESS * ELASTIC_STIFFNESS as f32)
            } else {
                per_metre
            };
            let full = per_metre * pair.length as f32;
            self.springs.push(Spring {
                v: [v0, v1, v2, if pair.t == 0.0 { 2 } else { 3 }],
                w: [1.0, -(1.0 - pair.t as f32), -(pair.t as f32), 0.0],
                stiffness: [full * SEAM_START, full, 0.0, 0.0],
            });
        }
        if self.springs.len() == springs {
            return;
        }
        // The positions along the seam: the same fraction of each side is the same place.
        let (fa, fb) = (measure(&a).0, measure(&b).0);
        let length = |side: &[(u32, [f64; 2])]| -> f64 {
            side.windows(2)
                .map(|w| (w[1].1[0] - w[0].1[0]).hypot(w[1].1[1] - w[0].1[1]) * 1.0e-3)
                .sum()
        };
        let mean = 0.5 * (length(&a) + length(&b));
        for (side, fractions) in [(&a, fa), (&b, fb)] {
            self.seam_sides.push(SeamSide {
                seam: index,
                slots: side.iter().map(|&(v, _)| v).collect(),
                along: fractions.iter().map(|f| (f * mean) as f32).collect(),
            });
        }
    }

    /// The crease of a seam with a fold angle (v2 ticket 25), across two pieces.
    fn add_turn(
        &mut self,
        turn: &fold::SeamCrease,
        pieces: &[ClothPiece<'_>],
        bases: &[Option<u32>],
    ) {
        let base = |i: usize| bases.get(i).copied().flatten();
        let (Some(of), Some(other)) = (base(turn.base), base(turn.turned)) else {
            return;
        };
        let [a, b] = turn
            .edge
            .map(|v| pieces[turn.base].mesh.positions[v as usize]);
        let k = turn.strength.max(0.0) * a.distance(b) as f32 * 1e-3;
        let [e0, e1] = turn.edge.map(|v| of + v);
        let v = [e0, e1, of + turn.beside, other + turn.across];
        self.hinges.push(fold::crease(v, turn.angle, k));
    }

    /// A contact of a vertex of one piece with a triangle of another (v2 ticket 26).
    fn add_between(
        &mut self,
        between: &crate::lie::Between,
        pieces: &[ClothPiece<'_>],
        bases: &[Option<u32>],
    ) {
        let base = |i: usize| bases.get(i).copied().flatten();
        let (Some(of), Some(on)) = (base(between.vertex_piece), base(between.triangle_piece))
        else {
            return;
        };
        let piece = &pieces[between.vertex_piece];
        let contact = &between.contact;
        let area: f64 = piece
            .mesh
            .triangles
            .iter()
            .filter(|t| t.contains(&contact.vertex))
            .map(|t| {
                let [a, b, c] = t.map(|v| piece.mesh.positions[v as usize]);
                ((b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y)).abs() * 0.5e-6 / 3.0
            })
            .sum();
        let k = Contact::new(&piece.fabric, area).stiffness * between.stiffness;
        if contact.offset != 0.0 && k > 0.0 {
            let [a, b, c] = contact.triangle.map(|v| on + v);
            let mark = if between.free { fold::BETWEEN } else { 0.0 };
            self.hinges.push(Hinge {
                v: [of + contact.vertex, a, b, c],
                w: [
                    contact.weights[0] + mark,
                    contact.weights[1],
                    contact.offset,
                    -k,
                ],
            });
        }
    }

    fn add_piece(
        &mut self,
        piece: &ClothPiece<'_>,
        bend: Option<[f32; 2]>,
        creased: &HashMap<(u32, u32), (f32, f32)>,
        contacts: &[&LayerContact],
    ) {
        let mesh = piece.mesh;
        let base = self.positions.len() as u32;
        let fabric = &piece.fabric;
        let density = fabric.density() as f64;
        // Rest coordinates in metres: in the pattern plane, and in the warp/weft frame.
        let plane: Vec<DVec2> = mesh
            .positions
            .iter()
            .map(|p| DVec2::new(p.x, p.y) * 1.0e-3)
            .collect();
        let frame_of = |(warp, weft): (DVec2, DVec2)| -> Vec<DVec2> {
            plane
                .iter()
                .map(|&p| DVec2::new(p.dot(warp), p.dot(weft)))
                .collect()
        };
        let frame = frame_of((piece.warp, piece.weft));
        // Ticket 36: a folded piece's triangles on the mirrored half (their centre past the fold
        // line) use the mirrored grain. Without a fold, no triangle is on it.
        let mirrored: Vec<bool> = mesh
            .triangles
            .iter()
            .map(|&[i0, i1, i2]| {
                piece.mirror.is_some_and(|mirror| {
                    let [a, b, c] = [i0, i1, i2].map(|i| mesh.positions[i as usize]);
                    mirror.side(Point::new((a.x + b.x + c.x) / 3.0, (a.y + b.y + c.y) / 3.0)) > 0.0
                })
            })
            .collect();
        let frame_m = match piece.mirror {
            Some(mirror) if mirrored.contains(&true) => {
                frame_of(mirrored_grain(&mirror, piece.warp, piece.weft))
            }
            _ => Vec::new(),
        };
        let frame_of_triangle = |t: usize| if mirrored[t] { &frame_m } else { &frame };
        // v2 ticket 27: what the interfacing adds to a triangle. Without one, zeros, and every
        // number below is as it was.
        let added = |t: usize| piece.interfacing.get(t).copied().unwrap_or(Added::NONE);
        // The cloth as it stretches and bends (its mass and contacts stay the fabric's).
        let mut cloth = draped(fabric, bend);
        // A piece with a pressed fold keeps its own stretch: with the softer one, the folded layers
        // of a turned hem did not come to rest.
        if !creased.is_empty() {
            (cloth.stretch_warp, cloth.stretch_weft) = (fabric.stretch_warp, fabric.stretch_weft);
        }
        // The fabric as it bends in a triangle.
        let bending = |t: usize| {
            let add = (added(t).bend * 1.0e-6) as f32;
            Fabric {
                bend_warp: cloth.bend_warp + add,
                bend_weft: cloth.bend_weft + add,
                ..cloth
            }
        };

        self.positions.extend_from_slice(&piece.positions);
        self.pattern
            .extend(mesh.positions.iter().map(|p| [p.x as f32, p.y as f32]));
        let mut masses = vec![0.0f64; mesh.vertex_count()];
        let mut vertex_areas = vec![0.0f64; mesh.vertex_count()];
        self.pinned
            .extend((0..mesh.vertex_count()).map(|v| piece.pins.contains(&(v as u32))));
        let share = piece
            .gravity_start
            .unwrap_or(if piece.pins.is_empty() { 1.0 } else { 0.0 });
        self.gravity_start.extend(std::iter::repeat_n(
            share.clamp(0.0, 1.0),
            mesh.vertex_count(),
        ));

        let first_triangle = self.triangles.len() as u32;
        let mut areas = Vec::with_capacity(mesh.triangle_count());
        for (t, &[i0, i1, i2]) in mesh.triangles.iter().enumerate() {
            let frame = frame_of_triangle(t);
            let [u0, u1, u2] = [i0, i1, i2].map(|i| frame[i as usize]);
            let (e1, e2) = (u1 - u0, u2 - u0);
            let det = e1.x * e2.y - e2.x * e1.y;
            let area = 0.5 * det.abs();
            areas.push(area);
            // An elastic (v2 ticket 37) beside the triangle: along its edge the rest shape is the
            // elastic's length, and the elastic's stiffness is added to the cloth's. Area, mass
            // and bending stay the cloth's.
            let (mut e1, mut e2, mut det) = (e1, e2, det);
            let add = added(t);
            let (mut warp, mut weft) = (
                cloth.stretch_warp as f64 + add.stretch,
                cloth.stretch_weft as f64 + add.stretch,
            );
            let pattern = [i0, i1, i2].map(|i| mesh.positions[i as usize]);
            let centroid = Point::new(
                (pattern[0].x + pattern[1].x + pattern[2].x) / 3.0,
                (pattern[0].y + pattern[1].y + pattern[2].y) / 3.0,
            );
            if area > 1.0e-14
                && !piece.elastic.is_empty()
                && let Some((along, ratio)) = elastic_at(&piece.elastic, centroid)
            {
                // The direction of the edge in the warp/weft frame, by the triangle's own map.
                let edge =
                    |i: usize| DVec2::new(pattern[i].x - pattern[0].x, pattern[i].y - pattern[0].y);
                let to_frame =
                    DMat2::from_cols(e1, e2) * DMat2::from_cols(edge(1), edge(2)).inverse();
                let t = (to_frame * along).normalize_or_zero();
                let shorten = |e: DVec2| e + t * ((ratio - 1.0) * e.dot(t));
                (e1, e2) = (shorten(e1), shorten(e2));
                det = e1.x * e2.y - e2.x * e1.y;
                // Sewn to the cloth, the two pull together.
                warp += ELASTIC_STIFFNESS * t.x * t.x;
                weft += ELASTIC_STIFFNESS * t.y * t.y;
            }
            for i in [i0, i1, i2] {
                masses[i as usize] += (density + add.density * 1.0e-3) * area / 3.0;
                vertex_areas[i as usize] += area / 3.0;
            }
            let (dm_inv, k) = if area > 1.0e-14 {
                let dm_inv = [e2.y / det, -e2.x / det, -e1.y / det, e1.x / det];
                (
                    dm_inv.map(|v| v as f32),
                    [
                        (area * warp) as f32,
                        (area * weft) as f32,
                        (area * (fabric.shear as f64 + add.shear)) as f32,
                        green_lock(fabric.stretch_limit),
                    ],
                )
            } else {
                ([0.0; 4], [0.0; 4])
            };
            self.triangles.push(Triangle {
                v: [base + i0, base + i1, base + i2, 0],
                dm_inv,
                stiffness: k,
            });
        }
        self.masses.extend(masses.iter().map(|&m| m as f32));
        self.contacts
            .extend(vertex_areas.iter().map(|&area| Contact::new(fabric, area)));

        // Hinges: the inner edges (in two triangles).
        let mut edges: HashMap<(u32, u32), (usize, u32)> = HashMap::new();
        let mut pairs = Vec::new();
        for (t, &[a, b, c]) in mesh.triangles.iter().enumerate() {
            for (p, q, r) in [(a, b, c), (b, c, a), (c, a, b)] {
                let key = (p.min(q), p.max(q));
                match edges.remove(&key) {
                    Some((other, opposite)) => pairs.push((key, r, opposite, t, other)),
                    None => {
                        edges.insert(key, (t, r));
                    }
                }
            }
        }
        // Element order must not depend on the hash map: sort by the edge.
        pairs.sort_unstable_by_key(|&(key, ..)| key);
        for ((e0, e1), o0, o1, t0, t1) in pairs {
            // A crease (v2 ticket 23) in the place of the bending hinge, its edge turned so that
            // the first triangle is counterclockwise seen from the right side (y is down here).
            if let Some(&(angle, strength)) = creased.get(&(e0, e1)) {
                let edge = plane[e1 as usize] - plane[e0 as usize];
                let turned = edge.perp_dot(plane[o0 as usize] - plane[e0 as usize]) > 0.0;
                let (a, b) = if turned { (e1, e0) } else { (e0, e1) };
                let v = [base + a, base + b, base + o0, base + o1];
                let k = strength.max(0.0) * edge.length() as f32;
                self.hinges.push(fold::crease(v, angle, k));
                continue;
            }
            // On the fold of a folded piece (one triangle on each half): the mean of the two.
            let bend = |t: usize| {
                let frame = frame_of_triangle(t);
                bend_stiffness(&bending(t), frame[e1 as usize] - frame[e0 as usize])
            };
            let stiffness = if mirrored[t0] == mirrored[t1] && added(t0).bend == added(t1).bend {
                bend(t0)
            } else {
                0.5 * (bend(t0) + bend(t1))
            };
            let weights = hinge_weights(
                [
                    plane[e0 as usize],
                    plane[e1 as usize],
                    plane[o0 as usize],
                    plane[o1 as usize],
                ],
                areas[t0] + areas[t1],
                stiffness,
            );
            self.hinges.push(Hinge {
                v: [base + e0, base + e1, base + o0, base + o1],
                w: weights.map(|w| w as f32),
            });
        }

        // The layer contacts of the flat folds (v2 ticket 23).
        for contact in contacts {
            let [a, b, c] = contact.triangle;
            let k = Contact::new(fabric, vertex_areas[contact.vertex as usize]).stiffness;
            let k = k * contact.strength;
            if contact.offset != 0.0 && k > 0.0 {
                self.hinges.push(Hinge {
                    v: [contact.vertex, a, b, c].map(|v| base + v),
                    w: [contact.weights[0], contact.weights[1], contact.offset, -k],
                });
            }
        }

        self.pieces.push(PieceSlots {
            piece: piece.piece,
            slots: (base..base + mesh.vertex_count() as u32).collect(),
            triangles: first_triangle..self.triangles.len() as u32,
            generation: piece.generation,
            layer: piece.layer,
        });
    }
}

/// The warp and the weft on the mirrored half of a folded piece (ticket 36): the mirror image of
/// the warp, and the mirror image of the weft turned back. The fabric is the same either way
/// round (its stretch, shear and bending do not change when the weft is turned back). Turned
/// back, a warp along the fold line keeps exactly the same frame on both halves: the warp is its
/// own image, and the weft (across the line) turned back is too.
pub fn mirrored_grain(mirror: &Mirror, warp: DVec2, weft: DVec2) -> (DVec2, DVec2) {
    let image = |v: DVec2| {
        let image = mirror.vector(Point::new(v.x, v.y));
        DVec2::new(image.x, image.y)
    };
    (image(warp), -image(weft))
}

/// The largest warp/weft bending ratio (and its inverse) that the hinges follow on an equilateral
/// lattice; beyond, [`bend_stiffness`] keeps the geometric mean and takes this ratio.
pub const BEND_RATIO: f64 = 9.0;

/// The bending stiffness of the hinge on an edge (N·m). `edge` is in the warp/weft frame; `c` is
/// `2u − 1`, `u` the warp share of the direction across it (1 for an edge along the weft, which
/// bends the warp threads).
///
/// A hinge does not see only the curvature across its edge (an equilateral hinge measures
/// `κ_along − 3 κ_across`), so the plain mix `bend_warp u + bend_weft (1 − u)` let the other
/// direction in (a weft cylinder stored up to `bend_warp / 3 + 2 bend_weft / 3`). With
/// `B = (Bw + Bf) / 2 + (Bw − Bf)(3c/2 − c³) + |Bw − Bf| (1 − c²)² (4c² − 1) / 3` a warp and a weft
/// cylinder store their plate energy exactly on an equilateral lattice at any grain angle. The
/// first two terms are ticket 25's share `u + 4u(1 − u)(2u − 1)`, which went below 0 beyond a
/// ratio of 5.8; the last term (ticket 32) is invisible to the cylinders on the lattice and keeps
/// the smallest stiffness at `(9 Bf − Bw) / 8` (for Bw ≥ Bf), the most that a stiffness per edge
/// can keep: on the lattice at grain 0 the weft cylinder already gets `Bw / 9` from the edges
/// along the weft. So no hinge goes below 0 up to a ratio of [`BEND_RATIO`]; beyond, the
/// stiffnesses keep their geometric mean at the ratio 9 (a cylinder off by `√(ratio / 9)`: 5 %
/// at 10, 49 % at 20). The mesher's edges spread about ±10° from the lattice directions, which
/// the leak's cancellation does not survive: on a meshed square (any grain angle, either way
/// round) the soft cylinder stores up to 1.14 × its plate energy at a ratio of 2, 1.34 × at 5,
/// 1.7 × at 10 and 2.4 × at 20 (`tests/lab.rs`; ticket 25's rule: 1.15, 1.42, 2.2 and 4.1 ×).
/// Near and above 9 the edges at 60° from the stiff direction have little or no stiffness, so a
/// fold along them is too cheap.
fn bend_stiffness(fabric: &Fabric, edge: DVec2) -> f64 {
    let d = edge.normalize_or_zero();
    // d = (along warp, along weft); the direction across the edge is (−d.y, d.x): u = d.y².
    let c = 2.0 * d.y * d.y - 1.0;
    let (warp, weft) = bend_pair(fabric.bend_warp as f64, fabric.bend_weft as f64);
    let odd = 1.5 * c - c * c * c;
    let even = (1.0 - c * c).powi(2) * (4.0 * c * c - 1.0) / 3.0;
    // Rounding only: the smallest value is (9 Bf − Bw) / 8 ≥ 0.
    (0.5 * (warp + weft) + (warp - weft) * odd + (warp - weft).abs() * even).max(0.0)
}

/// The warp and weft stiffnesses that the hinges use: the fabric's, or for a ratio beyond
/// [`BEND_RATIO`] the pair with the same geometric mean at that ratio.
fn bend_pair(warp: f64, weft: f64) -> (f64, f64) {
    let (warp, weft) = (warp.max(0.0), weft.max(0.0));
    if warp > BEND_RATIO * weft || weft > BEND_RATIO * warp {
        let mean = (warp * weft).sqrt();
        let k = BEND_RATIO.sqrt();
        if warp > weft {
            (mean * k, mean / k)
        } else {
            (mean / k, mean * k)
        }
    } else {
        (warp, weft)
    }
}

/// The weights of a hinge `[e0, e1, o0, o1]` (edge e0–e1, o0 opposite in the first triangle, o1
/// in the second), see [`Hinge`]: the cotangent weights `K` of Bergou et al. scaled by
/// `√(k / (A0 + A1))` (the first three; the fourth is minus their sum), then `1 / S²` with
/// `S = 2 |e| √(k / (A0 + A1))`. With this scale a mesh bent into a cylinder of radius R stores
/// `k / (2 R²)` joules per square metre, the plate energy (the paper's `3 / (A0 + A1)` is three
/// times that; see the test `bending_matches_the_plate_energy`).
pub(crate) fn hinge_weights([x0, x1, x2, x3]: [DVec2; 4], area: f64, stiffness: f64) -> [f64; 4] {
    let cot = |a: DVec2, b: DVec2| a.dot(b) / a.perp_dot(b).abs().max(1.0e-18);
    // Angles at x0 and x1 in the first (alpha, beta) and the second (gamma, delta) triangle.
    let alpha = cot(x1 - x0, x2 - x0);
    let beta = cot(x0 - x1, x2 - x1);
    let gamma = cot(x1 - x0, x3 - x0);
    let delta = cot(x0 - x1, x3 - x1);
    let scale2 = stiffness / area.max(1.0e-18);
    let edge2 = (x1 - x0).length_squared();
    if !(scale2 > 0.0 && edge2 > 0.0) {
        return [0.0; 4];
    }
    let scale = scale2.sqrt();
    [
        (beta + delta) * scale,
        (alpha + gamma) * scale,
        -(alpha + beta) * scale,
        1.0 / (4.0 * edge2 * scale2),
    ]
}

/// The slots on fold lines (v2 ticket 23) and the triangles at each, found once for a setup.
#[derive(Debug, Clone, Default)]
pub struct CreaseNormals {
    /// In slot order, with each slot's triangles in their order and the line's side of each.
    fans: Vec<(u32, Vec<(u32, usize)>)>,
}

impl CreaseNormals {
    pub fn new(setup: &ClothSetup) -> CreaseNormals {
        let mut fans: BTreeMap<u32, Vec<(u32, usize)>> = setup
            .crease_edges()
            .flatten()
            .map(|slot| (slot, Vec::new()))
            .collect();
        if !fans.is_empty() {
            for (t, triangle) in (0..).zip(&setup.triangles) {
                for k in 0..3 {
                    if let Some(fan) = fans.get_mut(&triangle.v[k]) {
                        fan.push((t, (triangle.v[3] >> k & 1) as usize));
                    }
                }
            }
        }
        CreaseNormals {
            fans: fans.into_iter().collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.fans.is_empty()
    }

    /// The two normals of each slot on a fold line at `positions`, one for each side of the
    /// line: an average over both lit the line with dark and bright nicks. As the GPU's
    /// `vertex_normals` makes them. `setup` is the one these are of.
    pub fn at<'a>(
        &'a self,
        setup: &'a ClothSetup,
        positions: &'a [Vec3],
    ) -> impl Iterator<Item = (u32, [Vec3; 2])> + 'a {
        self.fans.iter().map(move |(slot, fan)| {
            let mut sums = [Vec3::ZERO; 2];
            for &(t, side) in fan {
                let v = setup.triangles[t as usize].v;
                let [a, b, c] = [0, 1, 2].map(|k| positions[v[k] as usize]);
                sums[side] += (b - a).cross(c - a);
            }
            let [a, b] = sums.map(Vec3::try_normalize);
            let one = a.or(b).unwrap_or(Vec3::Z);
            (*slot, [a.unwrap_or(one), b.unwrap_or(one)])
        })
    }
}

/// A unit vector in one `f32` (v2 ticket 23: the second normal of a vertex on a fold line, in the
/// normal's w): octahedral, 12 bits a side, a whole number from 1 to 2^24 (0 is none). As
/// `pack_normal` in `solver.wgsl`; `viewport.wgsl` reads it back.
pub fn pack_normal(n: Vec3) -> f32 {
    let mut p = Vec2::new(n.x, n.y) / (n.x.abs() + n.y.abs() + n.z.abs());
    if n.z < 0.0 {
        let sign = |v: f32| if v >= 0.0 { 1.0 } else { -1.0 };
        p = Vec2::new((1.0 - p.y.abs()) * sign(p.x), (1.0 - p.x.abs()) * sign(p.y));
    }
    let q = |v: f32| ((v * 0.5 + 0.5).clamp(0.0, 1.0) * 4095.0 + 0.5).floor();
    q(p.x) * 4096.0 + q(p.y) + 1.0
}

/// Marks in the piece's `triangles` (slots from `base`) the corners on the fold line `line` (mesh
/// vertices, in order) whose triangle is to the line's left in the pattern (the second side).
fn mark_side(triangles: &mut [Triangle], mesh: &Mesh, base: u32, line: &[u32]) {
    let at = |v: u32| {
        let p = mesh.positions[v as usize];
        DVec2::new(p.x, p.y)
    };
    for (i, &v) in line.iter().enumerate() {
        let here = at(v);
        // The line's ways on and back from the vertex; past an end it goes straight on.
        let on = line.get(i + 1).map(|&u| at(u) - here);
        let back = i.checked_sub(1).map(|j| at(line[j]) - here);
        let (on, back) = match (on, back) {
            (Some(on), Some(back)) => (on, back),
            (Some(on), None) => (on, -on),
            (None, Some(back)) => (-back, back),
            (None, None) => continue,
        };
        let turn = |d: DVec2| {
            on.perp_dot(d)
                .atan2(on.dot(d))
                .rem_euclid(std::f64::consts::TAU)
        };
        for t in triangles.iter_mut() {
            let corners = [t.v[0], t.v[1], t.v[2]].map(|g| g - base);
            if let Some(k) = corners.iter().position(|&c| c == v) {
                let centre = corners.iter().map(|&c| at(c)).sum::<DVec2>() / 3.0;
                if turn(centre - here) < turn(back) {
                    t.v[3] |= 1 << k;
                }
            }
        }
    }
}

/// The adjacency of the slots (see the module docs).
fn adjacency(
    count: usize,
    triangles: &[Triangle],
    hinges: &[Hinge],
    springs: &[Spring],
) -> Vec<u32> {
    let mut lists: Vec<Vec<u32>> = vec![Vec::new(); count];
    for (t, triangle) in triangles.iter().enumerate() {
        for corner in 0..3 {
            lists[triangle.v[corner] as usize].push(entry(KIND_TRIANGLE, corner as u32, t as u32));
        }
    }
    for (h, hinge) in hinges.iter().enumerate() {
        for corner in 0..4 {
            lists[hinge.v[corner] as usize].push(entry(KIND_HINGE, corner as u32, h as u32));
        }
    }
    for (s, spring) in springs.iter().enumerate() {
        for (corner, &slot) in spring.slots().iter().enumerate() {
            lists[slot as usize].push(entry(KIND_SPRING, corner as u32, s as u32));
        }
    }
    let mut adjacency = Vec::with_capacity(count + 1 + lists.iter().map(Vec::len).sum::<usize>());
    let mut offset = (count + 1) as u32;
    for list in &lists {
        adjacency.push(offset);
        offset += list.len() as u32;
    }
    adjacency.push(offset);
    for list in lists {
        adjacency.extend(list);
    }
    adjacency
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hinge_has_the_stiffness_of_its_direction_and_none_below_zero_at_any_ratio() {
        // Across an edge along the weft the warp bends: Bw; along the warp, Bf. The smallest
        // stiffness, at 60° from the stiff direction, is (9 Bf − Bw) / 8 of the pair the hinges
        // use: 0 or more at any ratio, so the `max(0)` in `bend_stiffness` is only for rounding.
        for ratio in [0.05f64, 0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 9.0, 10.0, 20.0] {
            let fabric = Fabric {
                bend_warp: (1.0e-5 * ratio) as f32,
                bend_weft: 1.0e-5,
                ..Fabric::COTTON
            };
            let (warp, weft) = bend_pair(fabric.bend_warp as f64, fabric.bend_weft as f64);
            let scale = warp.max(weft);
            assert!((warp / weft - ratio.clamp(1.0 / BEND_RATIO, BEND_RATIO)).abs() < 1.0e-6);
            assert!(
                ((warp * weft).sqrt() / (fabric.bend_warp as f64 * 1.0e-5).sqrt() - 1.0).abs()
                    < 1.0e-6
            );
            let along_weft = bend_stiffness(&fabric, DVec2::Y);
            let along_warp = bend_stiffness(&fabric, DVec2::X);
            assert!((along_weft - warp).abs() < 1.0e-9 * scale, "{ratio}");
            assert!((along_warp - weft).abs() < 1.0e-9 * scale, "{ratio}");
            let lowest = (0..=720)
                .map(|i| {
                    let a = (i as f64 * 0.25).to_radians();
                    bend_stiffness(&fabric, DVec2::new(a.cos(), a.sin()))
                })
                .fold(f64::MAX, f64::min);
            let expected = (9.0 * warp.min(weft) - warp.max(weft)) / 8.0;
            assert!(expected >= -1.0e-12 * scale, "{ratio}: {expected}");
            assert!(
                (lowest - expected.max(0.0)).abs() < 1.0e-6 * scale,
                "{ratio}: {lowest}"
            );
        }
    }

    #[test]
    fn the_layers_of_a_turned_cloth_are_still_drawn_outward() {
        // A ring about the axis at (0, 0.02): each vertex lifted outward, as a skirt's layers.
        let around = |turn: f32| -> Vec<Vec3> {
            (0..8)
                .map(|i| {
                    let a = turn + i as f32 * std::f32::consts::FRAC_PI_4;
                    Vec3::new(0.15 * a.sin(), 1.0, 0.02 + 0.15 * a.cos())
                })
                .collect()
        };
        let positions = around(0.0);
        let setup = ClothSetup {
            covers: Vec::new(),
            lifts: (positions.iter())
                .map(|p| Vec3::new(p.x, 0.0, p.z - 0.02).normalize() * 0.003)
                .collect(),
            positions,
            ..ClothSetup::default()
        };
        // Dragged round: a quarter, a half and most of a turn.
        for turn in [0.0, 1.6, 3.1, -2.5] {
            let now = around(turn);
            for (drawn, p) in setup.drawn(&now).iter().zip(&now) {
                let out = Vec3::new(p.x, 0.0, p.z - 0.02).normalize() * 0.003;
                assert!(
                    (*drawn - *p - out).length() < 1.0e-5,
                    "turned by {turn}: lifted {} of {out}",
                    *drawn - *p
                );
            }
        }
    }
}
