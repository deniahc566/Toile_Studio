//! The outfit in the 3D view (v2 ticket 34, `toile_engine` `outfit.rs`): with the outer design
//! of an outfit on screen, the inner one is drawn from its kept drape, held still, and the outer
//! garment's cloth drapes on the body with it (`toile_sim::under`). The solver is the same.
//!
//! The inner garment must have a drape first: its own, at rest, on the same mannequin. Without it
//! `clothSync` says "under", and the app shows the inner design until its cloth is at rest, keeps
//! its drape and comes back.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use glam::Vec3;
use toile_avatar::Measurements;
use toile_engine::{DesignId, PieceId};
use toile_sim::{Body, ClothSetup, ClothState, under};
use wasm_bindgen::prelude::*;

use crate::Engine;
use crate::drape_stills::{Draped, draped_pieces, is_current};
use crate::drapes::Drape;

/// A number for each kept drape: a garment draped over one says which.
pub(crate) fn next_stamp() -> u64 {
    static STAMP: AtomicU64 = AtomicU64::new(1);
    STAMP.fetch_add(1, Ordering::Relaxed)
}

/// The inner garment that a cloth is draped over.
#[derive(Debug, Clone)]
pub(crate) struct Under {
    /// The stamp of the inner design's drape.
    pub(crate) stamp: u64,
    pub(crate) setup: ClothSetup,
    /// Its positions, pressed where the outer garment covers it.
    pub(crate) positions: Vec<Vec3>,
    /// The body's field with it on, and the plain body it was made from.
    pub(crate) field: Arc<Body>,
    pub(crate) body: Arc<Body>,
}

impl Under {
    /// The garment of `drape` (stamp `stamp`) on `body`, under a garment whose first positions
    /// are those of `outer`. `before`: what was made last, whose field is the same if nothing
    /// moved. `counted`: the pieces that the outer garment touches.
    pub(crate) fn new(
        drape: &Drape,
        body: &Arc<Body>,
        outer: &ClothSetup,
        before: Option<&Under>,
        counted: impl Fn(PieceId) -> bool,
    ) -> Under {
        // As drawn: the layers of pressed pleats apart.
        let mut positions = drape.setup.drawn(&drape.state.positions).to_vec();
        under::press(body, &drape.setup, &mut positions, outer);
        let field = before
            .filter(|b| {
                b.stamp == drape.stamp && Arc::ptr_eq(&b.body, body) && b.positions == positions
            })
            .map(|b| b.field.clone())
            .unwrap_or_else(|| Arc::new(under::over(body, &drape.setup, &positions, counted)));
        Under {
            stamp: drape.stamp,
            setup: drape.setup.clone(),
            positions,
            field,
            body: body.clone(),
        }
    }

    /// Its positions and the triangles that are drawn under the garment of `outer` at
    /// `positions` ([`under::cover`]).
    pub(crate) fn covered(&self, outer: &ClothSetup, positions: &[Vec3]) -> under::Covered {
        under::cover(&self.body, &self.setup, &self.positions, outer, positions)
    }

    /// Its pieces as meshes, at `covered`'s positions or as it is.
    pub(crate) fn pieces(
        &self,
        core: &toile_engine::Engine,
        covered: Option<&under::Covered>,
    ) -> Vec<Draped> {
        let positions = covered.map_or(&self.positions, |d| &d.positions);
        let state = ClothState {
            positions: positions.clone(),
            velocities: vec![Vec3::ZERO; positions.len()],
            springs: Vec::new(),
        };
        // The positions are as drawn already.
        let mut setup = self.setup.clone();
        setup.lifts = Vec::new();
        draped_pieces(core, &setup, &state)
    }

    /// Takes the triangles of `piece` that `covered` hides out of `indices`, whose first
    /// triangles are the piece's, in order (what a picture adds after them stays).
    pub(crate) fn hide(&self, piece: PieceId, covered: &under::Covered, indices: &mut Vec<u32>) {
        let Some(slots) = self.setup.pieces.iter().find(|p| p.piece == piece) else {
            return;
        };
        let hidden = &covered.hidden[slots.triangles.start as usize..slots.triangles.end as usize];
        let mut t = 0;
        *indices = indices
            .chunks_exact(3)
            .filter(|_| {
                t += 1;
                !hidden.get(t - 1).copied().unwrap_or(false)
            })
            .flatten()
            .copied()
            .collect();
    }
}

/// What the design on screen is worn over.
pub(crate) enum Below {
    /// Nothing: no outfit, or the design is not its outer one.
    Nothing,
    /// The inner design has no drape that can be used yet.
    Waits(DesignId),
    /// Its drape.
    Drape(DesignId),
}

/// What `design` is worn over, by the outfit of the project, on a mannequin of `avatar`'s kind.
pub(crate) fn below(
    core: &toile_engine::Engine,
    drapes: &BTreeMap<DesignId, Drape>,
    design: DesignId,
    avatar: &Measurements,
) -> Below {
    let outfit = core.outfit();
    let Some((&outer, &inner)) = outfit.last().zip(outfit.first()) else {
        return Below::Nothing;
    };
    if design != outer || core.placed_pieces_of(inner).is_empty() {
        return Below::Nothing;
    }
    let ready = drapes.get(&inner).is_some_and(|drape| {
        drape.settled
            && drape.over.is_none()
            && drape.body.same_body(avatar)
            && is_current(core, inner, drape)
    });
    if ready {
        Below::Drape(inner)
    } else {
        Below::Waits(inner)
    }
}

/// The stamp of what `design` is worn over now: `None` for nothing.
pub(crate) fn stamp_below(
    core: &toile_engine::Engine,
    drapes: &BTreeMap<DesignId, Drape>,
    design: DesignId,
    avatar: &Measurements,
) -> Option<u64> {
    match below(core, drapes, design, avatar) {
        Below::Drape(inner) => drapes.get(&inner).map(|d| d.stamp),
        _ => None,
    }
}

/// True if the drape of `design` shows it as it is now, over what it is worn over now.
pub(crate) fn is_fresh(
    core: &toile_engine::Engine,
    drapes: &BTreeMap<DesignId, Drape>,
    design: DesignId,
    drape: &Drape,
) -> bool {
    let over = drape.over.as_ref().map(|u| u.stamp);
    is_current(core, design, drape)
        && drape.body.same_body(&core.mannequin_of_design(design))
        && match below(core, drapes, design, &drape.body) {
            Below::Nothing => over.is_none(),
            Below::Drape(inner) => over == drapes.get(&inner).map(|d| d.stamp),
            Below::Waits(_) => false,
        }
}

/// A cloth whose vertices are all this near to the kept drape is the same garment, m.
const SAME: f32 = 0.002;

/// Keeps `drape` as the drape of `design`. Where it did not move from the one before, it keeps
/// that one's number, so a garment draped over it stays as it is.
pub(crate) fn keep(drapes: &mut BTreeMap<DesignId, Drape>, design: DesignId, mut drape: Drape) {
    if let Some(before) = drapes.get(&design)
        && before.body == drape.body
        && before.state.positions.len() == drape.state.positions.len()
        && (before.state.positions.iter())
            .zip(&drape.state.positions)
            .all(|(a, b)| a.distance(*b) < SAME)
    {
        drape.stamp = before.stamp;
        drape.settled |= before.settled;
    }
    drapes.insert(design, drape);
}

#[wasm_bindgen]
impl Engine {
    /// The design that must be draped before the design on screen (v2 ticket 34): the inner one
    /// of its outfit without a drape at rest; else undefined.
    #[wasm_bindgen(js_name = outfitWaits, unchecked_return_type = "DesignId | undefined")]
    pub fn outfit_waits(&self) -> Option<f64> {
        let core = self.core.borrow();
        let design = core.shown_design()?;
        match below(&core, &self.drapes.borrow(), design, &core.mannequin()) {
            Below::Waits(inner) => Some(inner.0 as f64),
            _ => None,
        }
    }
}
