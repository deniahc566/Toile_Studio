//! The drape of each design (v2 ticket 12): the cloth of a design as it was when the user went to
//! another design, or when it came to rest. The cloth of a design starts from it when the design
//! is on screen again, and the pictures of the collection are made from it, so no solver runs for
//! a design that is not on screen.
//!
//! Kept in memory only, with the engine (the canvases are made again with each screen): not in the
//! project file, not an undo step. A new or opened project has none.

use std::cell::{OnceCell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use js_sys::Promise;
use toile_avatar::Measurements;
use toile_engine::geometry::Point;
use toile_engine::{DesignId, PieceId, PointId};
use toile_sim::{ClothSetup, ClothState};
use wasm_bindgen::prelude::*;

use crate::Engine;

/// The outline points of the pieces of a cloth.
pub(crate) type Outlines = Vec<(PieceId, Vec<(PointId, Point)>)>;

/// What a design is made of: its template and its details, without their options.
pub(crate) type Made = (DesignId, String, Vec<String>);

/// One kept drape.
#[derive(Debug)]
pub(crate) struct Drape {
    /// The cloth's setup with what the next cloth and the pictures read of it ([`trimmed`]).
    pub(crate) setup: ClothSetup,
    /// What the cloth laid over what (v2 ticket 47, `simulation::laid_pairs`): `setup` is
    /// trimmed and does not say.
    pub(crate) laid: Vec<[toile_engine::PieceId; 2]>,
    pub(crate) state: ClothState,
    pub(crate) outlines: Outlines,
    pub(crate) made: Vec<Made>,
    /// The size of the graded pattern that it is in (v2 ticket 33).
    pub(crate) size: Option<String>,
    /// The mannequin it is draped on.
    pub(crate) body: Measurements,
    /// The cloth was at rest. A design left before that is draped again for the line sheet.
    pub(crate) settled: bool,
    /// What the design was made of when the cloth was built (v2 ticket 34, `outfit::made_from`):
    /// a garment is draped over it only while that holds.
    pub(crate) of: u64,
    /// A number of its own (v2 ticket 34): a garment draped over it says which.
    pub(crate) stamp: u64,
    /// The inner garment it was draped over, if it is the outer one of an outfit.
    pub(crate) over: Option<Rc<crate::outfit::Under>>,
    /// How that garment is drawn under this drape ([`Drape::covered`]), once asked for.
    pub(crate) covered: OnceCell<toile_sim::under::Covered>,
}

impl Drape {
    /// The inner garment and how it is drawn under this drape, if it has one. Made once: a
    /// line sheet draws each colorway from it.
    pub(crate) fn covered(&self) -> Option<(&crate::outfit::Under, &toile_sim::under::Covered)> {
        let under = self.over.as_deref()?;
        let covered = self
            .covered
            .get_or_init(|| under.covered(&self.setup, &self.state.positions));
        Some((under, covered))
    }

    /// The memory it keeps, bytes.
    pub(crate) fn bytes(&self) -> usize {
        let covered = self.covered.get().map_or(0, |c| {
            size_of_val(&*c.positions) + size_of_val(&*c.hidden) + size_of_val(&*c.covered)
        });
        setup_bytes(&self.setup)
            + size_of_val(&*self.state.positions)
            + size_of_val(&*self.state.velocities)
            + size_of_val(&*self.state.springs)
            + self.over.as_deref().map_or(0, crate::outfit::Under::bytes)
            + covered
    }
}

/// The memory of the lists of a setup, bytes.
pub(crate) fn setup_bytes(setup: &ClothSetup) -> usize {
    let pieces: usize = setup.pieces.iter().map(|p| size_of_val(&*p.slots)).sum();
    size_of_val(&*setup.positions)
        + size_of_val(&*setup.pattern)
        + size_of_val(&*setup.triangles)
        + size_of_val(&*setup.springs)
        + size_of_val(&*setup.lifts)
        + size_of_val(&*setup.contacts)
        + pieces
}

/// The parts of `setup` that a kept drape needs: what `carry_state` and `opens_seams` read of an
/// old cloth, and the triangles and pattern that a picture draws. No body: it is large, and
/// without it the next cloth is pushed out of its own body.
pub(crate) fn trimmed(setup: &ClothSetup) -> ClothSetup {
    ClothSetup {
        positions: setup.positions.clone(),
        pattern: setup.pattern.clone(),
        triangles: setup.triangles.clone(),
        springs: setup.springs.clone(),
        // The sides of contacts of a garment worn over it (v2 ticket 34).
        contacts: setup.contacts.clone(),
        pieces: setup.pieces.clone(),
        // Where the layers of pressed pleats are drawn (v2 ticket 24).
        lifts: setup.lifts.clone(),
        // The fold lines, which the pictures draw with no normal (v2 ticket 23).
        hinges: setup
            .hinges
            .iter()
            .filter(|h| toile_sim::fold::is_crease(h))
            .copied()
            .collect(),
        ..ClothSetup::default()
    }
}

/// The drapes of one engine, by design. Shared with the canvases (main thread only).
pub(crate) type SharedDrapes = Rc<RefCell<BTreeMap<DesignId, Drape>>>;

#[wasm_bindgen]
impl Engine {
    /// How many designs the project has (v2 ticket 12).
    #[wasm_bindgen(getter, js_name = designCount)]
    pub fn design_count(&self) -> usize {
        self.core.borrow().design_count()
    }

    /// The memory that the drapes keep, bytes.
    #[wasm_bindgen(getter, js_name = drapeBytes)]
    pub fn drape_bytes(&self) -> usize {
        self.drapes.borrow().values().map(Drape::bytes).sum()
    }
}

/// A resolved promise of `false`.
pub(crate) fn nothing_kept() -> Promise {
    Promise::resolve(&JsValue::FALSE)
}
