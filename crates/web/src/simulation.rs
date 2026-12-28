//! The cloth simulation in the 3D view (ticket 13): the GPU solver of toile-sim on the shared
//! device; the viewport draws the solver's position and normal buffers as they are.
//!
//! The cloth is the pieces placed on the avatar (ticket 14): each starts where the 3D view shows
//! it (`ClothPiece::placed`, from `toile_engine::placed_positions`). The seams between them
//! (ticket 16, `toile_sim::cloth_seams`) sew them together; a sewn piece has no pins (the seams
//! and the body hold the garment), a piece with no seam to another placed piece hangs from its
//! two top corners (alone it would slide off the body). A piece without a placement stays out.
//! While the cloth is shown, the 3D view does not draw its pieces' placed preview (`simulates`).
//!
//! The cloth collides with the avatar and the floor (ticket 15): `bodyField()` makes the avatar's
//! signed distance field (in a worker: app/src/viewport/body-field.ts), `setBody(bytes)` gives
//! it to the canvas, and the cloth waits for it (`clothSync` says "body"). The avatar is the
//! canvas's (ticket 44, `avatar.rs`): the mannequin of the project's measurements once the worker
//! made it. A new avatar drops the field (it is the old avatar's): while the canvas shows another
//! avatar than the project's, or has no field, `clothSync` says "body"; a cloth built on another
//! avatar is built again ("rebuild"), at its first position on the new placement points, pushed
//! out of the new body.
//!
//! JavaScript runs the loop (app/src/viewport/simulation.svelte.ts): in each animation frame
//! `stepCloth()` (one frame of simulated time, only if the GPU finished the last one), then
//! `clothMotion()` (a motion reading comes back every few frames, without waiting) until it says
//! `atRest`. `clothSync(engine)` says when the meshes changed and `buildCloth(engine)` must run
//! again. The cloth state is not part of the project: nothing here is saved or undone.
//!
//! A collar (v2 ticket 21) is held by the drape, and its hanging part is laid on the draped
//! garment (`collar.rs`); `clothMotion()` says `atRest` only once it lies on the cloth at rest.
//!
//! Each piece has its fabric (ticket 18, `fabric.rs`): its project fabric or the default preset,
//! the warp and the weft from its grainline. A change of either keeps the cloth's state and goes
//! on with the new material (ticket 30, `clothSync` says "refabric"; `Reset`, a placement change
//! or a piece placed or removed builds the cloth from its first position); a change of the fabric
//! color only recolors it.
//!
//! Editing the pattern while the cloth simulates (ticket 19): when only the meshes of some pieces
//! changed (`clothSync` says "remesh"), `readClothState()` reads the cloth's state back from the
//! GPU once (the cloth does not step while the read is out), and the next `buildCloth(engine)`
//! builds the cloth from the new meshes and starts it from that state moved to them
//! (`toile_sim::carry_state`): the simulation goes on where the cloth is.
//!
//! Without WebGPU (ticket 41) the same cloth runs on the CPU, in the cloth worker that JavaScript
//! starts and gives with `setClothWorker` (`cpu_cloth.rs`, [`Cloth::Cpu`]); `clothSync` says
//! "body" until the canvas has one (`wantsClothWorker`). Everything else is the same.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use toile_engine::{Strip, Weight};

use glam::DVec2;
use js_sys::{Float32Array, Promise};
use serde::Serialize;
use toile_avatar::{Avatar, Measurements};
use toile_engine::geometry::Point;
use toile_engine::{
    DesignId, FabricProperties, InternalLineId, Message, Piece, PieceId, Placement, PleatId,
    PointId, SewnSeam,
};
use toile_mesher::MeshState;
use toile_sim::body::HEADER;
use toile_sim::gpu::{ClothPipelines, GpuCloth, Motion, RestWatch, vec3_positions, vec4_positions};
use toile_sim::{
    Body, Carried, ClothPiece, ClothSetup, ClothState, CpuSolver, Fabric, Moved, SimParams,
    add_piece_folds, carry_state, cloth_seams, fold::Folds, opens_seams, sew::seam_gaps,
    unpin_sewn,
};
use wasm_bindgen::prelude::*;

use crate::cloth::Cloth;
use crate::cloth_drag::ClothHand;
use crate::cloth_wire::decode_state;
use crate::collar::Collar;
use crate::cpu_cloth::{CpuCloth, WorkerLink};
use crate::drapes::{Drape, Made, nothing_kept, trimmed};
use crate::garment::Spots;
use crate::gpu::GpuShared;
use crate::outfit::{Below, Under, below, next_stamp, stamp_below};
use crate::studio::StudioDrape;
use crate::{Engine, ViewportCanvas, message_error, to_js};

#[wasm_bindgen(typescript_custom_section)]
const SIMULATION_TYPES: &'static str = r#"
/** The cloth after ViewportCanvas.buildCloth(). */
export interface ClothInfo {
  /** Simulated vertices and triangles (0: no piece has a mesh yet). */
  vertices: number;
  triangles: number;
  /** Graph colours: GPU dispatches per iteration. */
  colors: number;
  /** Pieces in the cloth: the pieces placed on the avatar that have a mesh. */
  pieces: number;
  /** Seams sewn in the cloth: those between two pieces of the cloth (ticket 16). */
  seams: number;
  /** Placed pieces left out because their mesh is being made, or cannot be made. */
  meshing: number;
  failed: number;
  /** The cloth went on from the state of the cloth before (ticket 19, after readClothState()), or null: it starts at its first position. */
  carried: ClothCarried | null;
}

/** How buildCloth() moved the state of the cloth before to the new meshes (ticket 19). */
export interface ClothCarried {
  /** Pieces whose mesh did not change: each vertex keeps its state. */
  kept: number;
  /** Pieces meshed again: the state is mapped through the pattern. */
  mapped: number;
  /** Their new vertices outside the old outline. */
  outside: number;
  /** Pieces new in the cloth: at their first position. */
  fresh: number;
}

/** "under" (v2 ticket 34): the design on screen is worn over another one, which has no drape yet (Engine.outfitWaits()). "switch" (v2 ticket 12): the cloth is another design's than the one on screen; keep its drape (keepDrape()), remove it and ask again. "current": the cloth is built from the current meshes and placements. "rebuild": call buildCloth(). "remesh" (ticket 19): only meshes changed; read the cloth's state (readClothState()), then call buildCloth() to go on from it. "refabric" (ticket 30): the same for a change of a piece's fabric or grainline (the mesh may change with it), of its layer or of the project's cloth collision (ticket 46). "meshing": wait, a mesh is being made. "body": wait, the canvas does not have the field of the avatar it shows yet (ViewportCanvas.setBody; ticket 44: the project's avatar), or, without WebGPU, a cloth worker that works (setClothWorker, ticket 41). */
export type ClothSync = "under" | "switch" | "current" | "rebuild" | "remesh" | "refabric" | "meshing" | "body";

/** Returned by ViewportCanvas.clothMotion(). */
export interface ClothMotion {
  /** Frames simulated since the start or the last reset. */
  frames: number;
  /** The last motion reading, m/s (null before the first). */
  rmsSpeed: number | null;
  maxSpeed: number | null;
  /** The cloth stays still: stop calling stepCloth(). */
  atRest: boolean;
  /** The cloth stopped: without WebGPU, the cloth worker failed (ticket 41; the console has why). */
  stopped: boolean;
  /** Without WebGPU (ticket 41): the cloth worker has all its steps out (two), and the frame that comes back wakes the view (setClothWorker's onFrame); no animation frame is needed until then. False with WebGPU. */
  waits: boolean;
  /** Without WebGPU: the CPU solver's mean time for one frame of this cloth, ms (frames 11 to 40; null before, and with WebGPU). */
  cpuFrameMs: number | null;
}
"#;

/// The simulation state of one 3D canvas.
#[derive(Debug, Default)]
pub(crate) struct Simulation {
    pipelines: Option<ClothPipelines>,
    /// The contacts of the last CPU reference run (tests, ticket 46).
    reference_contacts: std::cell::Cell<ReferenceContacts>,
    pub(crate) cloth: Option<Cloth>,
    /// The cloth worker without WebGPU (ticket 41, `cpu_cloth.rs`).
    link: Option<Rc<WorkerLink>>,
    rest: RestWatch,
    /// The solver's motion says that the cloth is at rest (its collar may still be on its way:
    /// [`Simulation::settled`]).
    at_rest: bool,
    /// The collar of the cloth (v2 ticket 21).
    collar: Option<Collar>,
    last: Option<Motion>,
    /// The pieces of the cloth, with what it was built from.
    built_from: Vec<Built>,
    /// The size that the cloth was built in ([`cloth_size`], v2 ticket 33).
    size: Option<String>,
    /// The sewn seams between those pieces when it was built (`seams_between`: a seam, a dart or a
    /// pleat added, deleted or flipped builds the cloth again).
    sewn: Vec<SewnSeam>,
    /// The avatar's collision field (ticket 15).
    body: BodyState,
    /// The measurements of the avatar the cloth was built on (ticket 44).
    built_avatar: Option<Measurements>,
    /// Whether the cloth was built with the project's cloth collision on (ticket 46).
    built_collision: bool,
    /// The pointer's pick and drag (ticket 17, `cloth_drag.rs`).
    pub(crate) hand: ClothHand,
    /// The handles and attach places on the cloth (v2 ticket 08, `garment.rs`).
    pub(crate) spots: Spots,
    /// The outline points of the cloth's pieces when it was built (ticket 19: a piece moved as a
    /// whole in 2D is found where it was).
    outlines: Vec<(PieceId, Vec<(PointId, Point)>)>,
    /// What the designs were made of when it was built (v2 ticket 04).
    made: Vec<Made>,
    /// The design of the cloth (v2 ticket 12).
    pub(crate) design: Option<DesignId>,
    /// Goes up when the cloth is built, reset or cleared: a state read before is not its state.
    epoch: u64,
    /// The inner garment that the cloth is draped over (v2 ticket 34, `outfit.rs`).
    pub(crate) under: Option<Rc<Under>>,
    /// The cloth's state read back for a re-mesh (ticket 19).
    carry: Rc<RefCell<Carry>>,
    /// What the cloth's design was made of at the build (`outfit::made_from`).
    of: u64,
    /// The body's field with the garment under the cloth on it (v2 ticket 34).
    under_field: Option<Arc<Body>>,
}

/// The most contacts of a CPU reference run ([`ViewportCanvas::cloth_reference_contacts`]).
#[derive(Debug, Default, Clone, Copy, Serialize)]
struct ReferenceContacts {
    found: usize,
    touching: usize,
}

/// The cloth's state on its way back from the GPU (ticket 19).
#[derive(Debug, Default)]
enum Carry {
    #[default]
    None,
    /// The read of the cloth of this epoch is out: the cloth does not step.
    Reading(u64),
    /// The bytes of the cloth of this epoch, until it steps again.
    Ready(u64, Vec<u8>),
}

/// Whether the cloth has a body to collide with.
#[derive(Debug, Default)]
enum BodyState {
    /// `setBody` was not called yet: the cloth waits.
    #[default]
    Waiting,
    /// The field of the avatar that the canvas shows (a new avatar drops it: ticket 44), and its
    /// bytes in JavaScript (`setBody`; the cloth worker gets a copy of them, ticket 41).
    Ready(Arc<Body>, js_sys::Uint8Array),
    /// No field (it could not be made): the cloth falls through the avatar.
    Without,
}

/// A piece of the cloth: its mesh generation, placement, fabric, warp, layer and folds when the
/// cloth was built (a change of any builds the cloth again).
#[derive(Debug, Clone, PartialEq)]
struct Built {
    piece: PieceId,
    generation: u64,
    placement: Placement,
    fabric: FabricProperties,
    warp: toile_engine::geometry::Point,
    /// Ticket 46.
    layer: u32,
    /// The elastics of its edges and lines (v2 ticket 37): another one goes on from the cloth's
    /// state with a new rest shape.
    elastic: Vec<toile_engine::ElasticBand>,
    /// v2 ticket 27: a change of it changes the cloth's stiffness.
    interfacing: (Option<Weight>, Vec<Strip>),
    /// The internal lines with a fold angle (v2 ticket 23). Another angle drapes the cloth again
    /// from its start: a flat fold starts folded, which a drape in another shape cannot go on to.
    folds: Vec<(InternalLineId, f64)>,
    /// The pressed pleats (v2 ticket 24), for the same reason.
    pressed: Vec<PleatId>,
}

/// The pressed pleats of a piece.
fn pressed_of(piece: &Piece) -> Vec<PleatId> {
    piece
        .pleats()
        .iter()
        .filter(|pleat| pleat.pressed())
        .map(|pleat| pleat.id())
        .collect()
}

/// The fold lines of the cloth's pieces (v2 ticket 23): their creases, and the folded start of the
/// flat folds that go across their piece. Not on a collar: it is held in its own shape round the
/// neck (v2 ticket 21), which a folded start would put back flat.
fn add_folds(core: &toile_engine::Engine, avatar: &Avatar, pieces: &mut [ClothPiece<'_>]) -> Folds {
    let mut folds = Folds::default();
    for (index, cloth) in pieces.iter_mut().enumerate() {
        if core.worn(cloth.piece).is_none()
            && let Some(piece) = core.piece(cloth.piece)
        {
            add_piece_folds(piece, avatar, index, cloth, &mut folds);
        }
    }
    folds
}

/// The fold lines of a piece and their angles.
fn folds_of(piece: &Piece) -> Vec<(InternalLineId, f64)> {
    piece
        .internal_lines()
        .iter()
        .filter(|line| line.fold_angle() != 0.0)
        .map(|line| (line.id(), line.fold_angle()))
        .collect()
}

impl Built {
    /// True if only the mesh differs (ticket 19: the cloth goes on from its state).
    fn same_but_mesh(&self, other: &Self) -> bool {
        self.same_but_material(other)
            && self.fabric == other.fabric
            && self.warp == other.warp
            && self.layer == other.layer
            && self.elastic == other.elastic
            && self.interfacing == other.interfacing
    }

    /// True if the cloth goes on from its state with this piece in place of `before`: the piece and
    /// its placement are the same, or its design was made again of the same template and details
    /// (`same_made`: v2 ticket 04; the template then gives a new placement, e.g. of a neckband when
    /// the body gets longer). A design made with another detail is another garment: it starts from
    /// its placement. `remade`: the piece has new points. Another fold angle never follows.
    fn follows(&self, before: &Self, remade: bool, same_made: bool) -> bool {
        self.piece == before.piece
            && self.folds == before.folds
            && self.pressed == before.pressed
            && if remade {
                same_made
            } else {
                self.placement == before.placement
            }
    }

    /// True if the piece and its placement are the same: its mesh, fabric, warp and layer may
    /// differ (ticket 30: the cloth goes on from its state with the new material; ticket 46: and
    /// the new layers).
    fn same_but_material(&self, other: &Self) -> bool {
        self.piece == other.piece && self.placement == other.placement
    }
}

impl Simulation {
    /// The canvas shows another avatar (ticket 44): its field is not this avatar's, and the cloth
    /// waits for the new one.
    pub(crate) fn forget_body(&mut self) {
        self.body = BodyState::Waiting;
    }

    /// True if the cloth has this piece (the 3D view then does not draw its placed preview).
    pub(crate) fn simulates(&self, piece: PieceId) -> bool {
        self.built_from.iter().any(|b| b.piece == piece)
    }

    /// True once the cloth is at rest, with its collar laid on it.
    pub(crate) fn settled(&self) -> bool {
        self.at_rest && self.collar.as_ref().is_none_or(Collar::done)
    }

    /// True while the cloth's state is being read for a re-mesh (ticket 19): the cloth must not
    /// step. A state that came back is dropped here: once the cloth steps it is not its state.
    fn holds(&self) -> bool {
        let mut carry = self.carry.borrow_mut();
        match *carry {
            Carry::Reading(epoch) if epoch == self.epoch => true,
            Carry::None => false,
            _ => {
                *carry = Carry::None;
                false
            }
        }
    }

    /// The system of the cloth, if there is one (ticket 18: its pieces' triangles get their
    /// fabric's color).
    /// Changes with each new, reset or cleared cloth.
    pub(crate) fn epoch(&self) -> u64 {
        self.epoch
    }

    pub(crate) fn cloth_setup(&self) -> Option<&ClothSetup> {
        self.cloth.as_ref().map(Cloth::setup)
    }

    /// The solver's pipelines on `device`, made at the first call.
    pub(crate) fn pipelines(&mut self, device: &wgpu::Device) -> Result<&ClothPipelines, JsError> {
        if self.pipelines.is_none() {
            self.pipelines =
                Some(ClothPipelines::new(device).map_err(|e| JsError::new(&e.to_string()))?);
        }
        Ok(self.pipelines.as_ref().expect("made above"))
    }
}

/// Reads `cloth` into `into`; resolves to true once it is there.
pub(crate) fn keep_state(cloth: &Cloth, gpu: &GpuShared, into: StudioDrape) -> Promise {
    if cloth.staging() {
        return nothing_kept();
    }
    let setup = trimmed(cloth.setup());
    let cpu = matches!(cloth, Cloth::Cpu(_));
    let read = cloth.read_state(gpu);
    wasm_bindgen_futures::future_to_promise(async move {
        let bytes = read
            .await
            .map_err(|e| JsError::new(&format!("Cannot read the cloth: {e}")))?;
        let Some(state) = parse_drape(&setup, cpu, &bytes).filter(|s| s.is_finite()) else {
            return Ok(JsValue::FALSE);
        };
        into.borrow_mut().replace((setup, state));
        Ok(JsValue::TRUE)
    })
}

/// The keys of the simulation's messages for the user (ticket 39: the app's catalogs have them).
pub(crate) const MESSAGE_KEYS: &[&str] = &["simulation.notReady"];

impl ViewportCanvas {
    /// A cloth of `setup` on this canvas's solver: the GPU with WebGPU, the cloth worker without
    /// (ticket 41). It starts at the setup's first positions, still, or goes on from `state`
    /// (ticket 19); the GPU makes the normals of that shape.
    pub(crate) fn new_cloth(
        &mut self,
        setup: ClothSetup,
        state: Option<&ClothState>,
        params: SimParams,
        link: Option<Rc<WorkerLink>>,
    ) -> Result<Cloth, JsValue> {
        if self.gpu.cpu_solver() {
            let link = link.ok_or_else(|| message_error(&Message::new("simulation.notReady")))?;
            // The setup collides with the canvas's field, if it has one.
            if let BodyState::Ready(body, field) = &self.sim.body {
                match &setup.body {
                    // The field with the inner garment on it (v2 ticket 34).
                    Some(other) if !Arc::ptr_eq(body, other) => {
                        let bytes = js_sys::Uint8Array::from(&other.to_bytes()[..]);
                        link.send_body(other, &bytes);
                    }
                    _ => link.send_body(body, field),
                }
            }
            let cloth = CpuCloth::new(&self.gpu, link, setup, params, state);
            return Ok(Cloth::Cpu(cloth));
        }
        let device = &self.gpu.device;
        let pipelines = self.sim.pipelines(device)?;
        let mut cloth = GpuCloth::new(device, pipelines, setup, params)
            .map_err(|e| JsError::new(&e.to_string()))?;
        match state {
            Some(state) => cloth.set_state(device, &self.gpu.queue, state),
            None => cloth.reset(device, &self.gpu.queue),
        }
        Ok(Cloth::Gpu(cloth))
    }

    /// The piece of `built` in the cloth, meshed by `mesh`; `None` if it has no place.
    fn cloth_piece<'a>(
        &self,
        core: &'a toile_engine::Engine,
        built: &Built,
        mesh: &'a toile_mesher::Mesh,
        generation: u64,
    ) -> Option<ClothPiece<'a>> {
        let piece = core.piece(built.piece)?;
        let mut cloth = ClothPiece::placed_in(core, piece.id(), mesh, generation, &self.avatar)?;
        cloth.fabric = Fabric::from(&built.fabric);
        Some(cloth)
    }

    /// The cloth's setup of `pieces`, with the project's seams, folds and collision, and the
    /// canvas's body; and the number of its seams.
    fn setup_of(
        &self,
        core: &toile_engine::Engine,
        pieces: Vec<ClothPiece<'_>>,
        inner: Option<&Drape>,
    ) -> (ClothSetup, usize, Option<(Under, Arc<Body>)>) {
        let mut seams = cloth_seams(core, &pieces);
        toile_sim::sew::free_gorge(core, &pieces, &mut seams);
        // A laid collar has a finer mesh of its own (v2 ticket 35).
        let refined = toile_sim::sew::refine_laid(core, &pieces, &mut seams);
        let mut pieces: Vec<ClothPiece<'_>> = pieces;
        for fine in &refined {
            let piece = &mut pieces[fine.piece];
            piece.mesh = &fine.mesh;
            piece.positions.clone_from(&fine.positions);
            piece.interfacing.clear();
        }
        unpin_sewn(&mut pieces, &seams);
        let mut folds = add_folds(core, &self.avatar, &mut pieces);
        // A pocket or a facing lies on the piece it is sewn to (v2 ticket 26).
        toile_sim::lay(core, &mut pieces, &seams, &mut folds);
        let mut setup = ClothSetup::folded(&pieces, &seams, &folds)
            .with_cloth_collision(core.cloth_collision())
            // A collar keeps its shape round the neck (v2 ticket 21).
            .with_held(|piece| core.worn(piece).is_some());
        // A lining must not show through the seams (v2 ticket 27).
        let lining = |id| core.piece(id).is_some_and(|piece| piece.is_lining());
        let mut under = None;
        if let BodyState::Ready(body, _) = &self.sim.body {
            // Over another garment (v2 ticket 34): the body with that one on it. Its lining is
            // inside it.
            under = inner.map(|drape| {
                let before = (self.sim.under.as_deref()).zip(self.sim.under_field.as_ref());
                Under::new(drape, body, &setup, before, |id| !lining(id))
            });
            let body = under.as_ref().map_or(body, |(_, field)| field);
            setup = setup.with_body(body.clone());
        }
        // A stretch knit is skin-tight: an opening shows as a light line along the seam, so its
        // seams are covered too (v2 ticket 37).
        let knit =
            |id| (core.piece_fabric(id)).is_some_and(|(fabric, _)| fabric.stretch_limit > 0.0);
        let lined = setup.pieces.iter().any(|piece| lining(piece.piece));
        if lined || setup.pieces.iter().any(|piece| knit(piece.piece)) {
            setup = setup.with_seam_covers(lining);
            if !lined {
                // Only the knit's seams: a woven garment beside it is drawn as before.
                let pieces = &setup.pieces;
                setup.covers.retain(|c| knit(pieces[c.0 as usize].piece));
            }
        }
        (setup, seams.len(), under)
    }

    /// The cloth's pieces meshed again with `scale` times their edge length, going on from
    /// `drape` (v2 ticket 32, `fine.rs`): the setup, the state to start from, and the collision
    /// field for a cloth worker. The design, its meshes and its cloth do not change.
    pub(crate) fn finer_cloth(
        &self,
        engine: &Engine,
        drape: (&ClothSetup, &ClothState),
        scale: f64,
    ) -> Result<(ClothSetup, ClothState), String> {
        let core = engine.core.borrow();
        // The size on the avatar (v2 ticket 33).
        let core = core.sized();
        let inputs =
            toile_mesher::mesh_inputs_scaled(core, &mut toile_mesher::SeamCounts::default(), scale);
        let mut meshes = Vec::with_capacity(self.sim.built_from.len());
        for built in &self.sim.built_from {
            let (_, input) = inputs
                .iter()
                .find(|(id, _)| *id == built.piece)
                .ok_or("A piece of the cloth is gone.")?;
            meshes.push(toile_mesher::mesh(input).map_err(|e| e.to_string())?);
        }
        let pieces = self
            .sim
            .built_from
            .iter()
            .zip(&meshes)
            .enumerate()
            // A generation of no other mesh: the state is moved over by the pattern.
            .filter_map(|(i, (built, mesh))| {
                self.cloth_piece(core, built, mesh, u64::MAX - i as u64)
            })
            .collect();
        let inner = self.sim.under.as_ref().map(|under| under.stamp);
        let drapes = engine.drapes.borrow();
        let inner = drapes.values().find(|d| Some(d.stamp) == inner);
        let (setup, _, _) = self.setup_of(core, pieces, inner);
        let (mut state, _) = carry_state(drape.0, drape.1, &setup, &[]);
        setup.put_back(&mut state);
        Ok((setup, state))
    }

    /// The cloth worker of the canvas, if it has one that works (without WebGPU, ticket 41).
    fn working_link(&self) -> Option<&Rc<WorkerLink>> {
        self.sim.link.as_ref().filter(|link| link.error().is_none())
    }

    /// Before each draw: the cloth's newest frame (on the CPU, ticket 41) goes into its mesh.
    pub(crate) fn update_cloth(&mut self) {
        if let Some(cloth) = &mut self.sim.cloth {
            cloth.before_draw(&self.gpu.queue);
        }
    }

    /// True on the CPU path (no WebGPU) while the canvas has no cloth worker that works.
    fn wants_cloth_worker(&self) -> bool {
        self.gpu.cpu_solver() && self.working_link().is_none()
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ClothInfo {
    vertices: usize,
    triangles: usize,
    colors: usize,
    pieces: usize,
    seams: usize,
    meshing: usize,
    failed: usize,
    carried: Option<ClothCarried>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ClothCarried {
    kept: usize,
    mapped: usize,
    outside: usize,
    fresh: usize,
}

impl From<Carried> for ClothCarried {
    fn from(c: Carried) -> Self {
        Self {
            kept: c.kept,
            mapped: c.mapped,
            outside: c.outside,
            fresh: c.fresh,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ClothMotion {
    frames: u64,
    rms_speed: Option<f32>,
    max_speed: Option<f32>,
    at_rest: bool,
    stopped: bool,
    waits: bool,
    cpu_frame_ms: Option<f64>,
}

/// The size of the garment where it is not the drawn pattern: a graded pattern in a size other
/// than its base. A template, a pattern without sizes and one that just got them are the drawn
/// pattern, so the cloth goes on.
fn cloth_size(table: Option<(&[String], usize, usize)>) -> Option<String> {
    let (names, base, shown) = table?;
    (shown != base).then(|| names[shown].clone())
}

/// The placed pieces with a current mesh, and the counts of the other placed pieces (meshing,
/// failed). Pieces without a placement are not simulated.
fn current_pieces(engine: &Engine) -> (Vec<Built>, usize, usize) {
    let core = engine.core.borrow();
    let mut meshes = engine.meshes.borrow_mut();
    meshes.sync(&core);
    let core = core.sized();
    let cache = &meshes.cache;
    let (mut list, mut meshing, mut failed) = (Vec::new(), 0, 0);
    for piece in core.pieces() {
        let id = piece.id();
        let Some(placement) = piece
            .placement()
            .filter(|p| toile_avatar::arrange::is_key(&p.point))
        else {
            continue;
        };
        if cache.current_mesh(id).is_some() {
            let (fabric, _) = core.piece_fabric(id).expect("the piece is in the project");
            list.push(Built {
                piece: id,
                generation: cache.generation(id),
                placement: placement.clone(),
                fabric,
                warp: piece.grainline().warp(),
                layer: piece.layer(),
                elastic: piece.elastic_bands(),
                interfacing: (
                    piece.interfacing(),
                    piece.interfaced_edges().copied().collect(),
                ),
                folds: folds_of(piece),
                pressed: pressed_of(piece),
            });
        } else if cache.state(id) == Some(MeshState::Failed) {
            failed += 1;
        } else {
            meshing += 1;
        }
    }
    (list, meshing, failed)
}

/// The outline points of the pieces of `list`.
fn outlines(
    engine: &toile_engine::Engine,
    list: &[Built],
) -> Vec<(PieceId, Vec<(PointId, Point)>)> {
    list.iter()
        .filter_map(|b| {
            let piece = engine.piece(b.piece)?;
            let points = piece
                .outline()
                .iter()
                .filter_map(|s| Some((s.start, piece.point(s.start)?)))
                .collect();
            Some((b.piece, points))
        })
        .collect()
}

/// True if the piece was made again between two outlines (a design's remake): none of its points
/// is an old one.
fn was_remade(old: &[(PointId, Point)], new: &[(PointId, Point)]) -> bool {
    !new.iter().any(|(id, _)| old.iter().any(|(o, _)| o == id))
}

/// Where the pattern of each piece went between two outlines: the pieces that did.
/// - A piece that keeps its points (an edit, ticket 19) moved as a whole if all its points moved
///   by the same step.
/// - A piece that was made again (a design's remake, v2 ticket 04: the same piece, new points in
///   the same order): [`Moved::remade`].
fn moved_pieces(
    before: &[(PieceId, Vec<(PointId, Point)>)],
    after: &[(PieceId, Vec<(PointId, Point)>)],
) -> Vec<(PieceId, Moved)> {
    after
        .iter()
        .filter_map(|(piece, points)| {
            let (_, old) = before.iter().find(|(p, _)| p == piece)?;
            let kept = points
                .iter()
                .all(|(id, _)| old.iter().any(|(o, _)| o == id));
            let moved = if kept {
                let mut step: Option<DVec2> = None;
                for (id, at) in points {
                    let (_, was) = old.iter().find(|(o, _)| o == id)?;
                    let d = DVec2::new(at.x - was.x, at.y - was.y);
                    match step {
                        None => step = Some(d),
                        Some(s) if s.distance(d) < 1.0e-6 => {}
                        Some(_) => return None,
                    }
                }
                Moved::Step(step?)
            } else {
                let places = |points: &[(PointId, Point)]| -> Vec<DVec2> {
                    points.iter().map(|(_, p)| DVec2::new(p.x, p.y)).collect()
                };
                Moved::remade(&places(old), &places(points))?
            };
            let stayed = matches!(&moved, Moved::Step(step) if step.length() <= 1.0e-6);
            (!stayed).then_some((*piece, moved))
        })
        .collect()
}

/// True if `new` are the seams `old` drafted again: the same seams (by origin) between the same
/// pieces, in the same order; the points they run between may be others (a design's remake, v2
/// ticket 04, makes new points; an edit can move a seam's end). The cloth then goes on from its
/// state: each spring that the change opened starts soft and closes again (`carry_state`).
fn same_seams_redrafted(old: &[SewnSeam], new: &[SewnSeam]) -> bool {
    old.len() == new.len()
        && old.iter().zip(new).all(|(a, b)| {
            a.origin == b.origin
                && a.a.piece == b.a.piece
                && a.b.piece == b.b.piece
                && a.a.mirrored == b.a.mirrored
                && a.b.mirrored == b.b.mirrored
                // Another fold starts from the placement: a drape cannot turn a facing inside.
                && a.fold == b.fold
        })
}

/// The state that a new cloth of `setup` goes on from: the old cloth's `state` moved to it
/// (`carry_state`), or `None` to start from its placement. A design made again (`remade`: another
/// size, or another body) starts from its placement if a collar is held round its neck (v2 ticket
/// 21: carried over, the cloth stays caught under the collar in folds, a man's L after a woman's
/// M), or if its seams would open wide.
fn carried_over(
    old: &ClothSetup,
    state: &ClothState,
    laid: &[[PieceId; 2]],
    setup: &ClothSetup,
    moved: &[(PieceId, Moved)],
    remade: bool,
) -> Option<(ClothState, Carried)> {
    if setup.is_empty() || remade && setup.has_held() || lays_anew(laid, setup, moved) {
        return None;
    }
    let (mut carried, how) = carry_state(old, state, setup, moved);
    setup.put_back(&mut carried);
    (!(remade && opens_seams(old, state, setup, &carried))).then_some((carried, how))
}

/// The pairs that a cloth of `setup` lays one over the other (v2 ticket 47), upper then lower.
pub(crate) fn laid_pairs(setup: &ClothSetup) -> Vec<[PieceId; 2]> {
    if !setup.stages() {
        return Vec::new();
    }
    let id = |i: u32| setup.pieces[i as usize].piece;
    setup.staged_pairs().map(|p| [id(p[0]), id(p[1])]).collect()
}

/// True if the new cloth has a piece to lay over another one that the old cloth did not lay
/// (`before`: its [`laid_pairs`]), or that has a new place (v2 ticket 47): it drapes from its
/// first positions, in two stages.
fn lays_anew(before: &[[PieceId; 2]], setup: &ClothSetup, moved: &[(PieceId, Moved)]) -> bool {
    laid_pairs(setup)
        .iter()
        .any(|pair| !before.contains(pair) || moved.iter().any(|(id, _)| pair.contains(id)))
}

/// The state in the bytes of a cloth read, on the GPU or (`cpu`) from the cloth worker.
fn parse_drape(setup: &ClothSetup, cpu: bool, bytes: &[u8]) -> Option<ClothState> {
    if cpu {
        decode_state(bytes).ok().filter(|s| s.fits(setup))
    } else {
        toile_sim::gpu::parse_state(setup, bytes)
    }
}

/// The sewn seams (`Engine::sewn_seams`) whose two sides are on pieces of `list`: the project's,
/// the mirrors (ticket 36: a fold set or cleared sews or unpicks them), the darts and pleats
/// (ticket 47: one added or deleted builds the cloth again; one moved or resized only meshes its
/// piece again).
fn seams_between(engine: &Engine, list: &[Built]) -> Vec<SewnSeam> {
    let has = |piece: PieceId| list.iter().any(|b| b.piece == piece);
    engine
        .core
        .borrow()
        .sewn_seams()
        .into_iter()
        .filter(|s| has(s.a.piece) && has(s.b.piece))
        .collect()
}

#[wasm_bindgen]
impl ViewportCanvas {
    /// Builds the cloth from the placed pieces' current meshes and shows it at its first
    /// position: where the arrangement put each piece, sewn by the seams between them (ticket
    /// 16); a piece with no seam to another is pinned at its two top corners. Pieces without a
    /// placement or a current mesh are left out. Throws an `Error` if there is no solver: with the
    /// message `simulation.notReady` for the user (`key`, ticket 39) while the canvas has no cloth
    /// worker (ticket 41), else (this GPU cannot run the solver) with a text for the console.
    ///
    /// After `readClothState()` (ticket 19), the new cloth starts from the old cloth's state moved
    /// to the new meshes instead (`carried` in the result), running or paused as it was; Reset
    /// still goes back to the first position.
    #[wasm_bindgen(js_name = buildCloth, unchecked_return_type = "ClothInfo")]
    pub fn build_cloth(&mut self, engine: &Engine) -> Result<JsValue, JsValue> {
        let (built_from, meshing, failed) = current_pieces(engine);
        let sewn = seams_between(engine, &built_from);
        // The old cloth's state, if it was read for this build (ticket 19).
        let mut carry = match std::mem::take(&mut *self.sim.carry.borrow_mut()) {
            Carry::Ready(epoch, bytes) if epoch == self.sim.epoch => {
                self.sim.cloth.as_ref().and_then(|cloth| {
                    let state = cloth.parse_state(&bytes)?;
                    Some((cloth.setup().clone(), state, laid_pairs(cloth.setup())))
                })
            }
            _ => None,
        };
        let shown = engine.core.borrow().shown_design();
        // Over another garment (v2 ticket 34): its drape's stamp.
        let under_stamp = shown.and_then(|design| {
            let core = engine.core.borrow();
            let avatar = self.avatar.measurements();
            stamp_below(&core, &engine.drapes.borrow(), design, &avatar)
        });
        // The size of the cloth that may be carried on.
        let mut carried_size = self.sim.size.clone();
        let mut old_outlines = std::mem::take(&mut self.sim.outlines);
        // Without a cloth, in a project of several designs: the cloth goes on from the design's
        // last drape (v2 ticket 12), if it is the same garment on a body of the same kind.
        if self.sim.cloth.is_none()
            && engine.design_count() > 1
            && let Some(id) = shown
            && let Some(drape) = engine.drapes.borrow().get(&id)
            && drape.made == engine.core.borrow().designs_made_of()
            && drape.body.kind == self.avatar.measurements().kind
            // Draped over the same garment: else it may be inside the new one.
            && drape.over.as_ref().map(|u| u.stamp) == under_stamp
        {
            carry = Some((drape.setup.clone(), drape.state.clone(), drape.laid.clone()));
            old_outlines.clone_from(&drape.outlines);
            carried_size.clone_from(&drape.size);
        }
        // Another size of a graded pattern (v2 ticket 33): from its placement. Carried over,
        // the seams of a much larger or smaller size stay open.
        let size = cloth_size(engine.core.borrow().size_table());
        if carried_size != size {
            carry = None;
        }
        // Another garment under it: from its placement, outside that one.
        if self.sim.cloth.is_some() && self.sim.under.as_ref().map(|u| u.stamp) != under_stamp {
            carry = None;
        }
        let new_outlines = outlines(engine.core.borrow().sized(), &built_from);
        let moved = moved_pieces(&old_outlines, &new_outlines);
        let remade = new_outlines.iter().any(|(piece, points)| {
            let before = old_outlines.iter().find(|(p, _)| p == piece);
            before.is_some_and(|(_, old)| was_remade(old, points))
        });
        let core = engine.core.borrow();
        let core = core.sized();
        let meshes = engine.meshes.borrow();
        let cache = &meshes.cache;
        let pieces: Vec<ClothPiece<'_>> = built_from
            .iter()
            .filter_map(|built| {
                let mesh = cache.current_mesh(built.piece)?;
                self.cloth_piece(core, built, mesh, built.generation)
            })
            .collect();
        debug_assert_eq!(pieces.len(), built_from.len());
        // The project's cloth collision off (ticket 46): the cloth collides with the body only,
        // and its layers do not move it.
        let collision = core.cloth_collision();
        crate::outfit::forget_stale(&engine.core.borrow(), &mut engine.drapes.borrow_mut());
        let drapes = engine.drapes.borrow();
        let inner = drapes.values().find(|d| Some(d.stamp) == under_stamp);
        let (setup, seams, under) = self.setup_of(core, pieces, inner);
        drop((drapes, meshes));
        let staging = self.sim.cloth.as_ref().is_some_and(Cloth::staging);

        self.clear_cloth();
        let (under, field) = under.unzip();
        self.sim.under = under.map(Rc::new);
        self.sim.under_field = field;
        self.sim.built_from = built_from;
        self.sim.size = size;
        self.sim.of = shown.map_or(0, |id| crate::outfit::made_from(&engine.core.borrow(), id));
        self.sim.built_avatar = Some(self.avatar.measurements());
        self.sim.built_collision = collision;
        self.sim.sewn = sewn;
        self.sim.outlines = new_outlines;
        self.sim.made = engine.core.borrow().designs_made_of();
        self.sim.design = shown;
        self.placed.invalidate();
        // A collar's hanging part is laid on the garment (v2 ticket 21).
        let mut collar = {
            let core = engine.core.borrow();
            Collar::new(&setup, core.sized())
        };
        let afresh = engine.core.borrow().remakes_from_placement();
        let carried =
            carry
                .filter(|_| !staging && !(remade && afresh))
                .and_then(|(old, state, laid)| {
                    carried_over(&old, &state, &laid, &setup, &moved, remade)
                });
        let mut info = ClothInfo {
            vertices: setup.vertex_count(),
            triangles: setup.triangle_count(),
            colors: setup.colors.len(),
            pieces: setup.pieces.len(),
            seams,
            meshing,
            failed,
            carried: None,
        };
        if !setup.is_empty() {
            let mut carried = carried.filter(|(state, _)| state.is_finite());
            if let (Some(collar), Some((state, _))) = (&mut collar, &mut carried) {
                collar.lay_on(&mut state.positions);
            }
            let uvs = crate::look::cloth_uvs(engine.core.borrow().sized(), &setup);
            let spots = {
                let core = engine.core.borrow();
                let core = core.sized();
                let positions = carried
                    .as_ref()
                    .map_or(&setup.positions, |(state, _)| &state.positions);
                Spots::new(core, &setup, positions, |piece| {
                    Some(core.arrangement_of(piece, &self.avatar)?.normal)
                })
            };
            let link = self.working_link().cloned();
            let state = carried.as_ref().map(|(state, _)| state);
            let cloth = self.new_cloth(setup, state, SimParams::INTERACTIVE, link)?;
            self.sim.spots = spots;
            info.carried = carried.map(|(_, carried)| carried.into());
            self.renderer
                .set_cloth(&self.gpu.device, Some(cloth.buffers()), self.palette.cloth);
            self.renderer
                .set_cloth_uvs(&self.gpu.device, &self.gpu.queue, &uvs);
            self.sim.cloth = Some(cloth);
            self.sim.collar = collar;
        }
        Ok(to_js(&info)?)
    }

    /// True while the cloth is in the first stage of a staged drape (v2 ticket 47): no drape of
    /// it is kept.
    #[wasm_bindgen(getter, js_name = clothStaging)]
    pub fn cloth_staging(&self) -> bool {
        self.sim.cloth.as_ref().is_some_and(Cloth::staging)
    }

    /// Whether the cloth matches the pieces' meshes (see `ClothSync`).
    #[wasm_bindgen(js_name = clothSync, unchecked_return_type = "ClothSync")]
    pub fn cloth_sync(&self, engine: &Engine) -> String {
        // The cloth of another design than the one on screen (v2 ticket 12).
        if self.sim.cloth.is_some() && self.sim.design != engine.core.borrow().shown_design() {
            return "switch".to_owned();
        }
        let (list, meshing, _) = current_pieces(engine);
        let avatar = self.avatar.measurements();
        // The garment under it (v2 ticket 34): it drapes first, and another drape of it builds
        // the cloth again.
        let mut under_changed = false;
        {
            let core = engine.core.borrow();
            let drapes = engine.drapes.borrow();
            if let Some(design) = core.shown_design()
                && !matches!(self.sim.body, BodyState::Waiting)
            {
                let now = match below(&core, &drapes, design, &core.mannequin()) {
                    Below::Waits(_) if meshing == 0 => return "under".to_owned(),
                    Below::Waits(_) => None,
                    Below::Nothing => Some(None),
                    Below::Drape(inner) => Some(drapes.get(&inner).map(|d| d.stamp)),
                };
                under_changed = now.is_some_and(|now| {
                    self.sim.cloth.is_some() && self.sim.under.as_ref().map(|u| u.stamp) != now
                });
            }
        }
        // The canvas shows the avatar of the project's measurements, and has its field.
        let project = engine.core.borrow().mannequin();
        let same_avatar = self.sim.cloth.is_none() || self.sim.built_avatar == Some(avatar);
        let same_collision = self.sim.cloth.is_none()
            || self.sim.built_collision == engine.core.borrow().cloth_collision();
        let core = engine.core.borrow();
        let now = outlines(core.sized(), &list);
        let same_made = core.designs_made_of() == self.sim.made;
        drop(core);
        let remade = |piece: PieceId| {
            let of = |list: &[(PieceId, Vec<(PointId, Point)>)]| {
                list.iter().position(|(p, _)| *p == piece)
            };
            match (of(&self.sim.outlines), of(&now)) {
                (Some(a), Some(b)) => was_remade(&self.sim.outlines[a].1, &now[b].1),
                _ => false,
            }
        };
        let sewn = seams_between(engine, &list);
        let same_seams = sewn == self.sim.sewn;
        // The same seams, perhaps between other points (v2 ticket 04: a design made again).
        let seams_follow = same_seams || same_seams_redrafted(&self.sim.sewn, &sewn);
        let same_pieces = self.sim.cloth.is_some()
            && seams_follow
            && list.len() == self.sim.built_from.len()
            && list
                .iter()
                .zip(&self.sim.built_from)
                .all(|(a, b)| a.follows(b, remade(a.piece), same_made));
        // A woman's drape on a man's body never closed its seams.
        let same_kind = self.sim.built_avatar.is_none_or(|b| b.kind == avatar.kind);
        if meshing > 0 {
            "meshing"
        } else if !project.same_body(&avatar)
            || matches!(self.sim.body, BodyState::Waiting)
            || self.wants_cloth_worker()
        {
            "body"
        } else if under_changed || !same_avatar && !(same_pieces && same_kind) {
            "rebuild"
        } else if !same_avatar {
            // Another avatar under the same garment (v2 ticket 04: a design's size sets the
            // avatar's measurements): the cloth goes on from its state, pushed out of the new body.
            "refabric"
        } else if list == self.sim.built_from && same_seams && same_collision {
            "current"
        } else if same_pieces
            && same_collision
            && list
                .iter()
                .zip(&self.sim.built_from)
                .all(|(a, b)| a.same_but_mesh(b))
        {
            // The same pieces, placements, fabrics and seams: only meshes changed (ticket 19), or
            // a design made its pieces again (v2 ticket 04; the seams between other points).
            "remesh"
        } else if same_pieces {
            // The same pieces, placements and seams: a fabric, a grainline, a layer or the cloth
            // collision changed, perhaps with a mesh too (tickets 30 and 46). The cloth goes on
            // from its state the same way.
            "refabric"
        } else {
            "rebuild"
        }
        .to_owned()
    }

    /// Keeps the cloth as the drape of its design (v2 ticket 12, `drapes.rs`): one read of its
    /// state, without waiting. The cloth may be removed or built again as soon as this returns.
    /// Resolves to true when the drape is kept, false if there is no cloth of a design.
    #[wasm_bindgen(js_name = keepDrape, unchecked_return_type = "Promise<boolean>")]
    pub fn keep_drape(&mut self, engine: &Engine) -> Promise {
        let (Some(cloth), Some(design), Some(body)) =
            (&self.sim.cloth, self.sim.design, self.sim.built_avatar)
        else {
            return nothing_kept();
        };
        if cloth.staging() {
            return nothing_kept();
        }
        let setup = trimmed(cloth.setup());
        let laid = laid_pairs(cloth.setup());
        let cpu = matches!(cloth, Cloth::Cpu(_));
        let read = cloth.read_state(&self.gpu);
        let outlines = self.sim.outlines.clone();
        let made = self.sim.made.clone();
        let size = self.sim.size.clone();
        let settled = self.sim.settled();
        let of = self.sim.of;
        let over = self.sim.under.clone();
        let drapes = engine.drapes.clone();
        // A project opened meanwhile has other designs.
        let core = engine.core.clone();
        let project = core.borrow().generation();
        wasm_bindgen_futures::future_to_promise(async move {
            let bytes = read
                .await
                .map_err(|e| JsError::new(&format!("Cannot read the cloth: {e}")))?;
            let state = parse_drape(&setup, cpu, &bytes);
            let Some(state) = state.filter(|s| s.is_finite()) else {
                return Ok(JsValue::FALSE);
            };
            if core.borrow().generation() != project {
                return Ok(JsValue::FALSE);
            }
            let drape = Drape {
                setup,
                laid,
                state,
                outlines,
                made,
                size,
                body,
                settled,
                of,
                stamp: next_stamp(),
                over,
                covered: Default::default(),
            };
            crate::outfit::keep(&mut drapes.borrow_mut(), design, drape);
            Ok(JsValue::TRUE)
        })
    }

    /// Reads the cloth as it is into `into`, for the final pictures (v2 ticket 32, `studio.rs`).
    pub(crate) fn keep_cloth(&self, into: StudioDrape) -> Promise {
        match &self.sim.cloth {
            Some(cloth) => keep_state(cloth, &self.gpu, into),
            None => Promise::resolve(&JsValue::FALSE),
        }
    }

    /// Reads the cloth's state back from the GPU for a re-mesh (ticket 19): one copy, mapped
    /// without waiting. The cloth does not step until the next `buildCloth`, which starts the new
    /// cloth from it, or until the cloth is reset or removed. Resolves to true when the state is
    /// back, false if there is no cloth or it was reset, built again or removed meanwhile.
    #[wasm_bindgen(js_name = readClothState, unchecked_return_type = "Promise<boolean>")]
    pub fn read_cloth_state(&mut self) -> Promise {
        let Some(cloth) = &self.sim.cloth else {
            return Promise::resolve(&JsValue::FALSE);
        };
        let read = cloth.read_state(&self.gpu);
        let epoch = self.sim.epoch;
        let carry = self.sim.carry.clone();
        *carry.borrow_mut() = Carry::Reading(epoch);
        wasm_bindgen_futures::future_to_promise(async move {
            let result = read.await;
            let mut carry = carry.borrow_mut();
            if !matches!(*carry, Carry::Reading(e) if e == epoch) {
                return Ok(JsValue::FALSE);
            }
            match result {
                Ok(bytes) => {
                    *carry = Carry::Ready(epoch, bytes);
                    Ok(JsValue::TRUE)
                }
                Err(e) => {
                    *carry = Carry::None;
                    Err(JsError::new(&format!("Cannot read the cloth: {e}")).into())
                }
            }
        })
    }

    /// Sets the avatar's collision field (ticket 15): the bytes of `bodyField(shape)` for the
    /// avatar that the canvas shows (ticket 44: `setAvatar`; another avatar drops the field), or
    /// `undefined` if it could not be made (then the cloth does not collide). The cloth waits for
    /// it (`clothSync` says "body" until then). Throws an `Error` if the bytes are not a field;
    /// then nothing changes.
    #[wasm_bindgen(js_name = setBody)]
    pub fn set_body(&mut self, field: Option<js_sys::Uint8Array>) -> Result<(), JsError> {
        self.sim.body = match field {
            Some(bytes) => BodyState::Ready(Arc::new(body_of(&bytes)?), bytes),
            None => BodyState::Without,
        };
        Ok(())
    }

    /// Without WebGPU (ticket 41): true while the canvas needs a cloth worker (none yet, or it
    /// stopped). Start `app/src/viewport/cloth-worker.ts`, give it the engine module, then call
    /// `setClothWorker`.
    #[wasm_bindgen(getter, js_name = wantsClothWorker)]
    pub fn wants_cloth_worker_js(&self) -> bool {
        self.wants_cloth_worker()
    }

    /// Gives the canvas its cloth worker (ticket 41; without WebGPU only): a `Worker` running
    /// `cloth-worker.ts` that has the engine module. The canvas takes its messages and stops it
    /// when the canvas is freed or gets another. `onFrame` is called when a frame of the cloth
    /// comes back (draw then). A cloth on the worker before is removed.
    #[wasm_bindgen(js_name = setClothWorker)]
    pub fn set_cloth_worker(
        &mut self,
        worker: web_sys::Worker,
        on_frame: Option<js_sys::Function>,
    ) {
        if self.sim.cloth.is_some() {
            self.clear_cloth();
        }
        self.sim.link = Some(Rc::new(WorkerLink::new(worker, on_frame)));
    }

    /// Removes the cloth.
    #[wasm_bindgen(js_name = clearCloth)]
    pub fn clear_cloth(&mut self) {
        // On the CPU the worker lets its solver go (`CpuCloth`'s drop).
        self.sim.cloth = None;
        self.sim.collar = None;
        self.sim.built_avatar = None;
        self.sim.sewn.clear();
        self.sim.outlines.clear();
        self.sim.made.clear();
        self.sim.design = None;
        self.sim.epoch += 1;
        *self.sim.carry.borrow_mut() = Carry::None;
        self.sim.hand = ClothHand::default();
        self.sim.spots = Spots::default();
        if !self.sim.built_from.is_empty() {
            self.sim.built_from.clear();
            self.placed.invalidate();
        }
        self.sim.under = None;
        self.sim.under_field = None;
        self.under_covered = None;
        self.sim.rest.clear();
        self.sim.at_rest = false;
        self.sim.last = None;
        self.renderer
            .set_cloth(&self.gpu.device, None, self.palette.cloth);
    }

    #[wasm_bindgen(getter, js_name = hasCloth)]
    pub fn has_cloth(&self) -> bool {
        self.sim.cloth.is_some()
    }

    /// Simulates one frame (1/60 s) if the GPU finished the last one; returns true if it did, or
    /// if the cloth's collar moved. Draw with `render()` after it.
    #[wasm_bindgen(js_name = stepCloth)]
    ///
    /// Without WebGPU (ticket 41) it takes the frame that came back from the cloth worker, if one
    /// did (true: draw it), and sends the next step unless two are out.
    pub fn step_cloth(&mut self) -> bool {
        let holds = self.sim.holds();
        let at_rest = self.sim.at_rest;
        let Some(cloth) = &mut self.sim.cloth else {
            return false;
        };
        // At rest the cloth is still stepped for while its collar goes to its place.
        let stepped = !at_rest && cloth.advance(&self.gpu, holds);
        let laid = !holds
            && self
                .sim
                .collar
                .as_mut()
                .is_some_and(|collar| collar.advance(cloth, &self.gpu, at_rest, stepped));
        if stepped || laid {
            self.sim.spots.follow(cloth, &self.gpu);
        }
        stepped || laid
    }

    /// The cloth's frame count and the last motion reading (it picks up a reading that came
    /// back; never waits).
    #[wasm_bindgen(js_name = clothMotion, unchecked_return_type = "ClothMotion")]
    pub fn cloth_motion(&mut self) -> Result<JsValue, JsError> {
        let sim = &mut self.sim;
        let Some(cloth) = &mut sim.cloth else {
            return to_js(&ClothMotion {
                frames: 0,
                rms_speed: None,
                max_speed: None,
                at_rest: false,
                stopped: false,
                waits: false,
                cpu_frame_ms: None,
            });
        };
        let frame_time = cloth.params().frame_time;
        cloth.motions(|motion| {
            sim.at_rest = sim.rest.observe(&motion, frame_time);
            sim.last = Some(motion);
        });
        let error = cloth.error();
        if let Some(e) = &error {
            crate::console_error(&format!("The cloth worker stopped: {e}"));
        }
        let frames = cloth.frames();
        let waits = cloth.waits();
        let cpu_frame_ms = cloth.frame_ms();
        to_js(&ClothMotion {
            frames,
            rms_speed: sim.last.map(|m| m.rms_speed),
            max_speed: sim.last.map(|m| m.max_speed),
            at_rest: sim.settled(),
            stopped: error.is_some(),
            waits,
            cpu_frame_ms,
        })
    }

    /// Simulate again after the cloth came to rest (it stops again when it is still).
    #[wasm_bindgen(js_name = wakeCloth)]
    pub fn wake_cloth(&mut self) {
        self.sim.rest.clear();
        self.sim.at_rest = false;
    }

    /// Puts the cloth back at its first position, still. A drag stays (the pointer still holds
    /// the vertex).
    #[wasm_bindgen(js_name = resetCloth)]
    pub fn reset_cloth(&mut self) {
        self.wake_cloth();
        self.sim.last = None;
        self.sim.hand.drop_pick();
        self.sim.epoch += 1;
        *self.sim.carry.borrow_mut() = Carry::None;
        if let Some(cloth) = &mut self.sim.cloth {
            cloth.reset(&self.gpu);
        }
        if let Some(collar) = &mut self.sim.collar {
            collar.reset();
        }
    }

    // ---- For tests only (the browser test's GPU vs CPU check and timing); not used by the UI.

    /// Simulates `frames` frames in one submit, whether or not the GPU is busy (tests).
    #[wasm_bindgen(js_name = stepClothFrames)]
    pub fn step_cloth_frames(&mut self, frames: u32) {
        if self.sim.holds() {
            return;
        }
        if let Some(cloth) = &mut self.sim.cloth {
            cloth.step(&self.gpu, frames);
        }
    }

    /// Reads the GPU positions back (tests): `vec4` per slot (x, y, z, 1), metres. It resolves
    /// when all the work submitted before is done.
    #[wasm_bindgen(js_name = readClothPositions, unchecked_return_type = "Promise<Float32Array>")]
    pub fn read_cloth_positions(&self) -> Promise {
        let Some(cloth) = &self.sim.cloth else {
            return Promise::resolve(&JsValue::from(Float32Array::new_with_length(0)));
        };
        let read = cloth.read_positions(&self.gpu);
        wasm_bindgen_futures::future_to_promise(async move {
            let bytes = read
                .await
                .map_err(|e| JsError::new(&format!("Cannot read the cloth: {e}")))?;
            let floats: Vec<f32> = bytemuck::pod_collect_to_vec(&bytes);
            Ok(Float32Array::from(&floats[..]).into())
        })
    }

    /// Runs the CPU reference from the cloth's first position for `frames` frames, with the
    /// cloth's drag (tests): positions like `readClothPositions`. `clothReferenceContacts()` then
    /// has the run's contacts (ticket 46).
    #[wasm_bindgen(js_name = clothReference)]
    pub fn cloth_reference(&self, frames: u32) -> Float32Array {
        let mut most = ReferenceContacts::default();
        let Some(cloth) = &self.sim.cloth else {
            self.sim.reference_contacts.set(most);
            return Float32Array::new_with_length(0);
        };
        let mut solver = CpuSolver::new(cloth.setup().clone(), *cloth.params());
        solver.set_drag(cloth.drag().cloned());
        for _ in 0..frames {
            solver.frame();
            if let Some(c) = solver.contacts() {
                most.found = most.found.max(c.count());
                most.touching = most
                    .touching
                    .max(c.touching(&solver.x, &solver.setup().contacts));
            }
        }
        self.sim.reference_contacts.set(most);
        Float32Array::from(bytemuck::cast_slice::<[f32; 4], f32>(&vec4_positions(
            &solver.x,
        )))
    }

    /// The contacts of the cloth with itself in the last `clothReference` run (tests, ticket 46):
    /// the most found in a frame (`found`, each contact once per slot that has it in its list)
    /// and the most of them that push at the end of a frame (`touching`, closer than their
    /// contact distance); 0 if it does not collide with itself.
    #[wasm_bindgen(js_name = clothReferenceContacts, unchecked_return_type = "{ found: number; touching: number }")]
    pub fn cloth_reference_contacts(&self) -> Result<JsValue, JsError> {
        to_js(&self.sim.reference_contacts.get())
    }

    /// The gap of each seam spring at `positions` (as `readClothPositions`; tests): the distance
    /// between its two sewn points, metres. Empty without a cloth or without seams.
    #[wasm_bindgen(js_name = clothSeamGaps)]
    pub fn cloth_seam_gaps(&self, positions: &[f32]) -> Float32Array {
        let Some(cloth) = &self.sim.cloth else {
            return Float32Array::new_with_length(0);
        };
        let x = vec3_positions(bytemuck::cast_slice(positions));
        let setup = cloth.setup();
        if x.len() != setup.vertex_count() {
            return Float32Array::new_with_length(0);
        }
        let gaps: Vec<f32> = seam_gaps(setup, &x).collect();
        Float32Array::from(&gaps[..])
    }

    /// Where each slot is in the pattern (tests, ticket 19): its pattern x and y (mm) and its
    /// piece's index in the cloth, 3 numbers per slot. Empty without a cloth.
    #[wasm_bindgen(js_name = clothSlots)]
    pub fn cloth_slots(&self) -> Float32Array {
        let Some(cloth) = &self.sim.cloth else {
            return Float32Array::new_with_length(0);
        };
        let setup = cloth.setup();
        let mut floats = vec![0.0f32; setup.vertex_count() * 3];
        for (index, piece) in setup.pieces.iter().enumerate() {
            for &slot in &piece.slots {
                let [x, y] = setup.pattern[slot as usize];
                floats[slot as usize * 3..slot as usize * 3 + 3].copy_from_slice(&[
                    x,
                    y,
                    index as f32,
                ]);
            }
        }
        Float32Array::from(&floats[..])
    }

    /// The most that the cloth's collar at `positions` (as `readClothPositions`; tests) is from
    /// where the garment there has it, metres; -1 without a collar.
    #[wasm_bindgen(js_name = clothCollarOff)]
    pub fn cloth_collar_off(&self, positions: &[f32]) -> f32 {
        let x = vec3_positions(bytemuck::cast_slice(positions));
        match (&self.sim.collar, &self.sim.cloth) {
            (Some(collar), Some(cloth)) if x.len() == cloth.setup().vertex_count() => {
                collar.off(&x)
            }
            _ => -1.0,
        }
    }

    /// How far the slots of `positions` (as `readClothPositions`) are from the body (tests): per
    /// slot the field's distance to the body or the floor (what the solver uses), the true signed
    /// distance to the canvas's mannequin (`toile_avatar::Shape::distance`) and the slot's contact
    /// distance, metres. Empty without a cloth or without the body.
    #[wasm_bindgen(js_name = clothBodyDistances)]
    pub fn cloth_body_distances(&self, positions: &[f32]) -> Float32Array {
        let Some(cloth) = &self.sim.cloth else {
            return Float32Array::new_with_length(0);
        };
        let setup = cloth.setup();
        let Some(body) = &setup.body else {
            return Float32Array::new_with_length(0);
        };
        let shape = self.avatar.shape();
        let floats: Vec<f32> = positions
            .chunks_exact(4)
            .zip(&setup.contacts)
            .flat_map(|(p, contact)| {
                let p = glam::Vec3::new(p[0], p[1], p[2]);
                let exact = shape.distance(p.as_dvec3()) as f32;
                [body.obstacle(p).w, exact, contact.distance]
            })
            .collect();
        Float32Array::from(&floats[..])
    }
}

/// The collision field in the bytes of `bodyField(shape)`, copied once, straight into its values
/// (the page's canvas and the cloth worker take it this way).
pub(crate) fn body_of(field: &js_sys::Uint8Array) -> Result<Body, JsError> {
    let len = field.length() as usize;
    let header = field.subarray(0, len.min(HEADER) as u32).to_vec();
    Body::from_header(&header, len, |values| {
        field.subarray(HEADER as u32, len as u32).copy_to(values);
    })
    .map_err(|e| JsError::new(&e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use toile_engine::{Command, DesignNames, DesignSize};
    use toile_sim::lab::{grain, piece, strip};

    fn built() -> Built {
        Built {
            piece: PieceId(1),
            generation: 1,
            placement: Placement {
                point: "torso-front".to_owned(),
                offset: 30.0,
                shift: Point::new(0.0, 0.0),
                rotation: 0.0,
                flip: false,
            },
            fabric: toile_engine::preset(toile_engine::DEFAULT_PRESET)
                .expect("the default preset exists")
                .properties(),
            warp: Point::new(0.0, 1.0),
            layer: 0,
            elastic: Vec::new(),
            interfacing: (None, Vec::new()),
            folds: Vec::new(),
            pressed: Vec::new(),
        }
    }

    #[test]
    fn a_design_made_again_with_a_held_collar_starts_from_its_placement() {
        let mesh = strip(DVec2::X, 0.0, 100.0, 40.0, &[], 20.0);
        let positions: Vec<Vec3> = mesh
            .positions
            .iter()
            .map(|p| Vec3::new(p.x as f32, -p.y as f32, 0.0) * 1.0e-3)
            .collect();
        let sheet = piece(&mesh, Fabric::default(), grain(0.0), positions, Vec::new());
        let free = ClothSetup::build(&[sheet]);
        let held = free.clone().with_held(|_| true);
        for (setup, remade, goes_on) in [
            (&held, true, false),
            (&held, false, true),
            (&free, true, true),
        ] {
            let state = ClothState::first(setup);
            let carried = carried_over(setup, &state, &[], setup, &[], remade);
            assert_eq!(carried.is_some(), goes_on, "remade {remade}");
        }
    }

    /// Two sheets, the second laid on the first (v2 ticket 47): a setup that stages.
    fn staged_setup() -> ClothSetup {
        let mesh = strip(DVec2::X, 0.0, 100.0, 40.0, &[], 20.0);
        let sheets: Vec<ClothPiece<'_>> = (1..=2)
            .map(|k| {
                let positions = mesh
                    .positions
                    .iter()
                    .map(|p| Vec3::new(p.x as f32, 1500.0 - p.y as f32, 200.0 * k as f32) * 1.0e-3)
                    .collect();
                let mut sheet = piece(&mesh, Fabric::default(), grain(0.0), positions, Vec::new());
                sheet.piece = PieceId(k);
                sheet
            })
            .collect();
        let mut setup = ClothSetup::build(&sheets)
            .with_cloth_collision(true)
            .with_body(Arc::new(Body::of_shape(toile_avatar::Shape::sample())));
        setup.stage.pairs = vec![[1, 0]];
        setup
    }

    /// The kept drape of a garment with a stage (another design on screen in between) is gone
    /// on from: its pair was laid already.
    #[test]
    fn a_kept_drape_of_a_laid_pair_is_gone_on_from() {
        let setup = staged_setup();
        assert!(setup.stages());
        let kept = trimmed(&setup);
        let state = ClothState::first(&kept);
        let laid = laid_pairs(&setup);
        assert_eq!(laid, [[PieceId(2), PieceId(1)]]);
        assert!(carried_over(&kept, &state, &laid, &setup, &[], false).is_some());
        // A pair that the kept cloth did not lay drapes from the start.
        assert!(carried_over(&kept, &state, &[], &setup, &[], false).is_none());
    }

    /// A line across a shirt's collar leaf, folded flat: the collar stays worn round the neck, and
    /// the cloth has no crease there. The same line across the back folds it.
    #[test]
    fn a_fold_on_a_collar_leaves_it_round_the_neck() {
        let mut core = toile_engine::Engine::new();
        core.apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
        core.apply(Command::AddDesign {
            template: "shirt".into(),
            size: DesignSize::Chart {
                chart: "vn-women".into(),
                size: "M".into(),
            },
            options: Default::default(),
            names: DesignNames {
                design: "Shirt".into(),
                fabric: "Fabric".into(),
                pieces: Default::default(),
            },
        })
        .unwrap();
        let avatar = Avatar::new(core.mannequin());
        for (name, worn) in [("collarLeaf", true), ("backLower", false)] {
            let piece = core.pieces().find(|p| p.name() == name).unwrap();
            let id = piece.id();
            // Across the drawn half, from the fold line to the outline, halfway down.
            let mut corners = Vec::new();
            piece.geometry().outline.flatten(0.1, |p| corners.push(p));
            let (mut left, mut right) = (f64::MAX, f64::MIN);
            let (mut top, mut bottom) = (f64::MAX, f64::MIN);
            for p in &corners {
                (left, right) = (left.min(p.x), right.max(p.x));
                (top, bottom) = (top.min(p.y), bottom.max(p.y));
            }
            let (middle, y) = (0.5 * (left + right), 0.5 * (top + bottom));
            let line = |to: f64| Command::AddInternalLine {
                piece: id,
                points: vec![Point::new(middle, y), Point::new(to, y)],
            };
            // The line ends inside the outline, on the side of the drawn half.
            let added = (1..80).any(|inset| {
                let inset = f64::from(inset);
                core.apply(line(right - inset)).is_ok() || core.apply(line(left + inset)).is_ok()
            });
            assert!(added, "{name}: no line");
            let lines = vec![
                core.piece(id)
                    .unwrap()
                    .internal_lines()
                    .last()
                    .unwrap()
                    .id(),
            ];
            core.apply(Command::SetFoldAngle {
                lines,
                angle: -180.0,
            })
            .unwrap();
            let piece = core.piece(id).unwrap();
            let mesh = toile_mesher::mesh(&toile_mesher::MeshInput::from_piece(piece)).unwrap();
            let cloth = ClothPiece::placed_in(&core, id, &mesh, 1, &avatar).unwrap();
            let start = cloth.positions.clone();
            let mut pieces = [cloth];
            let folds = add_folds(&core, &avatar, &mut pieces);
            assert_eq!(folds.creases.is_empty(), worn, "{name}");
            if worn {
                assert_eq!(pieces[0].positions, start, "{name}");
            }
        }
    }

    #[test]
    fn a_change_of_the_mesh_only_is_a_remesh_and_a_change_of_material_is_not() {
        let before = built();
        let mut meshed = before.clone();
        meshed.generation += 1;
        assert!(before.same_but_mesh(&meshed));
        assert!(before.same_but_material(&meshed));

        // Another fabric (a preset, an edited value) or another grainline: the same piece and
        // placement (ticket 30: "refabric"), but not a re-mesh.
        let mut stiffer = before.clone();
        stiffer.fabric.stretch_warp *= 2.0;
        assert!(!before.same_but_mesh(&stiffer));
        assert!(before.same_but_material(&stiffer));
        let mut denser = before.clone();
        denser.fabric.density += 50.0;
        assert!(before.same_but_material(&denser));
        let mut turned = before.clone();
        turned.warp = Point::new(1.0, 0.0);
        assert!(!before.same_but_mesh(&turned));
        assert!(before.same_but_material(&turned));
        // Mesh and fabric together are still a change of material.
        turned.generation += 1;
        assert!(before.same_but_material(&turned));
        // Another layer (ticket 46): the cloth goes on from its state with it.
        let mut outside = before.clone();
        outside.layer = 1;
        assert!(!before.same_but_mesh(&outside));
        assert!(before.same_but_material(&outside));
    }

    #[test]
    fn another_piece_or_another_placement_is_neither() {
        let before = built();
        let mut other = before.clone();
        other.piece = PieceId(2);
        assert!(!before.same_but_material(&other));
        assert!(!before.same_but_mesh(&other));
        let mut moved = before.clone();
        moved.placement.rotation = 15.0;
        assert_ne!(before.placement, moved.placement);
        assert!(!before.same_but_material(&moved));
    }

    #[test]
    fn a_piece_made_again_with_the_same_details_follows_to_its_new_placement() {
        let before = built();
        let mut lower = before.clone();
        lower.placement.rotation = 15.0;
        // The user moved the piece: the cloth is built again.
        assert!(before.follows(&before, false, false));
        assert!(!lower.follows(&before, false, true));
        // The template moved it (an option): it follows. With another detail it does not.
        assert!(lower.follows(&before, true, true));
        assert!(!before.follows(&before, true, false));
        let points = |first: u64| {
            (first..first + 3)
                .map(|i| (PointId(i), Point::new(0.0, 0.0)))
                .collect::<Vec<_>>()
        };
        assert!(was_remade(&points(1), &points(10)));
        // An edit keeps the other points.
        assert!(!was_remade(&points(1), &points(2)));
    }

    #[test]
    fn a_piece_with_another_fold_angle_starts_again() {
        let mut before = built();
        before.folds = vec![(InternalLineId(1), 90.0)];
        let mut flat = before.clone();
        flat.folds = vec![(InternalLineId(1), 180.0)];
        assert!(before.follows(&before, false, false));
        assert!(!flat.follows(&before, false, false));
        assert!(!flat.follows(&before, true, true));
    }

    #[test]
    fn a_piece_whose_points_all_moved_by_one_step_moved_as_a_whole() {
        let outline = |piece: u64, points: &[(f64, f64)]| {
            (
                PieceId(piece),
                points
                    .iter()
                    .enumerate()
                    .map(|(i, &(x, y))| (PointId(i as u64), Point::new(x, y)))
                    .collect::<Vec<_>>(),
            )
        };
        let before = [
            outline(1, &[(0.0, 0.0), (100.0, 0.0), (100.0, 50.0)]),
            outline(2, &[(0.0, 0.0), (100.0, 0.0), (100.0, 50.0)]),
            outline(3, &[(0.0, 0.0), (100.0, 0.0), (100.0, 50.0)]),
        ];
        let after = [
            // All points 20 mm right and 5 mm up.
            outline(1, &[(20.0, -5.0), (120.0, -5.0), (120.0, 45.0)]),
            // One point moved: an edit, not a move.
            outline(2, &[(0.0, 0.0), (110.0, 0.0), (100.0, 50.0)]),
            // Not moved.
            outline(3, &[(0.0, 0.0), (100.0, 0.0), (100.0, 50.0)]),
        ];
        let moved = moved_pieces(&before, &after);
        assert_eq!(moved.len(), 1);
        assert_eq!(moved[0].0, PieceId(1));
        assert_eq!(moved[0].1, Moved::Step(DVec2::new(20.0, -5.0)));
    }

    #[test]
    fn a_piece_made_again_stays_at_its_unchanged_points_or_goes_with_its_outline() {
        let outline = |first: u64, points: &[(f64, f64)]| {
            points
                .iter()
                .enumerate()
                .map(|(i, &(x, y))| (PointId(first + i as u64), Point::new(x, y)))
                .collect::<Vec<_>>()
        };
        // A sleeve (top, cap ends, hem ends) made longer: new points; the cap stays.
        let short = outline(
            1,
            &[
                (0.0, 0.0),
                (180.0, 120.0),
                (160.0, 180.0),
                (-160.0, 180.0),
                (-180.0, 120.0),
            ],
        );
        let long = outline(
            10,
            &[
                (0.0, 0.0),
                (180.0, 120.0),
                (120.0, 580.0),
                (-120.0, 580.0),
                (-180.0, 120.0),
            ],
        );
        let before = [(PieceId(1), short.clone())];
        assert!(moved_pieces(&before, &[(PieceId(1), long.clone())]).is_empty());
        // At another size the layout moved it 40 mm right and it got wider about its middle.
        let wider = outline(
            20,
            &[
                (40.0, 0.0),
                (230.0, 125.0),
                (211.0, 186.0),
                (-131.0, 186.0),
                (-150.0, 125.0),
            ],
        );
        let moved = moved_pieces(&before, &[(PieceId(1), wider)]);
        assert_eq!(moved.len(), 1);
        assert!(matches!(moved[0].1, Moved::Outline { .. }));
    }

    #[test]
    fn the_same_seams_between_other_points_are_redrafted_seams() {
        use toile_engine::{EdgeSpan, SeamId, SeamOrigin};
        let span = |piece: u64, from: u64, to: u64| EdgeSpan {
            piece: PieceId(piece),
            from: PointId(from),
            to: PointId(to),
            mirrored: false,
        };
        let seam = |id: u64, a: EdgeSpan, b: EdgeSpan| SewnSeam {
            a,
            b,
            reversed: true,
            origin: SeamOrigin::Project(SeamId(id)),
            fold: 0.0,
        };
        let old = [seam(5, span(1, 1, 2), span(2, 3, 4))];
        let remade = [seam(5, span(1, 11, 12), span(2, 13, 14))];
        assert!(same_seams_redrafted(&old, &remade));
        // Another seam, another piece, or one seam more: not the same seams.
        assert!(!same_seams_redrafted(
            &old,
            &[seam(6, span(1, 11, 12), span(2, 13, 14))]
        ));
        assert!(!same_seams_redrafted(
            &old,
            &[seam(5, span(1, 11, 12), span(3, 13, 14))]
        ));
        assert!(!same_seams_redrafted(&old, &[remade[0], remade[0]]));
        // Another fold angle.
        let mut turned = remade[0];
        turned.fold = -180.0;
        assert!(!same_seams_redrafted(&old, &[turned]));
    }

    #[test]
    fn only_a_size_other_than_the_drawn_one_names_the_cloth() {
        let names = ["S".to_owned(), "M".to_owned()];
        assert_eq!(cloth_size(None), None);
        assert_eq!(cloth_size(Some((&names, 1, 1))), None);
        assert_eq!(cloth_size(Some((&names, 1, 0))), Some("S".into()));
    }
}
