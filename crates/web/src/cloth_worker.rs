//! The cloth worker (ticket 41): without WebGPU, the CPU solver ([`toile_sim::CpuSolver`], the
//! reference of the GPU solver) runs in a Web Worker with its own instance of this module
//! (`app/src/viewport/cloth-worker.ts`), so the page never waits for a frame. The page
//! (`cpu_cloth.rs`) sends the setup, the drag and one step at a time; the worker sends back each
//! frame's positions and normals and its motion ([`crate::cloth_wire`]).

use std::sync::Arc;

use toile_avatar::scene::smooth_normals_into;
use toile_sim::gpu::vec4_positions;
use toile_sim::{Body, CpuSolver};
use wasm_bindgen::prelude::*;

use crate::cloth_wire::{FrameHead, Request, encode_frame, encode_read, encode_state};

/// The worker's side, without JavaScript (native tests run it).
#[derive(Debug, Default)]
pub(crate) struct ClothRunner {
    body: Option<Arc<Body>>,
    cloth: Option<Running>,
    /// The time now, ms, to measure each step (the page proposes a larger mesh edge length if the
    /// CPU is slow); none in native tests.
    clock: Option<fn() -> f64>,
    /// The normals of the last frame and the last reply, kept (no allocation for each frame).
    normals: Vec<[f32; 3]>,
    reply: Vec<u8>,
}

/// The worker's cloth: its solver and the corners of its triangles (`ClothSetup::draw_indices`,
/// for the normals).
#[derive(Debug)]
struct Running {
    solver: CpuSolver,
    indices: Vec<u32>,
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
    pub(crate) fn handle(&mut self, request: Request) -> Result<Option<&[u8]>, String> {
        let solver = self.cloth.as_mut().map(|cloth| &mut cloth.solver);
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
                let indices = setup.draw_indices();
                self.cloth = Some(Running {
                    solver: CpuSolver::new(*setup, params),
                    indices,
                });
            }
            Request::Clear => self.cloth = None,
            Request::Reset => {
                if let Some(solver) = solver {
                    solver.reset();
                }
            }
            Request::State(state) => {
                if let Some(solver) = solver {
                    solver.set_state(&state);
                }
            }
            Request::Drag(drag) => {
                if let Some(solver) = solver {
                    solver.set_drag(drag);
                }
            }
            Request::Step { epoch, frames } => {
                let mut head = FrameHead {
                    epoch,
                    frames: 0,
                    rms_speed: 0.0,
                    max_speed: 0.0,
                    ms: 0.0,
                };
                // Every step gets its frame (the page counts the steps that are out).
                let Some(Running { solver, indices }) = &mut self.cloth else {
                    encode_frame(&head, &[], &[], &mut self.reply);
                    return Ok(Some(&self.reply));
                };
                let start = self.clock.map(|now| now());
                for _ in 0..frames {
                    solver.frame();
                }
                if let (Some(now), Some(start)) = (self.clock, start)
                    && frames > 0
                {
                    head.ms = ((now() - start) / f64::from(frames)) as f32;
                }
                head.frames = solver.frames();
                head.rms_speed = solver.rms_speed();
                head.max_speed = solver.max_speed();
                let positions = bytemuck::cast_slice(&solver.x);
                smooth_normals_into(positions, indices, &mut self.normals);
                encode_frame(&head, positions, &self.normals, &mut self.reply);
                return Ok(Some(&self.reply));
            }
            Request::ReadState { id } => {
                let state = solver.map(|s| encode_state(&s.state())).unwrap_or_default();
                self.reply = encode_read(id, &state);
                return Ok(Some(&self.reply));
            }
            Request::ReadPositions { id } => {
                let positions = solver.map(|s| vec4_positions(&s.x)).unwrap_or_default();
                self.reply = encode_read(id, bytemuck::cast_slice(&positions));
                return Ok(Some(&self.reply));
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

    /// Takes the avatar's collision field (the bytes of `bodyField(shape)`, copied once into the
    /// field) for the setups that collide. Throws an `Error` if the bytes are not a field.
    #[wasm_bindgen(js_name = setBody)]
    pub fn set_body(&mut self, field: &js_sys::Uint8Array) -> Result<(), JsError> {
        self.runner.set_body(crate::simulation::body_of(field)?);
        Ok(())
    }

    /// Does what the page's message asks. Throws an `Error` if the message is damaged.
    pub fn handle(&mut self, message: &[u8]) -> Result<Option<js_sys::Uint8Array>, JsError> {
        let request = Request::decode(message).map_err(|e| JsError::new(&e.to_string()))?;
        let reply = self.runner.handle(request).map_err(|e| JsError::new(&e))?;
        Ok(reply.map(js_sys::Uint8Array::from))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{DVec3, Vec3};
    use toile_sim::{ClothSetup, Drag, SimParams};

    use toile_avatar::scene::smooth_normals;

    use crate::cloth_wire::tests::strip_setup;
    use crate::cloth_wire::{FRAME_START, decode_read, decode_state, frame_lists, read_frame_head};

    /// The wire's strip, held at one corner, level, above a ball (with the ball's collision field).
    fn strip_over_a_ball() -> ClothSetup {
        let mut setup = strip_setup();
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

    /// Sends `request` to the worker through the wire, as the page does; the reply's bytes.
    fn send(runner: &mut ClothRunner, request: Request) -> Option<Vec<u8>> {
        let request = Request::decode(&request.encode()).expect("a request");
        let reply = runner.handle(request).expect("the worker takes it")?;
        Some(reply.to_vec())
    }

    /// A frame as the page reads it: its head, then the positions and normals of `vertices`.
    struct Frame {
        epoch: u64,
        frames: u64,
        rms_speed: f32,
        max_speed: f32,
        ms: f32,
        positions: Vec<Vec3>,
        normals: Vec<[f32; 3]>,
    }

    fn step(runner: &mut ClothRunner, frames: u32, vertices: usize) -> Frame {
        let bytes = send(runner, Request::Step { epoch: 1, frames }).expect("a step gives a frame");
        let head = read_frame_head(&bytes[..FRAME_START]).expect("a frame");
        let [positions, normals] = frame_lists(vertices);
        assert_eq!(bytes.len(), normals.end, "the frame of {vertices} vertices");
        Frame {
            epoch: head.epoch,
            frames: head.frames,
            rms_speed: head.rms_speed,
            max_speed: head.max_speed,
            ms: head.ms,
            positions: bytemuck::pod_collect_to_vec(&bytes[positions]),
            normals: bytemuck::pod_collect_to_vec(&bytes[normals]),
        }
    }

    fn read(runner: &mut ClothRunner, request: Request) -> Vec<u8> {
        let reply = send(runner, request).expect("a read gives bytes");
        decode_read(&reply).expect("a read reply").1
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
        let vertices = setup.vertex_count();
        let check = |frame: &Frame, reference: &CpuSolver| {
            assert_eq!(frame.epoch, 1);
            assert_eq!(frame.frames, reference.frames());
            assert_eq!(frame.positions, reference.x, "frame {}", frame.frames);
            assert_eq!(
                frame.normals,
                smooth_normals(bytemuck::cast_slice(&reference.x), &indices)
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
            check(&step(&mut runner, 1, vertices), &reference);
        }
        for _ in 0..3 {
            reference.frame();
        }
        check(&step(&mut runner, 3, vertices), &reference);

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
        check(&step(&mut runner, 1, vertices), &reference);
        assert_eq!(send(&mut runner, Request::State(state.clone())), None);
        reference.set_state(&state);
        for _ in 0..5 {
            reference.frame();
            check(&step(&mut runner, 1, vertices), &reference);
        }
    }

    /// Ticket 46: a strip folded over onto itself, its first part pinned (a table): the worker's
    /// cloth collides with itself as the CPU reference's does, bit for bit.
    #[test]
    fn the_worker_collides_the_cloth_with_itself_as_the_cpu_reference_does() {
        use toile_sim::Fabric;
        use toile_sim::lab::{grain, piece, strip};
        let mesh = strip(glam::DVec2::X, 0.0, 200.0, 60.0, &[], 10.0);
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
            ClothSetup::build(&[piece(&mesh, Fabric::COTTON, (warp, weft), positions, pins)])
                .with_cloth_collision(true);
        let params = SimParams::default();
        let mut reference = CpuSolver::new(setup.clone(), params);
        let mut runner = ClothRunner::default();
        let vertices = setup.vertex_count();
        let request = Request::Setup {
            params,
            setup: Box::new(setup),
            body: false,
        };
        assert_eq!(send(&mut runner, request), None);
        let mut contacts = 0;
        for _ in 0..90 {
            reference.frame();
            contacts = contacts.max(reference.contacts().map_or(0, |c| c.count()));
            let frame = step(&mut runner, 1, vertices);
            assert_eq!(frame.positions, reference.x, "frame {}", frame.frames);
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
            params: SimParams::default(),
            setup: Box::new(setup),
            body: true,
        };
        assert!(runner.handle(request).is_err());
        // Without a cloth a step still gets its (empty) frame: the page counts the steps out.
        let frame = step(&mut runner, 1, 0);
        assert!(frame.positions.is_empty());
        assert_eq!(send(&mut runner, Request::Clear), None);
    }
}
