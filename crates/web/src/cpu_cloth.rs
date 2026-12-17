//! The cloth on the CPU (ticket 41), for a browser without WebGPU (WebGL2 has no compute): the
//! page's side of the cloth worker (`cloth_worker.rs`).
//!
//! The page builds the [`ClothSetup`] as with WebGPU (`buildCloth`) and keeps it (the drag's
//! pick, the fit map, the export, the re-mesh need it); the worker runs the CPU solver on a copy.
//! Each `stepCloth()` sends one step and takes the frame that came back; at most two steps are
//! out, so the worker always has the next one and never runs ahead of the animation frames (a
//! slow CPU gives slow motion, as a slow GPU does). The page writes each frame's positions and
//! normals into a [`CpuMesh`] (`queue.write_buffer`), which the 3D view draws as the cloth.
//!
//! The page and the worker share no memory (no `SharedArrayBuffer`, so no cross-origin isolation
//! headers): each message is one transferred `ArrayBuffer` ([`crate::cloth_wire`]).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Arc;

use glam::Vec3;
use js_sys::{Array, Function, Promise, Uint8Array};
use toile_render::{CpuMesh, MeshBuffers};
use toile_sim::gpu::Motion;
use toile_sim::{Body, ClothSetup, ClothState, Drag, SimParams};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

use crate::cloth_wire::{Frame, Reply, Request, decode_state};
use crate::cloth_worker::vertex_normals;
use crate::gpu::GpuShared;

/// Bytes on their way back from the GPU or the worker.
pub(crate) type Read = Pin<Box<dyn Future<Output = Result<Vec<u8>, String>>>>;

/// The most steps that are out at a time.
const STEPS_OUT: u32 = 2;

/// The worker's frame time is measured after this many frames of a cloth (the browser compiles
/// and warms up first)...
const WARM_UP_FRAMES: u64 = 10;
/// ...over this many frames.
const TIMED_FRAMES: u32 = 30;

/// The cloth worker of one 3D canvas: the JavaScript `Worker` (`app/src/viewport/cloth-worker.ts`,
/// which JavaScript starts and gives to `ViewportCanvas.setClothWorker`) and what came back.
pub(crate) struct WorkerLink {
    worker: web_sys::Worker,
    inbox: Rc<RefCell<Inbox>>,
    /// The avatar's collision field that was sent last (ticket 44: a new avatar has a new one).
    body_sent: RefCell<Option<Arc<Body>>>,
    /// The last epoch given out: frames of another epoch are dropped.
    epoch: Cell<u64>,
    _on_message: Closure<dyn FnMut(web_sys::MessageEvent)>,
    _on_error: Closure<dyn FnMut(web_sys::Event)>,
}

impl std::fmt::Debug for WorkerLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WorkerLink").finish_non_exhaustive()
    }
}

/// What the worker sent back and the page did not take yet.
#[derive(Default)]
struct Inbox {
    /// The epoch of the cloth now.
    epoch: u64,
    /// The newest frame of that epoch.
    frame: Option<Frame>,
    /// Its motion readings, in order.
    motions: Vec<Motion>,
    /// Steps sent whose frame did not come back.
    out: u32,
    /// The worker's time for the frames after the warm-up, ms, and their count.
    solve_ms: f64,
    timed: u32,
    next_id: u32,
    /// The reads that wait: resolve and reject.
    reads: HashMap<u32, (Function, Function)>,
    /// Why the worker stopped, once it did.
    error: Option<String>,
    /// Called when a frame came (the 3D view draws it).
    on_frame: Option<Function>,
}

impl Inbox {
    /// Takes a reply; returns the functions to call after the inbox is let go.
    fn receive(&mut self, reply: Reply) -> Vec<(Function, JsValue)> {
        match reply {
            Reply::Frame(frame) => {
                self.out = self.out.saturating_sub(1);
                if frame.epoch != self.epoch {
                    return Vec::new();
                }
                if frame.frames > WARM_UP_FRAMES && self.timed < TIMED_FRAMES && frame.ms > 0.0 {
                    self.solve_ms += f64::from(frame.ms);
                    self.timed += 1;
                }
                self.motions.push(Motion {
                    frame: frame.frames,
                    rms_speed: frame.rms_speed,
                    max_speed: frame.max_speed,
                });
                self.frame = Some(frame);
                self.on_frame
                    .iter()
                    .map(|f| (f.clone(), JsValue::UNDEFINED))
                    .collect()
            }
            Reply::Read { id, bytes } => match self.reads.remove(&id) {
                Some((resolve, _)) => vec![(resolve, Uint8Array::from(&bytes[..]).into())],
                None => Vec::new(),
            },
        }
    }

    /// The worker stopped: every read fails.
    fn fail(&mut self, error: String) -> Vec<(Function, JsValue)> {
        let calls = self
            .reads
            .drain()
            .map(|(_, (_, reject))| (reject, js_sys::Error::new(&error).into()))
            .chain(
                self.on_frame
                    .iter()
                    .map(|f| (f.clone(), JsValue::UNDEFINED)),
            )
            .collect();
        self.error.get_or_insert(error);
        calls
    }
}

fn call_all(calls: Vec<(Function, JsValue)>) {
    for (function, argument) in calls {
        let _ = function.call1(&JsValue::UNDEFINED, &argument);
    }
}

impl WorkerLink {
    /// Takes `worker` (started, with the engine module given): from now on its messages come
    /// here. `on_frame` is called when a frame comes back.
    pub(crate) fn new(worker: web_sys::Worker, on_frame: Option<Function>) -> Self {
        let inbox = Rc::new(RefCell::new(Inbox {
            on_frame,
            ..Inbox::default()
        }));
        let on_message = {
            let inbox = inbox.clone();
            Closure::<dyn FnMut(web_sys::MessageEvent)>::new(move |event: web_sys::MessageEvent| {
                let data = event.data();
                let calls = match data.dyn_ref::<js_sys::ArrayBuffer>() {
                    Some(buffer) => match Reply::decode(&Uint8Array::new(buffer).to_vec()) {
                        Ok(reply) => inbox.borrow_mut().receive(reply),
                        Err(e) => inbox.borrow_mut().fail(e.to_string()),
                    },
                    // `{ type: "error", error }` from cloth-worker.ts.
                    None => {
                        let error = js_sys::Reflect::get(&data, &"error".into())
                            .ok()
                            .and_then(|e| e.as_string())
                            .unwrap_or_else(|| "The cloth worker stopped.".to_owned());
                        inbox.borrow_mut().fail(error)
                    }
                };
                call_all(calls);
            })
        };
        let on_error = {
            let inbox = inbox.clone();
            Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
                event.prevent_default();
                let message = js_sys::Reflect::get(&event, &"message".into())
                    .ok()
                    .and_then(|m| m.as_string())
                    .filter(|m| !m.is_empty())
                    .unwrap_or_else(|| "The cloth worker did not start.".to_owned());
                let calls = inbox.borrow_mut().fail(message);
                call_all(calls);
            })
        };
        worker.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
        worker.set_onerror(Some(on_error.as_ref().unchecked_ref()));
        Self {
            worker,
            inbox,
            body_sent: RefCell::new(None),
            epoch: Cell::new(0),
            _on_message: on_message,
            _on_error: on_error,
        }
    }

    /// Why the worker stopped, if it did (then a new one is needed).
    pub(crate) fn error(&self) -> Option<String> {
        self.inbox.borrow().error.clone()
    }

    fn post(&self, request: &Request) {
        if self.inbox.borrow().error.is_some() {
            return;
        }
        let bytes = Uint8Array::from(&request.encode()[..]);
        let buffer = bytes.buffer();
        if let Err(error) = self
            .worker
            .post_message_with_transfer(&buffer, &Array::of1(&buffer))
        {
            let message = error
                .dyn_ref::<js_sys::Error>()
                .map(|e| String::from(e.message()))
                .unwrap_or_else(|| "The cloth worker cannot take a message.".to_owned());
            let calls = self.inbox.borrow_mut().fail(message);
            call_all(calls);
        }
    }

    /// Sends the avatar's collision field before the first setup that collides with it: once
    /// per field (ticket 44: the field of a new avatar goes again).
    pub(crate) fn send_body(&self, body: &Arc<Body>) {
        let mut sent = self.body_sent.borrow_mut();
        if sent.as_ref().is_none_or(|last| !Arc::ptr_eq(last, body)) {
            self.post(&Request::Body(body.to_bytes()));
            *sent = Some(body.clone());
        }
    }

    /// The cloth is removed: the worker lets its solver go.
    pub(crate) fn clear(&self) {
        self.next_epoch();
        self.post(&Request::Clear);
    }

    /// A new epoch: frames of the cloth before are dropped from now on.
    fn next_epoch(&self) -> u64 {
        let epoch = self.epoch.get() + 1;
        self.epoch.set(epoch);
        let mut inbox = self.inbox.borrow_mut();
        inbox.epoch = epoch;
        inbox.frame = None;
        inbox.motions.clear();
        inbox.solve_ms = 0.0;
        inbox.timed = 0;
        epoch
    }

    /// Asks the worker for bytes; the future resolves when they come.
    fn read(&self, request: impl FnOnce(u32) -> Request) -> Read {
        if let Some(error) = self.error() {
            return Box::pin(std::future::ready(Err(error)));
        }
        let id = {
            let mut inbox = self.inbox.borrow_mut();
            inbox.next_id = inbox.next_id.wrapping_add(1);
            inbox.next_id
        };
        let promise = Promise::new(&mut |resolve, reject| {
            self.inbox.borrow_mut().reads.insert(id, (resolve, reject));
        });
        self.post(&request(id));
        Box::pin(async move {
            let value = wasm_bindgen_futures::JsFuture::from(promise)
                .await
                .map_err(|e| {
                    e.dyn_ref::<js_sys::Error>()
                        .map(|e| String::from(e.message()))
                        .unwrap_or_else(|| "The cloth worker stopped.".to_owned())
                })?;
            Ok(Uint8Array::new(&value).to_vec())
        })
    }
}

impl Drop for WorkerLink {
    fn drop(&mut self) {
        self.worker.set_onmessage(None);
        self.worker.set_onerror(None);
        self.worker.terminate();
    }
}

/// The cloth of a canvas without WebGPU: its setup, what it looks like now, and its worker.
#[derive(Debug)]
pub(crate) struct CpuCloth {
    link: Rc<WorkerLink>,
    setup: ClothSetup,
    params: SimParams,
    epoch: u64,
    frames: u64,
    drag: Option<Drag>,
    /// The positions and normals of the last frame that came back.
    positions: Vec<Vec3>,
    normals: Vec<[f32; 3]>,
    mesh: CpuMesh,
    /// The positions changed since they were written to the mesh.
    unwritten: bool,
    /// They changed since the fit map's strains were made.
    pub(crate) strained: bool,
}

impl CpuCloth {
    /// Sends `setup` to the worker of `link` and shows it at its first positions. The worker must
    /// have the setup's body ([`WorkerLink::send_body`]).
    pub(crate) fn new(
        gpu: &GpuShared,
        link: Rc<WorkerLink>,
        setup: ClothSetup,
        params: SimParams,
    ) -> Self {
        let epoch = link.next_epoch();
        link.post(&Request::Setup {
            epoch,
            params,
            setup: Box::new(ClothSetup {
                body: None,
                ..setup.clone()
            }),
            body: setup.body.is_some(),
        });
        let indices = setup.draw_indices();
        let mut mesh = CpuMesh::new(&gpu.device, "cloth", setup.vertex_count(), indices.len());
        let positions = setup.positions.clone();
        let normals = vertex_normals(&setup, &positions);
        let arrays: Vec<[f32; 3]> = positions.iter().map(|p| p.to_array()).collect();
        mesh.write(&gpu.device, &gpu.queue, &arrays, &normals, &indices);
        Self {
            link,
            setup,
            params,
            epoch,
            frames: 0,
            drag: None,
            positions,
            normals,
            mesh,
            unwritten: false,
            strained: true,
        }
    }

    pub(crate) fn setup(&self) -> &ClothSetup {
        &self.setup
    }

    pub(crate) fn params(&self) -> &SimParams {
        &self.params
    }

    pub(crate) fn frames(&self) -> u64 {
        self.frames
    }

    /// The buffers that the 3D view draws (the same buffers each frame).
    pub(crate) fn buffers(&self) -> MeshBuffers {
        self.mesh.buffers()
    }

    /// The positions of the last frame that came back (what the 3D view shows).
    pub(crate) fn positions(&self) -> &[Vec3] {
        &self.positions
    }

    /// Why the worker stopped, if it did.
    pub(crate) fn error(&self) -> Option<String> {
        self.link.error()
    }

    /// The worker's mean time for one frame of this cloth, ms, once it is measured (frames 11 to
    /// 40 after the start or a reset).
    pub(crate) fn frame_ms(&self) -> Option<f64> {
        let inbox = self.link.inbox.borrow();
        (inbox.timed >= TIMED_FRAMES).then(|| inbox.solve_ms / f64::from(inbox.timed))
    }

    /// True while [`STEPS_OUT`] steps are out (or the worker stopped): do not step.
    pub(crate) fn busy(&self) -> bool {
        let inbox = self.link.inbox.borrow();
        inbox.error.is_some() || inbox.out >= STEPS_OUT
    }

    /// Sends a step of `frames` frames.
    pub(crate) fn step(&mut self, frames: u32) {
        self.link.inbox.borrow_mut().out += 1;
        self.link.post(&Request::Step {
            epoch: self.epoch,
            frames,
        });
    }

    /// Takes the newest frame that came back; true if there was one.
    pub(crate) fn take_frame(&mut self) -> bool {
        let Some(frame) = self.link.inbox.borrow_mut().frame.take() else {
            return false;
        };
        if frame.positions.len() != self.setup.vertex_count()
            || frame.normals.len() != frame.positions.len()
        {
            return false;
        }
        self.frames = frame.frames;
        self.positions = frame.positions.iter().map(|&p| Vec3::from(p)).collect();
        self.normals = frame.normals;
        self.unwritten = true;
        self.strained = true;
        true
    }

    /// The motion readings that came back since the last call, in order.
    pub(crate) fn motions(&mut self) -> Vec<Motion> {
        std::mem::take(&mut self.link.inbox.borrow_mut().motions)
    }

    /// Writes the last positions into the mesh, if they are not there yet.
    pub(crate) fn write(&mut self, queue: &wgpu::Queue) {
        if self.unwritten {
            let arrays: Vec<[f32; 3]> = self.positions.iter().map(|p| p.to_array()).collect();
            self.mesh.set_vertices(queue, &arrays, &self.normals);
            self.unwritten = false;
        }
    }

    /// The drag as `CpuSolver::set_drag` takes it; sent when it changed.
    pub(crate) fn set_drag(&mut self, drag: Option<Drag>) -> Option<&Drag> {
        let drag = drag.and_then(|d| d.for_setup(&self.setup));
        if drag != self.drag {
            self.link.post(&Request::Drag(drag.clone()));
            self.drag = drag;
        }
        self.drag.as_ref()
    }

    pub(crate) fn drag(&self) -> Option<&Drag> {
        self.drag.as_ref()
    }

    /// Back to the first positions, at rest (a drag stays).
    pub(crate) fn reset(&mut self) {
        self.epoch = self.link.next_epoch();
        self.link.post(&Request::Reset { epoch: self.epoch });
        self.show(self.setup.positions.clone());
    }

    /// Goes on from `state` (ticket 19); a state that does not fit is ignored.
    pub(crate) fn set_state(&mut self, state: &ClothState) {
        if !state.fits(&self.setup) {
            return;
        }
        self.epoch = self.link.next_epoch();
        self.link.post(&Request::State {
            epoch: self.epoch,
            state: state.clone(),
        });
        self.show(state.positions.clone());
    }

    /// Shows `positions` at frame 0.
    fn show(&mut self, positions: Vec<Vec3>) {
        self.normals = vertex_normals(&self.setup, &positions);
        self.positions = positions;
        self.frames = 0;
        self.unwritten = true;
        self.strained = true;
    }

    /// The worker's state (positions, velocities, seams), after the steps sent before.
    pub(crate) fn read_state(&self) -> Read {
        self.link.read(|id| Request::ReadState { id })
    }

    pub(crate) fn parse_state(&self, bytes: &[u8]) -> Option<ClothState> {
        decode_state(bytes).ok().filter(|s| s.fits(&self.setup))
    }

    /// The worker's positions after the steps sent before, `vec4<f32>` per slot (as the GPU's).
    pub(crate) fn read_positions(&self) -> Read {
        self.link.read(|id| Request::ReadPositions { id })
    }
}
