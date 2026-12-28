//! The outfit in the 3D view (v2 ticket 34, `toile_engine` `outfit.rs`): with the outer design
//! of an outfit on screen, the inner one is drawn from its kept drape, held still, and the outer
//! garment's cloth drapes on the body with it (`toile_sim::under`). The solver is the same.
//!
//! The inner garment must have a drape first: its own, at rest, on the same mannequin. Without it
//! `clothSync` says "under", and the app shows the inner design until its cloth is at rest, keeps
//! its drape and comes back.

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use glam::Vec3;
use toile_avatar::Measurements;
use toile_engine::{DesignId, PieceId};
use toile_sim::{Body, ClothSetup, ClothState, under};
use wasm_bindgen::prelude::*;

use crate::Engine;
use crate::drape_stills::{Draped, Drawn, draped_pieces, drawn_pieces, is_current};
use crate::drapes::Drape;
use crate::look::Worn;

/// A number for each kept drape: a garment draped over one says which.
pub(crate) fn next_stamp() -> u64 {
    static STAMP: AtomicU64 = AtomicU64::new(1);
    STAMP.fetch_add(1, Ordering::Relaxed)
}

/// The inner garment that a cloth is draped over.
#[derive(Debug)]
pub(crate) struct Under {
    /// The inner design, and the stamp of its drape.
    pub(crate) stamp: u64,
    /// As drawn: without the lifts, which are in the positions.
    pub(crate) setup: ClothSetup,
    /// Its positions, pressed where the outer garment covers it.
    pub(crate) positions: Vec<Vec3>,
    /// The plain body that it is on.
    pub(crate) body: Arc<Body>,
}

impl Under {
    /// The garment of `drape` on `body`, under a garment whose first positions are those of
    /// `outer`, and the body's field with it on. `before`: what was made last, whose field is
    /// the same if nothing moved. `counted`: the pieces that the outer garment touches.
    pub(crate) fn new(
        drape: &Drape,
        body: &Arc<Body>,
        outer: &ClothSetup,
        before: Option<(&Under, &Arc<Body>)>,
        counted: impl Fn(PieceId) -> bool,
    ) -> (Under, Arc<Body>) {
        // As drawn: the layers of pressed pleats apart.
        let mut positions = drape.setup.drawn(&drape.state.positions).to_vec();
        under::press(body, &drape.setup, &mut positions, outer);
        let field = before
            .filter(|(b, _)| {
                b.stamp == drape.stamp && Arc::ptr_eq(&b.body, body) && b.positions == positions
            })
            .map(|(_, field)| field.clone())
            .unwrap_or_else(|| Arc::new(under::over(body, &drape.setup, &positions, counted)));
        let mut setup = drape.setup.clone();
        setup.lifts = Vec::new();
        let garment = Under {
            stamp: drape.stamp,
            setup,
            positions,
            body: body.clone(),
        };
        (garment, field)
    }

    /// The memory it keeps, bytes (the body is the canvas's).
    pub(crate) fn bytes(&self) -> usize {
        crate::drapes::setup_bytes(&self.setup) + size_of_val(&*self.positions)
    }

    /// Its positions and the triangles that are drawn under the garment of `outer` at
    /// `positions` ([`under::cover`]).
    pub(crate) fn covered(&self, outer: &ClothSetup, positions: &[Vec3]) -> under::Covered {
        under::cover(&self.body, &self.setup, &self.positions, outer, positions)
    }

    /// For the trims on a piece (v2 ticket 35): all its triangles, the hidden ones too, and
    /// which of its vertices (in the order of its mesh) the outer garment covers.
    pub(crate) fn trim_mesh(
        &self,
        piece: PieceId,
        covered: Option<&under::Covered>,
    ) -> Option<(Vec<[u32; 3]>, Vec<bool>)> {
        let slots = self.setup.pieces.iter().find(|p| p.piece == piece)?;
        let local: std::collections::HashMap<u32, u32> =
            slots.slots.iter().copied().zip(0..).collect();
        let range = slots.triangles.start as usize..slots.triangles.end as usize;
        let triangles = self.setup.triangles[range]
            .iter()
            .map(|t| [t.v[0], t.v[1], t.v[2]].map(|v| local[&v]))
            .collect();
        let covered = covered.map_or_else(Vec::new, |covered| {
            (slots.slots.iter())
                .map(|&s| covered.covered[s as usize])
                .collect()
        });
        Some((triangles, covered))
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
        draped_pieces(core, &self.setup, &state)
    }

    /// Leaves out of a piece's mesh and of what is drawn of it the triangles that `covered`
    /// hides.
    pub(crate) fn hide_piece(
        &self,
        piece: &mut Draped,
        drawn: &mut Drawn,
        covered: &under::Covered,
    ) {
        self.hide(piece.piece, covered, &mut drawn.indices);
        self.hide(piece.piece, covered, &mut piece.indices);
    }

    /// Its pieces as they are drawn: all of it, or with `covered` what is seen of it.
    pub(crate) fn drawn(
        &self,
        core: &toile_engine::Engine,
        covered: Option<&under::Covered>,
        worn: &[Worn],
    ) -> Vec<(Draped, Drawn)> {
        let pieces = self.pieces(core, covered);
        let drawn = drawn_pieces(core, &pieces, worn);
        let mut list: Vec<(Draped, Drawn)> = pieces.into_iter().zip(drawn).collect();
        if let Some(covered) = covered {
            for (piece, drawn) in &mut list {
                self.hide_piece(piece, drawn, covered);
            }
        }
        list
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

/// A number of what the cloth of `design` is made from: its placed pieces with their fabrics,
/// the seams between them and the cloth collision. It does not need their meshes.
pub(crate) fn made_from(core: &toile_engine::Engine, design: DesignId) -> u64 {
    let ids = core.placed_pieces_of(design);
    let sized = core.sized();
    let mut hasher = DefaultHasher::new();
    for &id in &ids {
        format!("{:?}{:?}", sized.piece(id), sized.piece_fabric(id)).hash(&mut hasher);
    }
    for seam in sized.design_seams(design) {
        format!("{seam:?}").hash(&mut hasher);
    }
    core.cloth_collision().hash(&mut hasher);
    hasher.finish()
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
            && drape.of == made_from(core, inner)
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

/// Drops the drapes that were draped over a garment that their design is not worn over now:
/// they cannot be used.
pub(crate) fn forget_stale(core: &toile_engine::Engine, drapes: &mut BTreeMap<DesignId, Drape>) {
    let outer = core.outfit().last().copied();
    drapes.retain(|&design, drape| drape.over.is_none() || outer == Some(design));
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

#[cfg(test)]
mod tests {
    use std::rc::Rc;
    use toile_engine::{Command, DesignNames, DesignSize};
    use toile_sim::PieceSlots;

    use super::*;

    /// A project of a T-shirt worn under a skirt.
    fn worn() -> (toile_engine::Engine, DesignId, DesignId) {
        let mut core = toile_engine::Engine::new();
        core.apply(Command::NewProject { name: "P".into() })
            .unwrap();
        let mut add = |template: &str| {
            core.apply(Command::AddDesign {
                template: template.into(),
                size: DesignSize::Chart {
                    chart: "vn-women".into(),
                    size: "M".into(),
                },
                options: Default::default(),
                names: DesignNames {
                    design: template.into(),
                    fabric: "Fabric".into(),
                    pieces: Default::default(),
                },
            })
            .unwrap();
            core.shown_design().unwrap()
        };
        let (inner, outer) = (add("t-shirt"), add("a-line-skirt"));
        core.apply(Command::SetOutfit {
            designs: vec![inner, outer],
        })
        .unwrap();
        (core, inner, outer)
    }

    /// The drape of `design` as it is now.
    fn drape(core: &toile_engine::Engine, design: DesignId) -> Drape {
        let pieces = core.placed_pieces_of(design).into_iter();
        Drape {
            laid: Vec::new(),
            setup: ClothSetup {
                pieces: pieces
                    .map(|piece| PieceSlots {
                        piece,
                        slots: Vec::new(),
                        triangles: 0..0,
                        generation: 0,
                        layer: 0,
                    })
                    .collect(),
                ..ClothSetup::default()
            },
            state: ClothState {
                positions: Vec::new(),
                velocities: Vec::new(),
                springs: Vec::new(),
            },
            outlines: Vec::new(),
            made: Vec::new(),
            size: None,
            body: core.mannequin_of_design(design),
            settled: true,
            of: made_from(core, design),
            stamp: next_stamp(),
            over: None,
            covered: Default::default(),
        }
    }

    fn waits(
        core: &toile_engine::Engine,
        drapes: &BTreeMap<DesignId, Drape>,
        outer: DesignId,
    ) -> bool {
        let avatar = core.mannequin_of_design(outer);
        matches!(below(core, drapes, outer, &avatar), Below::Waits(_))
    }

    #[test]
    fn a_drape_of_the_inner_design_as_it_was_is_not_worn_under() {
        let (mut core, inner, outer) = worn();
        let drapes = BTreeMap::from([(inner, drape(&core, inner))]);
        assert!(!waits(&core, &drapes, outer));
        // The cloth collides with itself now.
        core.apply(Command::SetClothCollision { on: true }).unwrap();
        assert!(waits(&core, &drapes, outer));
        core.apply(Command::Undo).unwrap();
        assert!(!waits(&core, &drapes, outer));
        // Its pieces made longer, before any mesh.
        core.apply(Command::SetDesignOption {
            design: inner,
            option: "length".into(),
            value: Some(toile_engine::template::OptionValue::Number(70.0)),
            names: Default::default(),
        })
        .unwrap();
        assert!(waits(&core, &drapes, outer));
    }

    #[test]
    fn a_drape_over_a_garment_no_longer_worn_is_dropped() {
        let (mut core, inner, outer) = worn();
        let under = drape(&core, inner);
        let garment = Under {
            stamp: under.stamp,
            setup: ClothSetup::default(),
            positions: Vec::new(),
            body: Arc::new(Body {
                origin: Vec3::ZERO,
                cell: 1.0,
                size: [2; 3],
                values: vec![0; 8],
                floor: 0.0,
            }),
        };
        let mut over = drape(&core, outer);
        over.over = Some(Rc::new(garment));
        let mut drapes = BTreeMap::from([(inner, under), (outer, over)]);
        forget_stale(&core, &mut drapes);
        assert_eq!(drapes.len(), 2);
        core.apply(Command::SetOutfit {
            designs: Vec::new(),
        })
        .unwrap();
        forget_stale(&core, &mut drapes);
        assert_eq!(drapes.keys().collect::<Vec<_>>(), [&inner]);
    }

    /// The number of a design is the same whichever design is on screen: it is made while the
    /// design is on screen and checked while the one over it is.
    #[test]
    fn what_a_design_is_made_from_does_not_depend_on_the_design_on_screen() {
        let (mut core, inner, outer) = worn();
        let mut at = |shown: DesignId| {
            core.apply(Command::ShowDesign { design: shown }).unwrap();
            (made_from(&core, inner), made_from(&core, outer))
        };
        assert_eq!(at(inner), at(outer));
    }
}
