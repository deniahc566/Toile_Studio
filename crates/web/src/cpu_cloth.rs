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

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Weak};

use glam::Vec3;
use js_sys::{Array, Function, Promise, Uint8Array};
use toile_avatar::scene::smooth_normals;
use toile_render::{CpuMesh, MeshBuffers};
use toile_sim::gpu::Motion;
use toile_sim::stage::STAGE_FRAMES;
use toile_sim::strain::SlotStrains;
use toile_sim::{Body, ClothSetup, ClothState, CreaseNormals, Drag, SimParams};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

use crate::cloth::Read;
use crate::cloth_wire::{
    FRAME_START, FrameHead, Request, decode_read, decode_state, encode_drag, encode_setup,
    encode_state_request, encode_step, frame_lists, read_frame_head,
};
use crate::gpu::GpuShared;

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
    /// The avatar's collision field that was sent last (a new avatar has a new one: ticket 44).
    body_sent: RefCell<Weak<Body>>,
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
    /// The epoch of the cloth now: it goes up with each setup, reset, state and clear, and the
    /// frames of the steps sent before are dropped.
    epoch: u64,
    /// The newest frame of that epoch: its frame count and its message (the page copies the
    /// positions and normals out of it when it takes it).
    frame: Option<(u64, Uint8Array)>,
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

/// A function to call after the inbox is let go, and its argument.
type Call = (Function, JsValue);

impl Inbox {
    /// Takes a message of the worker (an `ArrayBuffer`); returns the function to call after the
    /// inbox is let go, or why the message is damaged.
    fn receive(&mut self, buffer: &js_sys::ArrayBuffer) -> Result<Option<Call>, String> {
        let message = Uint8Array::new(buffer);
        let len = (message.length() as usize).min(FRAME_START);
        let mut start = [0; FRAME_START];
        message.subarray(0, len as u32).copy_to(&mut start[..len]);
        if let Some(head) = read_frame_head(&start[..len]) {
            return Ok(self.receive_frame(head, message));
        }
        let (id, bytes) = decode_read(&message.to_vec()).map_err(|e| e.to_string())?;
        Ok(self
            .reads
            .remove(&id)
            .map(|(resolve, _)| (resolve, Uint8Array::from(&bytes[..]).into())))
    }

    /// A frame came: the newest of the cloth now, unless it is of an epoch before. Either way
    /// `on_frame` wakes the view: a step can go out again.
    fn receive_frame(&mut self, head: FrameHead, message: Uint8Array) -> Option<Call> {
        self.out = self.out.saturating_sub(1);
        let wake = self.on_frame.clone().map(|f| (f, JsValue::UNDEFINED));
        if head.epoch != self.epoch {
            return wake;
        }
        if head.frames > WARM_UP_FRAMES && self.timed < TIMED_FRAMES && head.ms > 0.0 {
            self.solve_ms += f64::from(head.ms);
            self.timed += 1;
        }
        self.motions.push(Motion {
            frame: head.frames,
            rms_speed: head.rms_speed,
            max_speed: head.max_speed,
            moved: head.moved,
        });
        self.frame = Some((head.frames, message));
        wake
    }

    /// The worker stopped: every read fails.
    fn fail(&mut self, error: String) -> Vec<Call> {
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

/// The text of `value`'s field `key` (an `Error`'s or an `ErrorEvent`'s "message"), else
/// `fallback`.
fn text_of(value: &JsValue, key: &str, fallback: &str) -> String {
    js_sys::Reflect::get(value, &key.into())
        .ok()
        .and_then(|text| text.as_string())
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| fallback.to_owned())
}

fn call_all(calls: impl IntoIterator<Item = Call>) {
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
                let received = match data.dyn_ref::<js_sys::ArrayBuffer>() {
                    Some(buffer) => inbox.borrow_mut().receive(buffer),
                    // `{ type: "error", error }` from cloth-worker.ts.
                    None => Err(text_of(&data, "error", "The cloth worker stopped.")),
                };
                match received {
                    Ok(call) => call_all(call),
                    Err(error) => {
                        let calls = inbox.borrow_mut().fail(error);
                        call_all(calls);
                    }
                }
            })
        };
        let on_error = {
            let inbox = inbox.clone();
            Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
                event.prevent_default();
                let message = text_of(&event, "message", "The cloth worker did not start.");
                let calls = inbox.borrow_mut().fail(message);
                call_all(calls);
            })
        };
        worker.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
        worker.set_onerror(Some(on_error.as_ref().unchecked_ref()));
        Self {
            worker,
            inbox,
            body_sent: RefCell::new(Weak::new()),
            _on_message: on_message,
            _on_error: on_error,
        }
    }

    /// Why the worker stopped, if it did (then a new one is needed).
    pub(crate) fn error(&self) -> Option<String> {
        self.inbox.borrow().error.clone()
    }

    fn post(&self, request: &Request) {
        self.send(&request.encode());
    }

    /// Posts the bytes of a message (one transferred `ArrayBuffer`).
    fn send(&self, message: &[u8]) {
        let buffer = Uint8Array::from(message).buffer();
        self.deliver(|worker| worker.post_message_with_transfer(&buffer, &Array::of1(&buffer)));
    }

    /// Posts a message of a few bytes (copied: no transfer list).
    fn send_small(&self, message: &[u8]) {
        let buffer = Uint8Array::from(message).buffer();
        self.deliver(|worker| worker.post_message(&buffer));
    }

    /// The worker sent a damaged message: it stops (the next Simulate starts a new one).
    fn fail(&self, error: &str) {
        let calls = self.inbox.borrow_mut().fail(error.to_owned());
        call_all(calls);
    }

    /// Posts with `post` unless the worker stopped; if the post fails, the worker stops.
    fn deliver(&self, post: impl FnOnce(&web_sys::Worker) -> Result<(), JsValue>) {
        if self.inbox.borrow().error.is_some() {
            return;
        }
        if let Err(error) = post(&self.worker) {
            self.fail(&text_of(
                &error,
                "message",
                "The cloth worker cannot take a message.",
            ));
        }
    }

    /// Sends the avatar's collision field before the first setup that collides with it, once
    /// per field: `field` is its bytes (`bodyField(shape)`, the whole buffer that the body worker
    /// transferred), which JavaScript has. The worker gets a copy of them (a `Uint8Array`, not a
    /// message of the wire): the page does not write them again.
    pub(crate) fn send_body(&self, body: &Arc<Body>, field: &Uint8Array) {
        let body = Arc::downgrade(body);
        if self.body_sent.borrow().ptr_eq(&body) {
            return;
        }
        self.deliver(|worker| worker.post_message(field));
        *self.body_sent.borrow_mut() = body;
    }

    /// The cloth is removed: the worker lets its solver go.
    fn clear(&self) {
        self.next_epoch();
        self.post(&Request::Clear);
    }

    /// A new epoch: frames of the cloth before are dropped from now on.
    fn next_epoch(&self) {
        let mut inbox = self.inbox.borrow_mut();
        inbox.epoch += 1;
        inbox.frame = None;
        inbox.motions.clear();
        inbox.solve_ms = 0.0;
        inbox.timed = 0;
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
                .map_err(|e| text_of(&e, "message", "The cloth worker stopped."))?;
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
    frames: u64,
    /// It started at the setup's first positions, not from a state.
    from_start: bool,
    drag: Option<Drag>,
    /// The positions and normals of the last frame that came back.
    positions: Vec<Vec3>,
    normals: Vec<[f32; 3]>,
    /// The corners of the setup's triangles (the mesh's indices, and the normals of a reset).
    indices: Vec<u32>,
    mesh: CpuMesh,
    /// The slots on fold lines, which are written with a normal for each side (v2 ticket 23).
    creases: CreaseNormals,
    /// The positions changed since they were written to the mesh.
    unwritten: bool,
    /// They changed since the fit map's strains were made.
    strained: bool,
    /// The fit map's strains (made at the first call of [`Self::new_strains`]).
    fit: Option<SlotStrains>,
    /// Where the page last put pinned slots ([`Self::move_slots`]): a frame that the worker made
    /// before it had them does not put them back.
    moved: Vec<(u32, Vec3)>,
}

impl CpuCloth {
    /// Sends `setup` to the worker of `link` and shows it at its first positions, or goes on from
    /// `state` (ticket 19; a state that does not fit is ignored): one normals pass, one upload.
    /// The worker must have the setup's body ([`WorkerLink::send_body`]).
    pub(crate) fn new(
        gpu: &GpuShared,
        link: Rc<WorkerLink>,
        setup: ClothSetup,
        params: SimParams,
        state: Option<&ClothState>,
    ) -> Self {
        link.next_epoch();
        link.send(&encode_setup(&params, &setup, setup.body.is_some()));
        let state = state.filter(|state| state.fits(&setup));
        if let Some(state) = state {
            link.send(&encode_state_request(state));
        }
        let indices = setup.draw_indices();
        let mut mesh = CpuMesh::new(&gpu.device, "cloth", setup.vertex_count(), indices.len());
        let positions = state
            .map_or(&setup.positions, |state| &state.positions)
            .clone();
        let normals = smooth_normals(bytemuck::cast_slice(&positions), &indices);
        mesh.write(
            &gpu.device,
            &gpu.queue,
            bytemuck::cast_slice(&positions),
            &normals,
            &indices,
        );
        // With folds, the frame is written again, with their normals.
        let creases = CreaseNormals::new(&setup);
        let unwritten = !creases.is_empty();
        let mut cloth = Self {
            link,
            setup,
            params,
            frames: 0,
            drag: None,
            positions,
            normals,
            indices,
            mesh,
            creases,
            unwritten,
            from_start: state.is_none(),
            strained: true,
            fit: None,
            moved: Vec::new(),
        };
        cloth.write(&gpu.queue);
        cloth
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

    /// True while the cloth is in the first stage of its drape (v2 ticket 47).
    pub(crate) fn staging(&self) -> bool {
        self.from_start && self.setup.stages() && self.frames < u64::from(STAGE_FRAMES)
    }

    /// The buffers that the 3D view draws (the same buffers each frame).
    pub(crate) fn buffers(&self) -> MeshBuffers {
        self.mesh.buffers()
    }

    /// The positions of the last frame that came back (what the 3D view shows).
    pub(crate) fn positions(&self) -> &[Vec3] {
        &self.positions
    }

    /// The strain of each slot of the last frame (%), for the fit map without the kernel; `None`
    /// if the positions did not change since the last call.
    pub(crate) fn new_strains(&mut self) -> Option<&[f32]> {
        if !std::mem::replace(&mut self.strained, false) {
            return None;
        }
        let fit = self
            .fit
            .get_or_insert_with(|| SlotStrains::new(&self.setup));
        Some(fit.of(&self.setup, &self.positions))
    }

    /// What the fit map draws (tests): the positions that the 3D view shows and the strains last
    /// made of them ([`Self::new_strains`]); `None` until the map made them.
    pub(crate) fn shown_fit(&self) -> Option<(&[Vec3], &[f32])> {
        let fit = self.fit.as_ref().filter(|_| !self.strained)?;
        Some((&self.positions, fit.last()))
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
        let epoch = {
            let mut inbox = self.link.inbox.borrow_mut();
            inbox.out += 1;
            inbox.epoch
        };
        self.link.send_small(&encode_step(epoch, frames));
    }

    /// Takes the newest frame that came back; true if there was one. Its positions and normals
    /// are copied once, from its message into this cloth's. A frame of another size is a damaged
    /// worker: it stops.
    pub(crate) fn take_frame(&mut self) -> bool {
        let Some((frames, message)) = self.link.inbox.borrow_mut().frame.take() else {
            return false;
        };
        let n = self.setup.vertex_count();
        let lists = frame_lists(n);
        if message.length() as usize != lists[1].end {
            self.link
                .fail("The cloth worker's message is damaged: a frame of another cloth");
            return false;
        }
        let [positions, normals] = lists.map(|r| message.subarray(r.start as u32, r.end as u32));
        self.positions.resize(n, Vec3::ZERO);
        self.normals.resize(n, [0.0; 3]);
        positions.copy_to(bytemuck::cast_slice_mut(&mut self.positions));
        normals.copy_to(bytemuck::cast_slice_mut(&mut self.normals));
        self.keep_moved();
        self.frames = frames;
        self.unwritten = true;
        self.strained = true;
        true
    }

    /// Puts pinned slots at other places, here and in the worker (`CpuSolver::move_slots`).
    pub(crate) fn move_slots(&mut self, moves: &[(u32, Vec3)]) {
        self.link.post(&Request::Move(moves.to_vec()));
        self.moved = moves.to_vec();
        self.keep_moved();
        self.unwritten = true;
        self.strained = true;
    }

    /// The moved slots where the page put them, and the normals of that shape.
    fn keep_moved(&mut self) {
        let mut other = false;
        for &(slot, p) in &self.moved {
            if let Some(at) = self.positions.get_mut(slot as usize)
                && at.distance_squared(p) > 1e-10
            {
                *at = p;
                other = true;
            }
        }
        if other {
            self.normals = smooth_normals(bytemuck::cast_slice(&self.positions), &self.indices);
        }
    }

    /// Gives `each` the motion readings that came back since the last call, in order.
    pub(crate) fn motions(&mut self, each: impl FnMut(Motion)) {
        self.link
            .inbox
            .borrow_mut()
            .motions
            .drain(..)
            .for_each(each);
    }

    /// Writes the last positions into the mesh, if they are not there yet.
    pub(crate) fn write(&mut self, queue: &wgpu::Queue) {
        if self.unwritten {
            let creased: Vec<(u32, [f32; 4])> = self
                .creases
                .at(&self.setup, &self.positions)
                .map(|(slot, [a, b])| (slot, [a.x, a.y, a.z, toile_sim::pack_normal(b)]))
                .collect();
            // As drawn (v2 ticket 24).
            let lifted = (!self.setup.lifts.is_empty()).then(|| self.setup.drawn(&self.positions));
            let drawn = lifted.as_deref().unwrap_or(&self.positions);
            self.mesh.set_vertices_with(
                queue,
                bytemuck::cast_slice(drawn),
                &self.normals,
                &creased,
            );
            self.unwritten = false;
        }
    }

    /// The drag as `CpuSolver::set_drag` takes it; sent when it changed.
    pub(crate) fn set_drag(&mut self, drag: Option<Drag>) -> Option<&Drag> {
        let drag = drag.and_then(|d| d.for_setup(&self.setup));
        if drag != self.drag {
            self.link.send(&encode_drag(drag.as_ref()));
            self.drag = drag;
        }
        self.drag.as_ref()
    }

    pub(crate) fn drag(&self) -> Option<&Drag> {
        self.drag.as_ref()
    }

    /// Back to the first positions, at rest (a drag stays).
    pub(crate) fn reset(&mut self) {
        self.moved.clear();
        self.link.next_epoch();
        self.link.post(&Request::Reset);
        self.from_start = true;
        self.show(self.setup.positions.clone());
    }

    /// Shows `positions` at frame 0.
    fn show(&mut self, positions: Vec<Vec3>) {
        self.normals = smooth_normals(bytemuck::cast_slice(&positions), &self.indices);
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

impl Drop for CpuCloth {
    /// The cloth is removed: the worker lets its solver go.
    fn drop(&mut self) {
        self.link.clear();
    }
}
