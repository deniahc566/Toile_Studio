//! The finer cloth of a final picture (v2 ticket 32): the pieces meshed again with half their edge
//! length (10 mm for the app's 20 mm), going on from the drape as it is, and settled in a cloth of
//! its own. The design, its meshes, its cloth and the view do not change.
//!
//! JavaScript (app/src/mockup/fine.ts): `studioDrape`, `startFine`, `stepFine` until the cloth is
//! still, `keepFine` (the drape of the pictures from then on), `dropFine`.

use std::rc::Rc;

use js_sys::Promise;
use toile_sim::gpu::RestWatch;
use toile_sim::{ClothSetup, ClothState, SimParams};
use wasm_bindgen::prelude::*;

use crate::cloth::Cloth;
use crate::collar::Collar;
use crate::cpu_cloth::WorkerLink;
use crate::simulation::keep_state;
use crate::{Engine, ViewportCanvas};

/// The edge length of the finer mesh over the design's.
const SCALE: f64 = 0.5;

/// A finer cloth with a vertex faster than this, m/s, has blown up: a drape that goes on moves at
/// a few m/s at most.
const BLOWN_UP: f32 = 10.0;

/// The frames after which a finer cloth that did not blow up is past it: its seams have long
/// closed.
const PAST_IT: u64 = 90;

/// The finer cloth while it settles.
#[derive(Debug)]
pub(crate) struct Fine {
    cloth: Cloth,
    collar: Option<Collar>,
    rest: RestWatch,
    at_rest: bool,
    /// What the cloth starts again from if it blows up: `None` once it did, or is past it.
    again: Option<Again>,
}

/// The finer cloth's setup, its start with the seams soft as in a new cloth, and its worker.
#[derive(Debug)]
struct Again {
    setup: ClothSetup,
    state: ClothState,
    link: Option<Rc<WorkerLink>>,
}

#[wasm_bindgen]
impl ViewportCanvas {
    /// True if `startFine` needs a cloth worker (no WebGPU).
    #[wasm_bindgen(getter, js_name = fineNeedsWorker)]
    pub fn fine_needs_worker(&self) -> bool {
        self.gpu.cpu_solver()
    }

    /// Makes the finer cloth from the drape that `studioDrape` kept; `worker` simulates it
    /// without WebGPU. Returns its number of vertices.
    #[wasm_bindgen(js_name = startFine)]
    pub fn start_fine(
        &mut self,
        engine: &Engine,
        worker: Option<web_sys::Worker>,
    ) -> Result<usize, JsValue> {
        self.fine = None;
        let (setup, state) = {
            let drape = self.studio.borrow();
            let (old, state) = drape
                .as_ref()
                .ok_or_else(|| JsError::new("No drape is kept."))?;
            self.finer_cloth(engine, (old, state), SCALE)
                .map_err(|e| JsError::new(&e))?
        };
        let mut collar = {
            let core = engine.core.borrow();
            Collar::new(&setup, core.sized())
        };
        let mut state = state;
        if let Some(collar) = &mut collar {
            collar.lay_on(&mut state.positions);
        }
        let vertices = setup.vertex_count();
        // `new_cloth` sends the worker the body.
        let link = worker.map(|worker| Rc::new(WorkerLink::new(worker, None)));
        let again = Some(Again {
            state: ClothState {
                springs: setup.springs.clone(),
                ..state.clone()
            },
            setup: setup.clone(),
            link: link.clone(),
        });
        let cloth = self.new_cloth(setup, Some(&state), SimParams::INTERACTIVE, link)?;
        self.fine = Some(Box::new(Fine {
            cloth,
            collar,
            rest: RestWatch::default(),
            at_rest: false,
            again,
        }));
        Ok(vertices)
    }

    /// Steps the finer cloth once if it finished the last step; never waits. With `stop`, or once
    /// it is at rest, it steps no more and its collar is laid on it. Returns [frames simulated,
    /// 1 once both are done].
    #[wasm_bindgen(js_name = stepFine)]
    pub fn step_fine(&mut self, stop: bool) -> Result<Vec<f64>, JsError> {
        let fine = self
            .fine
            .as_mut()
            .ok_or_else(|| JsError::new("There is no finer cloth."))?;
        fine.at_rest |= stop;
        let stepped = !fine.at_rest && fine.cloth.advance(&self.gpu, false);
        if let Some(collar) = &mut fine.collar {
            collar.advance(&mut fine.cloth, &self.gpu, fine.at_rest, stepped);
        }
        let frame_time = fine.cloth.params().frame_time;
        let (rest, at_rest) = (&mut fine.rest, &mut fine.at_rest);
        let mut blown = false;
        fine.cloth.motions(|motion| {
            blown |= motion.max_speed > BLOWN_UP;
            *at_rest |= rest.observe(&motion, frame_time);
        });
        // A seam carried over closed has its full stiffness at once, which a light vertex of the
        // finer mesh does not always bear (a jacket's armpit, v2 ticket 35): the cloth starts
        // again with the seams soft.
        if blown {
            return match fine.again.take() {
                Some(again) => self.restart_fine(again),
                None => Err(JsError::new("The finer cloth blew up.")),
            };
        }
        if fine.cloth.frames() >= PAST_IT {
            fine.again = None;
        }
        if let Some(error) = fine.cloth.error() {
            return Err(JsError::new(&error));
        }
        let done = fine.at_rest && fine.collar.as_ref().is_none_or(Collar::done);
        Ok(vec![fine.cloth.frames() as f64, f64::from(u8::from(done))])
    }

    /// Keeps the finer cloth's drape as it is for the pictures.
    #[wasm_bindgen(js_name = keepFine, unchecked_return_type = "Promise<boolean>")]
    pub fn keep_fine(&mut self) -> Promise {
        match &self.fine {
            Some(fine) => keep_state(&fine.cloth, &self.gpu, self.studio.clone()),
            None => Promise::resolve(&JsValue::FALSE),
        }
    }

    /// Lets the finer cloth go.
    #[wasm_bindgen(js_name = dropFine)]
    pub fn drop_fine(&mut self) {
        if let Some(fine) = self.fine.take() {
            let_go(fine.cloth);
        }
    }
}

/// Lets a finer cloth go: the view does not draw it, so its GPU buffers can go now; dropping the
/// cloth of a worker tells the worker to let its solver go.
fn let_go(cloth: Cloth) {
    if let Cloth::Gpu(cloth) = cloth {
        cloth.destroy();
    }
}

impl ViewportCanvas {
    /// The finer cloth from its start again, as `step_fine` answers.
    fn restart_fine(&mut self, mut again: Again) -> Result<Vec<f64>, JsError> {
        let Fine {
            cloth, mut collar, ..
        } = *self
            .fine
            .take()
            .ok_or_else(|| JsError::new("There is no finer cloth."))?;
        // The old cloth goes first: with a worker, letting it go after the new one was sent
        // would throw the new one away.
        let_go(cloth);
        if let Some(collar) = &mut collar {
            collar.reset();
            collar.lay_on(&mut again.state.positions);
        }
        let cloth = self
            .new_cloth(
                again.setup,
                Some(&again.state),
                SimParams::INTERACTIVE,
                again.link,
            )
            .map_err(|_| JsError::new("The finer cloth did not start again."))?;
        self.fine = Some(Box::new(Fine {
            cloth,
            collar,
            rest: RestWatch::default(),
            at_rest: false,
            again: None,
        }));
        Ok(vec![0.0, 0.0])
    }
}
