//! The finer cloth of a final picture (v2 ticket 32): the pieces meshed again with half their edge
//! length (10 mm for the app's 20 mm), going on from the drape as it is, and settled in a cloth of
//! its own. The design, its meshes, its cloth and the view do not change.
//!
//! JavaScript (app/src/mockup/fine.ts): `studioDrape`, `startFine`, `stepFine` until the cloth is
//! still, `keepFine` (the drape of the pictures from then on), `dropFine`.

use std::rc::Rc;

use js_sys::Promise;
use toile_sim::SimParams;
use toile_sim::gpu::RestWatch;
use wasm_bindgen::prelude::*;

use crate::cloth::Cloth;
use crate::collar::Collar;
use crate::cpu_cloth::WorkerLink;
use crate::simulation::keep_state;
use crate::{Engine, ViewportCanvas};

/// The edge length of the finer mesh over the design's.
const SCALE: f64 = 0.5;

/// The finer cloth while it settles.
#[derive(Debug)]
pub(crate) struct Fine {
    cloth: Cloth,
    collar: Option<Collar>,
    rest: RestWatch,
    at_rest: bool,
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
        let cloth = self.new_cloth(setup, Some(&state), SimParams::INTERACTIVE, link)?;
        self.fine = Some(Box::new(Fine {
            cloth,
            collar,
            rest: RestWatch::default(),
            at_rest: false,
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
        fine.cloth
            .motions(|motion| *at_rest |= rest.observe(&motion, frame_time));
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
        // The view does not draw this cloth, so its buffers can go now.
        if let Some(fine) = self.fine.take()
            && let Cloth::Gpu(cloth) = fine.cloth
        {
            cloth.destroy();
        }
    }
}
