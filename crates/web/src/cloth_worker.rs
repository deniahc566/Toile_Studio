//! The cloth worker (ticket 41): without WebGPU, the CPU solver ([`toile_sim::CpuSolver`], the
//! reference of the GPU solver) runs in a Web Worker with its own instance of this module
//! (`app/src/viewport/cloth-worker.ts`), so the page never waits for a frame. The page
//! (`cpu_cloth.rs`) sends the setup, the drag and one step at a time; the worker sends back each
//! frame's positions and normals and its motion ([`crate::cloth_wire`]).

use std::sync::Arc;

use glam::Vec3;
use toile_sim::{Body, ClothSetup, CpuSolver, KIND_TRIANGLE, split_entry};
use wasm_bindgen::prelude::*;

use crate::cloth_wire::{Frame, Reply, Request, encode_state};

/// The worker's side, without JavaScript (native tests run it).
#[derive(Debug, Default)]
pub(crate) struct ClothRunner {
    body: Option<Arc<Body>>,
    solver: Option<CpuSolver>,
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
    /// Does what `request` asks; returns the reply to send, if it has one.
    pub(crate) fn handle(&mut self, request: Request) -> Result<Option<Reply>, String> {
        match request {
            Request::Body(bytes) => {
                self.body = Some(Arc::new(
                    Body::from_bytes(&bytes).map_err(|e| e.to_string())?,
                ));
            }
            Request::Setup {
                params,
                mut setup,
                body,
                ..
            } => {
                if body {
                    setup.body = Some(
                        self.body
                            .clone()
                            .ok_or("The cloth worker has no collision field.")?,
                    );
                }
                self.solver = Some(CpuSolver::new(*setup, params));
            }
            Request::Clear => self.solver = None,
            Request::Reset { .. } => {
                if let Some(solver) = &mut self.solver {
                    solver.reset();
                }
            }
            Request::State { state, .. } => {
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
                    return Ok(Some(Reply::Frame(Frame {
                        epoch,
                        frames: 0,
                        rms_speed: 0.0,
                        max_speed: 0.0,
                        ms: 0.0,
                        positions: Vec::new(),
                        normals: Vec::new(),
                    })));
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
                return Ok(Some(Reply::Frame(Frame {
                    epoch,
                    frames: solver.frames(),
                    rms_speed: solver.rms_speed(),
                    max_speed: solver.max_speed(),
                    ms,
                    positions: solver.x.iter().map(|p| p.to_array()).collect(),
                    normals: vertex_normals(solver.setup(), &solver.x),
                })));
            }
            Request::ReadState { id } => {
                let bytes = self
                    .solver
                    .as_ref()
                    .map(|s| encode_state(&s.state()))
                    .unwrap_or_default();
                return Ok(Some(Reply::Read { id, bytes }));
            }
            Request::ReadPositions { id } => {
                let floats: Vec<f32> = self
                    .solver
                    .iter()
                    .flat_map(|s| s.x.iter())
                    .flat_map(|p| [p.x, p.y, p.z, 1.0])
                    .collect();
                return Ok(Some(Reply::Read {
                    id,
                    bytes: bytemuck::cast_slice(&floats).to_vec(),
                }));
            }
        }
        Ok(None)
    }
}

/// The unit normal of each slot for drawing: the sum of the face normals of its triangles
/// (area-weighted), as `vertex_normals` in `solver.wgsl`; (0, 0, 1) for a slot without area.
pub(crate) fn vertex_normals(setup: &ClothSetup, x: &[Vec3]) -> Vec<[f32; 3]> {
    (0..setup.vertex_count().min(x.len()))
        .map(|slot| {
            let mut n = Vec3::ZERO;
            for &entry in setup.entries(slot) {
                let (kind, _, element) = split_entry(entry);
                if kind == KIND_TRIANGLE {
                    let t = &setup.triangles[element as usize];
                    let x0 = x[t.v[0] as usize];
                    n += (x[t.v[1] as usize] - x0).cross(x[t.v[2] as usize] - x0);
                }
            }
            let length_squared = n.dot(n);
            if length_squared > 0.0 {
                (n / length_squared.sqrt()).to_array()
            } else {
                [0.0, 0.0, 1.0]
            }
        })
        .collect()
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

    /// Does what the page's message asks. Throws an `Error` if the message is damaged.
    pub fn handle(&mut self, message: &[u8]) -> Result<Option<Vec<u8>>, JsError> {
        let request = Request::decode(message).map_err(|e| JsError::new(&e.to_string()))?;
        let reply = self.runner.handle(request).map_err(|e| JsError::new(&e))?;
        Ok(reply.map(|reply| reply.encode()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{DVec2, DVec3};
    use toile_sim::lab::{grain, piece, strip};
    use toile_sim::{Drag, Fabric, SimParams};

    use crate::cloth_wire::decode_state;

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
        Some(Reply::decode(&reply.encode()).expect("a reply"))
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
        let body = setup.body.as_ref().expect("a body").to_bytes();
        assert_eq!(send(&mut runner, Request::Body(body)), None);
        let without_body = ClothSetup {
            body: None,
            ..setup.clone()
        };
        let request = Request::Setup {
            epoch: 1,
            params,
            setup: Box::new(without_body.clone()),
            body: true,
        };
        assert_eq!(send(&mut runner, request), None);

        let far = setup.vertex_count() as u32 - 1;
        let target = setup.positions[far as usize] + Vec3::new(0.0, 0.05, 0.02);
        let drag = Drag::vertex(far, target, Drag::STIFFNESS).for_setup(&setup);
        assert!(drag.is_some());
        let check = |frame: &Frame, reference: &CpuSolver| {
            assert_eq!(frame.epoch, 1);
            assert_eq!(frame.frames, reference.frames());
            let expected: Vec<[f32; 3]> = reference.x.iter().map(|p| p.to_array()).collect();
            assert_eq!(frame.positions, expected, "frame {}", frame.frames);
            assert_eq!(
                frame.normals,
                vertex_normals(reference.setup(), &reference.x)
            );
            assert_eq!(frame.rms_speed, reference.rms_speed());
            assert_eq!(frame.max_speed, reference.max_speed());
            assert_eq!(frame.ms, 0.0, "no clock natively");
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
            send(&mut runner, Request::Reset { epoch: 1 }),
            None,
            "a reset has no reply"
        );
        reference.reset();
        reference.frame();
        check(&step(&mut runner, 1), &reference);
        let request = Request::State {
            epoch: 1,
            state: state.clone(),
        };
        assert_eq!(send(&mut runner, request), None);
        reference.set_state(&state);
        for _ in 0..5 {
            reference.frame();
            check(&step(&mut runner, 1), &reference);
        }
    }

    /// Ticket 46: a strip folded over onto itself, its first part pinned (a table): the worker's
    /// cloth collides with itself as the CPU reference's does, bit for bit.
    #[test]
    fn the_worker_collides_the_cloth_with_itself_as_the_cpu_reference_does() {
        let mesh = strip(DVec2::X, 0.0, 200.0, 60.0, &[], 10.0);
        let (warp, weft) = grain(0.0);
        let positions: Vec<Vec3> = mesh
            .positions
            .iter()
            .map(|p| {
                let (s, t) = (p.x, p.y);
                let (x, y) = if s <= 80.0 {
                    (s, 0.0)
                } else if s <= 80.0 + std::f64::consts::PI * 15.0 {
                    let a = (s - 80.0) / 15.0;
                    (80.0 + 15.0 * a.sin(), 15.0 * (1.0 - a.cos()))
                } else {
                    (80.0 - (s - 80.0 - std::f64::consts::PI * 15.0), 30.0)
                };
                Vec3::new(x as f32, y as f32, t as f32) * 1.0e-3 + Vec3::Y
            })
            .collect();
        let pins = (0..mesh.vertex_count() as u32)
            .filter(|&v| mesh.positions[v as usize].x <= 80.0)
            .collect();
        let setup =
            ClothSetup::build(&[piece(&mesh, Fabric::COTTON, (warp, weft), positions, pins)]);
        assert!(setup.collision.is_some());
        let params = SimParams::default();
        let mut reference = CpuSolver::new(setup.clone(), params);
        let mut runner = ClothRunner::default();
        let request = Request::Setup {
            epoch: 1,
            params,
            setup: Box::new(setup),
            body: false,
        };
        assert_eq!(send(&mut runner, request), None);
        let mut contacts = 0;
        for _ in 0..90 {
            reference.frame();
            contacts = contacts.max(reference.contacts().map_or(0, |c| c.count()));
            let frame = step(&mut runner, 1);
            let expected: Vec<[f32; 3]> = reference.x.iter().map(|p| p.to_array()).collect();
            assert_eq!(frame.positions, expected, "frame {}", frame.frames);
        }
        assert!(contacts > 50, "{contacts} contacts");
    }

    #[test]
    fn a_setup_with_a_body_needs_the_field_first() {
        let setup = ClothSetup {
            body: None,
            ..strip_over_a_ball()
        };
        let mut runner = ClothRunner::default();
        let request = Request::Setup {
            epoch: 1,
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
