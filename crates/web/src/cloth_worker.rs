//! The cloth worker (ticket 41): without WebGPU, the CPU solver ([`toile_sim::CpuSolver`], the
//! reference of the GPU solver) runs in a Web Worker with its own instance of this module
//! (`app/src/viewport/cloth-worker.ts`), so the page never waits for a frame. The page
//! (`cpu_cloth.rs`) sends the setup, the drag and one step at a time; the worker sends back each
//! frame's positions and normals and its motion ([`crate::cloth_wire`]).

use std::sync::Arc;

use toile_avatar::scene::smooth_normals;
use toile_sim::gpu::vec4_positions;
use toile_sim::{Body, CpuSolver};
use wasm_bindgen::prelude::*;

use crate::cloth_wire::{FrameHead, Reply, Request, encode_frame, encode_state};

/// The worker's side, without JavaScript (native tests run it).
#[derive(Debug, Default)]
pub(crate) struct ClothRunner {
    body: Option<Arc<Body>>,
    solver: Option<CpuSolver>,
    /// The corners of the solver's triangles (`ClothSetup::draw_indices`), for the normals.
    indices: Vec<u32>,
    /// The time now, ms, to measure each step (the page proposes a larger mesh edge length if the
    /// CPU is slow); none in native tests.
    clock: Option<fn() -> f64>,
}

#[wasm_bindgen]
extern "C" {
    /// `performance.now()` of the worker, ms.
    #[wasm_bindgen(js_namespace = performance, js_name = now)]
    fn performance_now() -> f64;
}

impl ClothRunner {
    /// The avatar's collision field for the setups that collide.
    pub(crate) fn set_body(&mut self, body: Body) {
        self.body = Some(Arc::new(body));
    }

    /// Does what `request` asks; returns the reply to send (its bytes), if it has one.
    pub(crate) fn handle(&mut self, request: Request) -> Result<Option<Vec<u8>>, String> {
        match request {
            Request::Setup {
                params,
                mut setup,
                body,
            } => {
                if body {
                    setup.body = Some(
                        self.body
                            .clone()
                            .ok_or("The cloth worker has no collision field.")?,
                    );
                }
                self.indices = setup.draw_indices();
                self.solver = Some(CpuSolver::new(*setup, params));
            }
            Request::Clear => {
                self.solver = None;
                self.indices = Vec::new();
            }
            Request::Reset => {
                if let Some(solver) = &mut self.solver {
                    solver.reset();
                }
            }
            Request::State(state) => {
                if let Some(solver) = &mut self.solver {
                    solver.set_state(&state);
                }
            }
            Request::Drag(drag) => {
                if let Some(solver) = &mut self.solver {
                    solver.set_drag(drag);
                }
            }
            Request::Step { epoch, frames } => {
                let Some(solver) = &mut self.solver else {
                    // Every step gets its frame (the page counts the steps that are out).
                    let head = FrameHead {
                        epoch,
                        frames: 0,
                        rms_speed: 0.0,
                        max_speed: 0.0,
                        ms: 0.0,
                    };
                    return Ok(Some(encode_frame(&head, &[], &[])));
                };
                let start = self.clock.map(|now| now());
                for _ in 0..frames {
                    solver.frame();
                }
                let ms = match (self.clock, start) {
                    (Some(now), Some(start)) if frames > 0 => {
                        ((now() - start) / f64::from(frames)) as f32
                    }
                    _ => 0.0,
                };
                let head = FrameHead {
                    epoch,
                    frames: solver.frames(),
                    rms_speed: solver.rms_speed(),
                    max_speed: solver.max_speed(),
                    ms,
                };
                let positions = bytemuck::cast_slice(&solver.x);
                let normals = smooth_normals(positions, &self.indices);
                return Ok(Some(encode_frame(&head, positions, &normals)));
            }
            Request::ReadState { id } => {
                let bytes = self
                    .solver
                    .as_ref()
                    .map(|s| encode_state(&s.state()))
                    .unwrap_or_default();
                return Ok(Some(Reply::Read { id, bytes }.encode()));
            }
            Request::ReadPositions { id } => {
                let positions = self
                    .solver
                    .as_ref()
                    .map(|s| vec4_positions(&s.x))
                    .unwrap_or_default();
                let bytes = bytemuck::cast_slice(&positions).to_vec();
                return Ok(Some(Reply::Read { id, bytes }.encode()));
            }
        }
        Ok(None)
    }
}

/// The cloth worker's solver, for `cloth-worker.ts`: `handle(message)` takes a message of the
/// page (the bytes of an `ArrayBuffer`) and returns the reply to post back (transfer its buffer),
/// or `undefined`.
#[wasm_bindgen]
#[derive(Debug)]
pub struct ClothWorker {
    runner: ClothRunner,
}

impl Default for ClothWorker {
    fn default() -> Self {
        Self::new()
    }
}

#[wasm_bindgen]
impl ClothWorker {
    #[wasm_bindgen(constructor)]
    pub fn new() -> ClothWorker {
        ClothWorker {
            runner: ClothRunner {
                clock: Some(performance_now),
                ..ClothRunner::default()
            },
        }
    }

    /// Takes the avatar's collision field (the bytes of `bodyField()`, copied once into the
    /// field) for the setups that collide. Throws an `Error` if the bytes are not a field.
    #[wasm_bindgen(js_name = setBody)]
    pub fn set_body(&mut self, field: &js_sys::Uint8Array) -> Result<(), JsError> {
        self.runner.set_body(crate::simulation::body_of(field)?);
        Ok(())
    }

    /// Does what the page's message asks. Throws an `Error` if the message is damaged.
    pub fn handle(&mut self, message: &[u8]) -> Result<Option<Vec<u8>>, JsError> {
        let request = Request::decode(message).map_err(|e| JsError::new(&e.to_string()))?;
        self.runner.handle(request).map_err(|e| JsError::new(&e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{DVec2, DVec3, Vec3};
    use toile_sim::lab::{grain, piece, strip};
    use toile_sim::{ClothSetup, Drag, Fabric, SimParams};

    use crate::cloth_wire::{Frame, decode_state};

    /// A strip held at one corner, level, above a ball (with the ball's collision field).
    fn strip_over_a_ball() -> ClothSetup {
        let mesh = strip(DVec2::X, 0.0, 80.0, 30.0, &[], 10.0);
        let (warp, weft) = grain(20.0);
        let positions = mesh
            .positions
            .iter()
            .map(|p| Vec3::new(p.x as f32, 0.0, p.y as f32) * 1.0e-3 + Vec3::Y)
            .collect();
        let mut setup = ClothSetup::build(&[piece(
            &mesh,
            Fabric::COTTON,
            (warp, weft),
            positions,
            vec![0],
        )]);
        let centre = DVec3::new(0.05, 0.97, 0.0);
        setup.body = Some(Arc::new(Body::from_distance(
            |p| (p - centre).length() - 0.02,
            DVec3::new(0.0, 0.9, -0.06),
            DVec3::new(0.12, 1.02, 0.06),
            0.005,
            0.0,
        )));
        setup
    }

    /// Sends `request` to the worker through the wire, as the page does, and reads the reply back.
    fn send(runner: &mut ClothRunner, request: Request) -> Option<Reply> {
        let request = Request::decode(&request.encode()).expect("a request");
        let reply = runner.handle(request).expect("the worker takes it")?;
        Some(Reply::decode(&reply).expect("a reply"))
    }

    fn step(runner: &mut ClothRunner, frames: u32) -> Frame {
        match send(runner, Request::Step { epoch: 1, frames }) {
            Some(Reply::Frame(frame)) => frame,
            reply => panic!("a step gives a frame, not {reply:?}"),
        }
    }

    fn read(runner: &mut ClothRunner, request: Request) -> Vec<u8> {
        match send(runner, request) {
            Some(Reply::Read { bytes, .. }) => bytes,
            reply => panic!("a read gives bytes, not {reply:?}"),
        }
    }

    /// Ticket 41: the cloth of the worker is the CPU reference's, bit for bit (the body, a drag
    /// and its release, a step of several frames, a reset and a state that comes back).
    #[test]
    fn the_worker_simulates_the_cloth_of_the_cpu_reference() {
        let setup = strip_over_a_ball();
        let params = SimParams::default();
        let mut reference = CpuSolver::new(setup.clone(), params);
        let mut runner = ClothRunner::default();
        // The field goes as its bytes (not a message of the wire).
        let bytes = setup.body.as_ref().expect("a body").to_bytes();
        runner.set_body(Body::from_bytes(&bytes).expect("a field"));
        let without_body = ClothSetup {
            body: None,
            ..setup.clone()
        };
        let request = Request::Setup {
            params,
            setup: Box::new(without_body.clone()),
            body: true,
        };
        assert_eq!(send(&mut runner, request), None);

        let far = setup.vertex_count() as u32 - 1;
        let target = setup.positions[far as usize] + Vec3::new(0.0, 0.05, 0.02);
        let drag = Drag::vertex(far, target, Drag::STIFFNESS).for_setup(&setup);
        assert!(drag.is_some());
        let indices = setup.draw_indices();
        let check = |frame: &Frame, reference: &CpuSolver| {
            let head = &frame.head;
            assert_eq!(head.epoch, 1);
            assert_eq!(head.frames, reference.frames());
            assert_eq!(frame.positions, reference.x, "frame {}", head.frames);
            assert_eq!(
                frame.normals,
                smooth_normals(bytemuck::cast_slice(&reference.x), &indices)
            );
            assert_eq!(head.rms_speed, reference.rms_speed());
            assert_eq!(head.max_speed, reference.max_speed());
            assert_eq!(head.ms, 0.0, "no clock natively");
        };
        for n in 0..60 {
            if n == 20 {
                reference.set_drag(drag.clone());
                assert_eq!(send(&mut runner, Request::Drag(drag.clone())), None);
            }
            if n == 40 {
                reference.set_drag(None);
                assert_eq!(send(&mut runner, Request::Drag(None)), None);
            }
            reference.frame();
            check(&step(&mut runner, 1), &reference);
        }
        for _ in 0..3 {
            reference.frame();
        }
        check(&step(&mut runner, 3), &reference);

        // The ball holds the strip up: without it, the cloth is elsewhere.
        let mut falls = CpuSolver::new(without_body, params);
        for _ in 0..reference.frames() {
            falls.frame();
        }
        let apart = falls
            .x
            .iter()
            .zip(&reference.x)
            .map(|(a, b)| a.distance(*b))
            .fold(0.0, f32::max);
        assert!(apart > 0.01, "the ball moved the cloth by {apart} m");

        // The state goes out and back (a re-mesh, ticket 19), as do the positions (vec4).
        let state = decode_state(&read(&mut runner, Request::ReadState { id: 7 })).unwrap();
        assert_eq!(state, reference.state());
        let positions = read(&mut runner, Request::ReadPositions { id: 8 });
        let floats: &[f32] = bytemuck::cast_slice(&positions);
        assert_eq!(floats.len(), 4 * reference.x.len());
        assert_eq!(&floats[4..7], &reference.x[1].to_array());
        assert_eq!(
            send(&mut runner, Request::Reset),
            None,
            "a reset has no reply"
        );
        reference.reset();
        reference.frame();
        check(&step(&mut runner, 1), &reference);
        assert_eq!(send(&mut runner, Request::State(state.clone())), None);
        reference.set_state(&state);
        for _ in 0..5 {
            reference.frame();
            check(&step(&mut runner, 1), &reference);
        }
    }

    #[test]
    fn a_setup_with_a_body_needs_the_field_first() {
        let setup = ClothSetup {
            body: None,
            ..strip_over_a_ball()
        };
        let mut runner = ClothRunner::default();
        let request = Request::Setup {
            params: SimParams::default(),
            setup: Box::new(setup),
            body: true,
        };
        assert!(runner.handle(request).is_err());
        // Without a cloth a step still gets its (empty) frame: the page counts the steps out.
        let frame = step(&mut runner, 1);
        assert!(frame.positions.is_empty());
        assert_eq!(send(&mut runner, Request::Clear), None);
    }
}
