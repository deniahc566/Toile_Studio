//! The collar of the cloth in the 3D view (v2 ticket 21). The drape holds a collar and sews the
//! garment to it; its hanging part (`toile_sim::CollarLeaf`) is then laid on the garment: while
//! the cloth drapes, after every [`EVERY`] steps, and once more when the cloth is at rest, before
//! the view says that it is. The page lays it, with the positions read back from the GPU or from
//! the cloth worker, so both give the same collar; the leaf's new places go into the solver
//! (`move_slots`), so every picture and file of the cloth has them.
//!
//! The leaf goes to its place over a few animation frames, so that it does not jump.

use std::cell::RefCell;
use std::rc::Rc;

use glam::Vec3;
use toile_sim::gpu::vec3_positions;
use toile_sim::{ClothSetup, CollarLeaf};

use crate::cloth::Cloth;
use crate::gpu::GpuShared;

/// The steps of the cloth between two layings while it drapes.
const EVERY: u32 = 20;

/// How much of its way to its place the leaf goes in one animation frame.
const EASE: f32 = 0.25;

/// The way left at which the leaf is at its place, m.
const THERE: f32 = 5.0e-4;

/// The laying of the cloth at rest.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
enum Rest {
    /// The cloth moves.
    #[default]
    Not,
    /// The positions of the cloth at rest are being read.
    Reading,
    /// The leaf is on its way to its place on them.
    Easing,
    Done,
}

/// The bytes of a read of the cloth's positions, once they came back.
type Back = Rc<RefCell<Option<Result<Vec<u8>, String>>>>;

/// The collar of one cloth.
#[derive(Debug)]
pub(crate) struct Collar {
    leaf: CollarLeaf,
    /// Where the leaf's slots were when the cloth was made.
    first: Vec<Vec3>,
    /// Where they are now, and where they go.
    shown: Vec<Vec3>,
    goal: Option<Vec<Vec3>>,
    /// The read of the positions that is out.
    read: Option<Back>,
    /// Steps since the last read went out.
    since: u32,
    rest: Rest,
}

impl Collar {
    /// The collar of a cloth of `setup`, or `None` without one. `worn`: see `CollarLeaf::new`.
    pub(crate) fn new(
        setup: &ClothSetup,
        worn: impl Fn(toile_engine::PieceId) -> Option<bool>,
    ) -> Option<Collar> {
        let leaf = CollarLeaf::new(setup, worn)?;
        let first: Vec<Vec3> = leaf
            .slots()
            .iter()
            .map(|&s| setup.positions[s as usize])
            .collect();
        Some(Collar {
            shown: first.clone(),
            first,
            leaf,
            goal: None,
            read: None,
            since: 0,
            rest: Rest::Not,
        })
    }

    /// Lays the leaf on `positions`, the state that a new cloth goes on from, if its garment is
    /// sewn to the collar: the cloth then starts with its collar laid.
    pub(crate) fn lay_on(&mut self, positions: &mut [Vec3]) {
        if !self.leaf.is_sewn(positions) {
            return;
        }
        let laid = self.leaf.lay(positions);
        for (&slot, &p) in self.leaf.slots().iter().zip(&laid) {
            positions[slot as usize] = p;
        }
        self.shown.clone_from(&laid);
        self.goal = Some(laid);
    }

    /// The cloth went back to its first positions.
    pub(crate) fn reset(&mut self) {
        self.shown.clone_from(&self.first);
        self.goal = None;
        self.read = None;
        self.since = 0;
        self.rest = Rest::Not;
    }

    /// The most that the leaf in `positions` is from where the cloth there has it (tests), m.
    pub(crate) fn off(&self, positions: &[Vec3]) -> f32 {
        self.leaf
            .slots()
            .iter()
            .zip(self.leaf.lay(positions))
            .map(|(&s, p)| positions[s as usize].distance(p))
            .fold(0.0, f32::max)
    }

    /// True once the leaf lies on the cloth at rest.
    pub(crate) fn done(&self) -> bool {
        self.rest == Rest::Done
    }

    /// One animation frame: `at_rest` says that the cloth is at rest, `stepped` that it moved.
    /// Returns true if the leaf moved.
    pub(crate) fn advance(
        &mut self,
        cloth: &mut Cloth,
        gpu: &GpuShared,
        at_rest: bool,
        stepped: bool,
    ) -> bool {
        if !at_rest {
            self.rest = Rest::Not;
        } else if self.rest == Rest::Not {
            // A read on its way has the cloth before it came to rest.
            self.read = None;
            self.rest = Rest::Reading;
        }
        self.take();
        self.since += u32::from(stepped);
        let due = match self.rest {
            Rest::Not => self.since >= EVERY,
            Rest::Reading => true,
            Rest::Easing | Rest::Done => false,
        };
        if due && self.read.is_none() {
            self.since = 0;
            self.read = Some(read(cloth, gpu));
        }
        self.ease(cloth, gpu)
    }

    /// The read that came back, laid: the leaf's new goal.
    fn take(&mut self) {
        let Some(bytes) = self.read.as_ref().and_then(|read| read.take()) else {
            return;
        };
        self.read = None;
        if let Ok(bytes) = bytes {
            let positions = vec3_positions(&bytes);
            let fits = self
                .leaf
                .slots()
                .iter()
                .all(|&s| (s as usize) < positions.len());
            if fits && self.leaf.is_sewn(&positions) {
                self.goal = Some(self.leaf.lay(&positions));
            }
        }
        // Without a goal (the read failed, or the garment is not sewn to the collar) the leaf
        // stays where it is.
        if self.rest == Rest::Reading {
            self.rest = Rest::Easing;
        }
    }

    /// The leaf a part of its way to its goal.
    fn ease(&mut self, cloth: &mut Cloth, gpu: &GpuShared) -> bool {
        let Some(goal) = &self.goal else {
            if self.rest == Rest::Easing {
                self.rest = Rest::Done;
            }
            return false;
        };
        if self.shown == *goal {
            if self.rest == Rest::Easing {
                self.rest = Rest::Done;
            }
            return false;
        }
        let near = self
            .shown
            .iter()
            .zip(goal)
            .all(|(a, b)| a.distance(*b) * (1.0 - EASE) < THERE);
        if near {
            self.shown.clone_from(goal);
        } else {
            for (at, &to) in self.shown.iter_mut().zip(goal) {
                *at = at.lerp(to, EASE);
            }
        }
        let moves: Vec<(u32, Vec3)> = self
            .leaf
            .slots()
            .iter()
            .copied()
            .zip(self.shown.iter().copied())
            .collect();
        cloth.move_slots(gpu, &moves);
        true
    }
}

/// Sends a read of the cloth's positions; its bytes arrive in the returned cell.
fn read(cloth: &Cloth, gpu: &GpuShared) -> Back {
    let read = cloth.read_positions(gpu);
    let back = Back::default();
    let into = back.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let bytes = read.await;
        *into.borrow_mut() = Some(bytes);
    });
    back
}
