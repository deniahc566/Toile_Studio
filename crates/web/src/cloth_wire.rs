//! The messages between the page and the cloth worker (ticket 41): the CPU solver of a browser
//! without WebGPU runs in a Web Worker (`cloth_worker.rs`, `app/src/viewport/cloth-worker.ts`),
//! the page keeps the cloth's setup and draws the positions that come back (`cpu_cloth.rs`).
//!
//! A message is one `ArrayBuffer` (transferred, not copied): a tag (u32), then its fields,
//! little-endian; a list is its length (u32) and its items. The setup and the cloth's state go
//! whole, so the worker's solver is the CPU reference ([`toile_sim::CpuSolver`]) on the same
//! numbers bit for bit: the native test and the browser test compare the two (difference 0).
//!
//! A frame is its head ([`FrameHead`]), then the positions and the normals of the cloth's
//! vertices. The page reads the head of each frame that comes ([`read_frame_head`]) and copies the
//! positions and normals of the newest one only, once, from where they are in the message
//! ([`frame_lists`]: the page knows the vertex count from its setup).

use std::ops::Range;

use bytemuck::Pod;
use glam::Vec3;
use toile_engine::PieceId;
use toile_sim::drag::DragPoint;
use toile_sim::stage::Stage;
use toile_sim::{
    ClothSetup, ClothState, Contact, Drag, Hinge, KIND_HINGE, KIND_SPRING, KIND_TRIANGLE,
    PieceSlots, SeamSide, SimParams, Spring, Triangle, split_entry,
};

/// What the page asks the worker. (The avatar's collision field goes before a setup that
/// collides: the bytes of `bodyField(shape)` as a `Uint8Array`, `WorkerLink::send_body`.)
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Request {
    /// A new cloth: the solver starts at the setup's first positions. `body`: it collides with
    /// the worker's collision field.
    Setup {
        params: SimParams,
        setup: Box<ClothSetup>,
        body: bool,
    },
    /// No cloth.
    Clear,
    /// Back to the first positions (`CpuSolver::reset`).
    Reset,
    /// Go on from this state (ticket 19, `CpuSolver::set_state`).
    State(ClothState),
    /// The pointer's drag (tickets 17 and 34), or none.
    Drag(Option<Drag>),
    /// Simulate `frames` frames, then send a frame ([`encode_frame`]) with `epoch` (the page
    /// drops the frames of a cloth before a new setup, a reset or a state: `cpu_cloth.rs`).
    Step { epoch: u64, frames: u32 },
    /// Send the state (a read reply, [`encode_read`], of [`encode_state`]).
    ReadState { id: u32 },
    /// Send the positions as `vec4<f32>` per slot (the GPU's layout: `readClothPositions`).
    ReadPositions { id: u32 },
    /// Put pinned slots at other places (`CpuSolver::move_slots`: a collar, v2 ticket 21).
    Move(Vec<(u32, Vec3)>),
}

/// What a frame says before its positions and normals.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FrameHead {
    /// The epoch of the step ([`Request::Step`]).
    pub(crate) epoch: u64,
    /// Frames since the start or the last reset.
    pub(crate) frames: u64,
    /// The motion after the last frame, m/s (the mass-weighted RMS speed and the fastest vertex).
    pub(crate) rms_speed: f32,
    pub(crate) max_speed: f32,
    /// The farthest vertex from the rest rule's marks, m ([`toile_sim::gpu::Motion`]).
    pub(crate) moved: [f32; 2],
    /// The worker's time for one frame of the step, ms (the mean if the step had several; 0
    /// without a clock).
    pub(crate) ms: f32,
}

/// The bytes of a frame message before its positions: the tag and the head.
pub(crate) const FRAME_START: usize = 4 + 8 + 8 + 5 * 4;

/// The bytes of a position or a normal in a frame.
const VECTOR: usize = std::mem::size_of::<[f32; 3]>();

/// The bytes of a step message.
pub(crate) const STEP_BYTES: usize = 4 + 8 + 4;

/// Why bytes are not a message.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct WireError(pub(crate) String);

impl std::fmt::Display for WireError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "The cloth worker's message is damaged: {}", self.0)
    }
}

const SETUP: u32 = 2;
const CLEAR: u32 = 3;
const RESET: u32 = 4;
const STATE: u32 = 5;
const DRAG: u32 = 6;
const STEP: u32 = 7;
const READ_STATE: u32 = 8;
const READ_POSITIONS: u32 = 9;
const FRAME: u32 = 10;
const READ: u32 = 11;
const MOVE: u32 = 12;

#[derive(Default)]
struct Writer(Vec<u8>);

impl Writer {
    /// The writer of one message: its tag.
    fn tag(tag: u32) -> Self {
        let mut w = Self::default();
        w.u32(tag);
        w
    }

    fn u32(&mut self, v: u32) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }

    fn u64(&mut self, v: u64) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }

    fn f32(&mut self, v: f32) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }

    /// A list of plain values (wasm and the browsers are little-endian, as the GPU buffers are).
    fn list<T: Pod>(&mut self, items: &[T]) -> &mut Self {
        self.u32(items.len() as u32);
        self.items(items)
    }

    /// Plain values without their count.
    fn items<T: Pod>(&mut self, items: &[T]) -> &mut Self {
        self.0.extend_from_slice(bytemuck::cast_slice(items));
        self
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], WireError> {
        let end = self
            .at
            .checked_add(n)
            .filter(|&end| end <= self.bytes.len())
            .ok_or_else(|| WireError("too short".to_owned()))?;
        let bytes = &self.bytes[self.at..end];
        self.at = end;
        Ok(bytes)
    }

    fn u32(&mut self) -> Result<u32, WireError> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().expect("4 bytes"),
        ))
    }

    fn u64(&mut self) -> Result<u64, WireError> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().expect("8 bytes"),
        ))
    }

    fn f32(&mut self) -> Result<f32, WireError> {
        Ok(f32::from_bits(self.u32()?))
    }

    fn list<T: Pod>(&mut self) -> Result<Vec<T>, WireError> {
        let n = self.u32()? as usize;
        let size = n
            .checked_mul(std::mem::size_of::<T>())
            .ok_or_else(|| WireError("too long".to_owned()))?;
        Ok(bytemuck::pod_collect_to_vec(self.take(size)?))
    }

    fn end(&self) -> Result<(), WireError> {
        if self.at == self.bytes.len() {
            Ok(())
        } else {
            Err(WireError("too long".to_owned()))
        }
    }
}

impl Request {
    pub(crate) fn encode(&self) -> Vec<u8> {
        match self {
            Request::Setup {
                params,
                setup,
                body,
            } => encode_setup(params, setup, *body),
            Request::Clear => Writer::tag(CLEAR).0,
            Request::Reset => Writer::tag(RESET).0,
            Request::State(state) => encode_state_request(state),
            Request::Drag(drag) => encode_drag(drag.as_ref()),
            Request::Step { epoch, frames } => encode_step(*epoch, *frames).to_vec(),
            Request::ReadState { id } => encode_id(READ_STATE, *id),
            Request::ReadPositions { id } => encode_id(READ_POSITIONS, *id),
            Request::Move(moves) => encode_moves(moves),
        }
    }

    pub(crate) fn decode(bytes: &[u8]) -> Result<Request, WireError> {
        let mut r = Reader::new(bytes);
        let request = match r.u32()? {
            SETUP => {
                let body = r.u32()? != 0;
                let params = read_params(&mut r)?;
                let setup = Box::new(read_setup(&mut r)?);
                Request::Setup {
                    params,
                    setup,
                    body,
                }
            }
            CLEAR => Request::Clear,
            RESET => Request::Reset,
            STATE => Request::State(read_state(&mut r)?),
            DRAG => Request::Drag(if r.u32()? != 0 {
                let reach = r.f32()?;
                let n = r.u32()?;
                let mut points = Vec::new();
                for _ in 0..n {
                    points.push(DragPoint {
                        slot: r.u32()?,
                        target: Vec3::new(r.f32()?, r.f32()?, r.f32()?),
                        stiffness: r.f32()?,
                    });
                }
                Some(Drag { points, reach })
            } else {
                None
            }),
            STEP => Request::Step {
                epoch: r.u64()?,
                frames: r.u32()?,
            },
            READ_STATE => Request::ReadState { id: r.u32()? },
            READ_POSITIONS => Request::ReadPositions { id: r.u32()? },
            MOVE => {
                let n = r.u32()?;
                let mut moves = Vec::new();
                for _ in 0..n {
                    moves.push((r.u32()?, Vec3::new(r.f32()?, r.f32()?, r.f32()?)));
                }
                Request::Move(moves)
            }
            tag => return Err(WireError(format!("unknown request {tag}"))),
        };
        r.end()?;
        Ok(request)
    }
}

/// The reply to a read ([`Request::ReadState`], [`Request::ReadPositions`]): its id and bytes.
pub(crate) fn encode_read(id: u32, bytes: &[u8]) -> Vec<u8> {
    let mut w = Writer::tag(READ);
    w.u32(id).list(bytes);
    w.0
}

/// The id and the bytes of a read reply.
pub(crate) fn decode_read(bytes: &[u8]) -> Result<(u32, Vec<u8>), WireError> {
    let mut r = Reader::new(bytes);
    match r.u32()? {
        READ => {}
        tag => return Err(WireError(format!("unknown reply {tag}"))),
    }
    let read = (r.u32()?, r.list()?);
    r.end()?;
    Ok(read)
}

/// A message of a tag and an id.
fn encode_id(tag: u32, id: u32) -> Vec<u8> {
    let mut w = Writer::tag(tag);
    w.u32(id);
    w.0
}

/// A step message, on the stack.
pub(crate) fn encode_step(epoch: u64, frames: u32) -> [u8; STEP_BYTES] {
    let mut bytes = [0; STEP_BYTES];
    bytes[..4].copy_from_slice(&STEP.to_le_bytes());
    bytes[4..12].copy_from_slice(&epoch.to_le_bytes());
    bytes[12..].copy_from_slice(&frames.to_le_bytes());
    bytes
}

/// A drag message ([`Request::Drag`]), from the drag that the page keeps.
pub(crate) fn encode_drag(drag: Option<&Drag>) -> Vec<u8> {
    let mut w = Writer::tag(DRAG);
    match drag {
        Some(drag) => {
            w.u32(1).f32(drag.reach).u32(drag.points.len() as u32);
            for p in &drag.points {
                w.u32(p.slot)
                    .f32(p.target.x)
                    .f32(p.target.y)
                    .f32(p.target.z)
                    .f32(p.stiffness);
            }
        }
        None => {
            w.u32(0);
        }
    }
    w.0
}

/// A move message ([`Request::Move`]).
pub(crate) fn encode_moves(moves: &[(u32, Vec3)]) -> Vec<u8> {
    let mut w = Writer::tag(MOVE);
    w.u32(moves.len() as u32);
    for &(slot, p) in moves {
        w.u32(slot).f32(p.x).f32(p.y).f32(p.z);
    }
    w.0
}

/// A state message ([`Request::State`]), from the state that the page has.
pub(crate) fn encode_state_request(state: &ClothState) -> Vec<u8> {
    let mut w = Writer::tag(STATE);
    write_state(&mut w, state);
    w.0
}

/// A frame message (the worker sends one after each step), into `out` (its room is kept).
///
/// # Panics
/// If there is not one normal per position.
pub(crate) fn encode_frame(
    head: &FrameHead,
    positions: &[[f32; 3]],
    normals: &[[f32; 3]],
    out: &mut Vec<u8>,
) {
    assert_eq!(normals.len(), positions.len(), "one normal per position");
    out.clear();
    let mut w = Writer(std::mem::take(out));
    w.u32(FRAME)
        .u64(head.epoch)
        .u64(head.frames)
        .f32(head.rms_speed)
        .f32(head.max_speed)
        .f32(head.moved[0])
        .f32(head.moved[1])
        .f32(head.ms)
        .items(positions)
        .items(normals);
    *out = w.0;
}

/// The head of a message that starts with `start` (its first [`FRAME_START`] bytes), if it is a
/// frame; `None` if it is a read reply ([`decode_read`]) or too short to be a frame.
pub(crate) fn read_frame_head(start: &[u8]) -> Option<FrameHead> {
    let mut r = Reader::new(start);
    if r.u32().ok()? != FRAME {
        return None;
    }
    Some(FrameHead {
        epoch: r.u64().ok()?,
        frames: r.u64().ok()?,
        rms_speed: r.f32().ok()?,
        max_speed: r.f32().ok()?,
        moved: [r.f32().ok()?, r.f32().ok()?],
        ms: r.f32().ok()?,
    })
}

/// Where the positions and the normals of a frame of `vertices` vertices are in its message (the
/// end of the normals is the message's length).
pub(crate) fn frame_lists(vertices: usize) -> [Range<usize>; 2] {
    let normals = FRAME_START + VECTOR * vertices;
    [FRAME_START..normals, normals..normals + VECTOR * vertices]
}

/// The bytes of [`Request::Setup`] (the page sends its own setup without a copy of it).
pub(crate) fn encode_setup(params: &SimParams, setup: &ClothSetup, body: bool) -> Vec<u8> {
    let mut w = Writer::tag(SETUP);
    w.u32(u32::from(body));
    write_params(&mut w, params);
    write_setup(&mut w, setup);
    w.0
}

fn write_params(w: &mut Writer, p: &SimParams) {
    w.f32(p.frame_time)
        .u32(p.substeps)
        .u32(p.iterations)
        .f32(p.gravity.x)
        .f32(p.gravity.y)
        .f32(p.gravity.z)
        .f32(p.air_damping);
}

fn read_params(r: &mut Reader<'_>) -> Result<SimParams, WireError> {
    Ok(SimParams {
        frame_time: r.f32()?,
        substeps: r.u32()?,
        iterations: r.u32()?,
        gravity: Vec3::new(r.f32()?, r.f32()?, r.f32()?),
        air_damping: r.f32()?,
    })
}

/// The setup without its body (the worker has the field already); whether it collides with itself
/// (ticket 46: the worker's solver makes the broad phase's data).
fn write_setup(w: &mut Writer, s: &ClothSetup) {
    w.list(&s.positions)
        .list(&s.pattern)
        .list(&s.lies)
        .list(&s.masses)
        .list(&s.pinned.iter().map(|&p| u8::from(p)).collect::<Vec<u8>>())
        .list(&s.gravity_start)
        .list::<Contact>(&s.contacts)
        .list::<Triangle>(&s.triangles)
        .list::<Hinge>(&s.hinges)
        .list::<Spring>(&s.springs)
        .list(
            &s.colors
                .iter()
                .map(|c| [c.start, c.end])
                .collect::<Vec<[u32; 2]>>(),
        )
        .list(&s.adjacency)
        .u32(u32::from(s.collide))
        .u32(s.pieces.len() as u32);
    for piece in &s.pieces {
        w.u64(piece.piece.0)
            .list(&piece.slots)
            .u32(piece.triangles.start)
            .u32(piece.triangles.end)
            .u64(piece.generation)
            .u32(piece.layer);
    }
    w.u32(s.seam_sides.len() as u32);
    for side in &s.seam_sides {
        w.u32(side.seam).list(&side.slots).list(&side.along);
    }
    w.list(&s.stage.pairs).list(&s.stage.points);
}

fn read_setup(r: &mut Reader<'_>) -> Result<ClothSetup, WireError> {
    let positions = r.list()?;
    let pattern = r.list()?;
    let lies = r.list()?;
    let masses = r.list()?;
    let pinned = r.list::<u8>()?.into_iter().map(|p| p != 0).collect();
    let gravity_start = r.list()?;
    let contacts = r.list()?;
    let triangles = r.list()?;
    let hinges = r.list()?;
    let springs = r.list()?;
    let colors = r
        .list::<[u32; 2]>()?
        .into_iter()
        .map(|[start, end]| start..end)
        .collect::<Vec<Range<u32>>>();
    let adjacency = r.list()?;
    let collide = r.u32()? != 0;
    let mut pieces = Vec::new();
    for _ in 0..r.u32()? {
        pieces.push(PieceSlots {
            piece: PieceId(r.u64()?),
            slots: r.list()?,
            triangles: r.u32()?..r.u32()?,
            generation: r.u64()?,
            layer: r.u32()?,
        });
    }
    let mut seam_sides = Vec::new();
    for _ in 0..r.u32()? {
        seam_sides.push(SeamSide {
            seam: r.u32()?,
            slots: r.list()?,
            along: r.list()?,
        });
    }
    let stage = Stage {
        pairs: r.list()?,
        points: r.list()?,
    };
    let setup = ClothSetup {
        positions,
        pattern,
        lies,
        masses,
        pinned,
        gravity_start,
        contacts,
        body: None,
        triangles,
        hinges,
        springs,
        seam_sides,
        colors,
        adjacency,
        pieces,
        collide,
        stage,
        // Only the page draws the cloth; the worker sends the solver's positions.
        lifts: Vec::new(),
        covers: Vec::new(),
    };
    check_setup(&setup)?;
    Ok(setup)
}

/// The solver indexes the slots without checks: a setup whose lists do not agree is refused.
fn check_setup(s: &ClothSetup) -> Result<(), WireError> {
    let n = s.positions.len();
    let wrong = |what: &str| Err(WireError(format!("the setup's {what} do not fit")));
    if [
        s.pattern.len(),
        s.lies.len(),
        s.masses.len(),
        s.pinned.len(),
        s.gravity_start.len(),
        s.contacts.len(),
    ]
    .iter()
    .any(|&len| len != n)
    {
        return wrong("slots");
    }
    let offsets = s.adjacency.get(..=n).unwrap_or(&[]);
    if offsets.len() != n + 1
        || offsets.windows(2).any(|w| w[0] > w[1])
        || offsets
            .iter()
            .any(|&a| (a as usize) < n + 1 || a as usize > s.adjacency.len())
    {
        return wrong("adjacency");
    }
    let slot = |v: u32| (v as usize) < n;
    let piece = |p: u32| (p as usize) < s.pieces.len();
    if !(s.stage.pairs.iter().all(|p| p.iter().all(|&p| piece(p)))
        && (s.stage.points.iter()).all(|p| slot(p.slot) && p.triangle.iter().all(|&v| slot(v))))
    {
        return wrong("stage");
    }
    if !s
        .triangles
        .iter()
        .all(|t| t.v[..3].iter().all(|&v| slot(v)))
        || !s.hinges.iter().all(|h| h.v.iter().all(|&v| slot(v)))
        || !s
            .springs
            .iter()
            .all(|sp| sp.v[..3].iter().all(|&v| slot(v)))
    {
        return wrong("elements");
    }
    if !s
        .colors
        .iter()
        .all(|c| c.start <= c.end && c.end as usize <= n)
    {
        return wrong("colours");
    }
    // The pieces' slots and triangles (the broad phase of ticket 46 reads them).
    if !s.pieces.iter().all(|p| {
        p.slots.iter().all(|&v| slot(v))
            && p.triangles.start <= p.triangles.end
            && p.triangles.end as usize <= s.triangles.len()
    }) {
        return wrong("pieces");
    }
    // The seams' sides (the broad phase reads them by slot).
    if !s
        .seam_sides
        .iter()
        .all(|side| side.slots.iter().all(|&v| slot(v)) && side.along.len() == side.slots.len())
    {
        return wrong("seams");
    }
    let first = offsets[0] as usize;
    let in_range = |&entry: &u32| {
        let (kind, _, element) = split_entry(entry);
        let count = match kind {
            KIND_TRIANGLE => s.triangles.len(),
            KIND_HINGE => s.hinges.len(),
            KIND_SPRING => s.springs.len(),
            _ => 0,
        };
        (element as usize) < count
    };
    if !s.adjacency[first..].iter().all(in_range) {
        return wrong("adjacency entries");
    }
    Ok(())
}

/// The state as the worker sends it for a re-mesh (ticket 19; [`decode_state`]).
pub(crate) fn encode_state(state: &ClothState) -> Vec<u8> {
    let mut w = Writer::default();
    write_state(&mut w, state);
    w.0
}

pub(crate) fn decode_state(bytes: &[u8]) -> Result<ClothState, WireError> {
    let mut r = Reader::new(bytes);
    let state = read_state(&mut r)?;
    r.end()?;
    Ok(state)
}

fn write_state(w: &mut Writer, s: &ClothState) {
    w.list(&s.positions)
        .list(&s.velocities)
        .list::<Spring>(&s.springs);
}

fn read_state(r: &mut Reader<'_>) -> Result<ClothState, WireError> {
    Ok(ClothState {
        positions: r.list()?,
        velocities: r.list()?,
        springs: r.list()?,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use toile_sim::Fabric;
    use toile_sim::lab::{grain, piece, strip};

    /// A small setup with every list filled: an 80 × 30 mm strip, level 1 m up, pinned at one
    /// corner (the worker's tests hold it above a ball).
    pub(crate) fn strip_setup() -> ClothSetup {
        let mesh = strip(glam::DVec2::X, 0.0, 80.0, 30.0, &[], 10.0);
        let (warp, weft) = grain(20.0);
        let positions = mesh
            .positions
            .iter()
            .map(|p| Vec3::new(p.x as f32, 0.0, p.y as f32) * 1.0e-3 + Vec3::Y)
            .collect();
        ClothSetup::build(&[piece(
            &mesh,
            Fabric::COTTON,
            (warp, weft),
            positions,
            vec![0],
        )])
    }

    #[test]
    fn every_request_and_reply_reads_back_as_it_was_written() {
        let setup = strip_setup();
        let state = ClothState {
            positions: setup.positions.clone(),
            velocities: vec![Vec3::new(0.0, -1.0, 0.5); setup.vertex_count()],
            springs: vec![Spring {
                v: [1, 2, 3, 3],
                w: [1.0, -0.5, -0.5, 0.0],
                stiffness: [1.0, 2.0, 3.0, 0.0],
            }],
        };
        let requests = [
            Request::Setup {
                params: SimParams::INTERACTIVE,
                setup: Box::new(setup.clone()),
                body: true,
            },
            // With the collision on, and a seam's side (ticket 46).
            Request::Setup {
                params: SimParams::INTERACTIVE,
                setup: Box::new(ClothSetup {
                    seam_sides: vec![SeamSide {
                        seam: 3,
                        slots: vec![0, 1, 2],
                        along: vec![0.0, 0.01, 0.02],
                    }],
                    ..setup.clone().with_cloth_collision(true)
                }),
                body: false,
            },
            Request::Clear,
            Request::Reset,
            Request::State(state),
            Request::Drag(Some(Drag {
                points: vec![DragPoint {
                    slot: 3,
                    target: Vec3::new(0.1, 1.2, -0.3),
                    stiffness: 250.0,
                }],
                reach: 0.004,
            })),
            Request::Drag(None),
            Request::Step {
                epoch: 9,
                frames: 40,
            },
            Request::ReadState { id: 2 },
            Request::ReadPositions { id: 3 },
            Request::Move(vec![(7, Vec3::new(0.1, 1.4, -0.05)), (2, Vec3::ZERO)]),
        ];
        for request in requests {
            assert_eq!(Request::decode(&request.encode()), Ok(request.clone()));
            // A cut message is refused, not read.
            let bytes = request.encode();
            assert!(Request::decode(&bytes[..bytes.len() - 1]).is_err());
        }
        assert!(Request::decode(&[0, 0, 0, 0]).is_err());
        // The page's own encoders write the same messages.
        assert_eq!(
            encode_step(9, 40).to_vec(),
            Request::Step {
                epoch: 9,
                frames: 40
            }
            .encode()
        );

        // A read reply reads back; a frame is not one.
        let read = encode_read(4, &[9; 33]);
        assert_eq!(decode_read(&read), Ok((4, vec![9; 33])));
        assert!(decode_read(&read[..read.len() - 1]).is_err());
        assert_eq!(read_frame_head(&read), None);

        // The page reads a frame's head, then its positions and normals where they are.
        let head = FrameHead {
            epoch: 3,
            frames: 120,
            rms_speed: 0.25,
            max_speed: 1.5,
            moved: [0.002, 0.008],
            ms: 21.5,
        };
        let positions = [[0.0, 1.0, 2.0], [3.0, 4.0, 5.0]];
        let normals = [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0]];
        let mut bytes = Vec::new();
        encode_frame(&head, &positions, &normals, &mut bytes);
        assert_eq!(read_frame_head(&bytes[..FRAME_START]), Some(head));
        assert_eq!(read_frame_head(&bytes[..FRAME_START - 1]), None);
        let [at, normals_at] = frame_lists(2);
        assert_eq!(normals_at.end, bytes.len());
        assert_eq!(
            bytemuck::pod_collect_to_vec::<u8, [f32; 3]>(&bytes[at]),
            positions
        );
        assert_eq!(
            bytemuck::pod_collect_to_vec::<u8, [f32; 3]>(&bytes[normals_at]),
            normals
        );
        assert!(decode_read(&bytes).is_err());
    }

    #[test]
    fn a_setup_with_a_slot_out_of_range_is_refused() {
        let mut setup = strip_setup();
        setup.triangles[0].v[1] = setup.vertex_count() as u32;
        let request = Request::Setup {
            params: SimParams::INTERACTIVE,
            setup: Box::new(setup),
            body: false,
        };
        assert!(Request::decode(&request.encode()).is_err());
    }
}
