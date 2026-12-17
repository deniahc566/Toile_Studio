//! The messages between the page and the cloth worker (ticket 41): the CPU solver of a browser
//! without WebGPU runs in a Web Worker (`cloth_worker.rs`, `app/src/viewport/cloth-worker.ts`),
//! the page keeps the cloth's setup and draws the positions that come back (`cpu_cloth.rs`).
//!
//! A message is one `ArrayBuffer` (transferred, not copied): a tag (u32), then its fields,
//! little-endian; a list is its length (u32) and its items. The setup and the cloth's state go
//! whole, so the worker's solver is the CPU reference ([`toile_sim::CpuSolver`]) on the same
//! numbers bit for bit: the native test and the browser test compare the two (difference 0).
//!
//! A frame is its head ([`FrameHead`]), the vertex count, then the positions and the normals
//! (12 bytes per vertex each). The page reads the head of each frame that comes
//! ([`read_frame_head`]) and copies the positions and normals of the newest one only, once, from
//! where they are in the message ([`frame_lists`]).

use std::ops::Range;

use bytemuck::Pod;
use glam::Vec3;
use toile_engine::PieceId;
use toile_sim::drag::DragPoint;
use toile_sim::{
    ClothSetup, ClothState, Contact, Drag, Hinge, KIND_HINGE, KIND_SPRING, KIND_TRIANGLE,
    PieceSlots, SimParams, Spring, Triangle, split_entry,
};

/// What the page asks the worker.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Request {
    /// The avatar's collision field (`Body::to_bytes`), once, before a setup that collides.
    Body(Vec<u8>),
    /// A new cloth: the solver starts at the setup's first positions. `body`: it collides with
    /// the field of [`Request::Body`].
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
    /// Simulate `frames` frames, then send a [`Reply::Frame`] with `epoch` (the page drops the
    /// frames of a cloth before a new setup, a reset or a state: `cpu_cloth.rs`).
    Step { epoch: u64, frames: u32 },
    /// Send the state ([`Reply::Read`] with [`encode_state`]).
    ReadState { id: u32 },
    /// Send the positions as `vec4<f32>` per slot (the GPU's layout: `readClothPositions`).
    ReadPositions { id: u32 },
}

/// What the worker sends back.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Reply {
    /// The cloth after a [`Request::Step`] ([`encode_frame`]).
    Frame(Frame),
    /// The bytes that a read asked for.
    Read { id: u32, bytes: Vec<u8> },
}

/// The cloth after some frames: what the page draws.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Frame {
    pub(crate) head: FrameHead,
    pub(crate) positions: Vec<Vec3>,
    pub(crate) normals: Vec<[f32; 3]>,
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
    /// The worker's time for one frame of the step, ms (the mean if the step had several; 0
    /// without a clock).
    pub(crate) ms: f32,
}

/// The bytes of a frame message before its positions: the tag, the head and the vertex count.
pub(crate) const FRAME_START: usize = 4 + 8 + 8 + 3 * 4 + 4;

/// Why bytes are not a message.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct WireError(pub(crate) String);

impl std::fmt::Display for WireError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "The cloth worker's message is damaged: {}", self.0)
    }
}

const BODY: u32 = 1;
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

#[derive(Default)]
struct Writer(Vec<u8>);

impl Writer {
    fn with_capacity(bytes: usize) -> Self {
        Self(Vec::with_capacity(bytes))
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
        self.items(n)
    }

    /// `n` plain values without their count.
    fn items<T: Pod>(&mut self, n: usize) -> Result<Vec<T>, WireError> {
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
        let mut w = Writer::default();
        match self {
            Request::Body(bytes) => {
                w.u32(BODY).list(bytes);
            }
            Request::Setup {
                params,
                setup,
                body,
            } => return encode_setup(params, setup, *body),
            Request::Clear => {
                w.u32(CLEAR);
            }
            Request::Reset => {
                w.u32(RESET);
            }
            Request::State(state) => {
                w.u32(STATE);
                write_state(&mut w, state);
            }
            Request::Drag(drag) => {
                w.u32(DRAG);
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
            }
            Request::Step { epoch, frames } => {
                w.u32(STEP).u64(*epoch).u32(*frames);
            }
            Request::ReadState { id } => {
                w.u32(READ_STATE).u32(*id);
            }
            Request::ReadPositions { id } => {
                w.u32(READ_POSITIONS).u32(*id);
            }
        }
        w.0
    }

    pub(crate) fn decode(bytes: &[u8]) -> Result<Request, WireError> {
        let mut r = Reader::new(bytes);
        let request = match r.u32()? {
            BODY => Request::Body(r.list()?),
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
            tag => return Err(WireError(format!("unknown request {tag}"))),
        };
        r.end()?;
        Ok(request)
    }
}

impl Reply {
    pub(crate) fn encode(&self) -> Vec<u8> {
        match self {
            Reply::Frame(frame) => encode_frame(
                &frame.head,
                bytemuck::cast_slice(&frame.positions),
                &frame.normals,
            ),
            Reply::Read { id, bytes } => {
                let mut w = Writer::default();
                w.u32(READ).u32(*id).list(bytes);
                w.0
            }
        }
    }

    pub(crate) fn decode(bytes: &[u8]) -> Result<Reply, WireError> {
        let mut r = Reader::new(bytes);
        let reply = match r.u32()? {
            FRAME => {
                let head = read_head(&mut r)?;
                let n = r.u32()? as usize;
                Reply::Frame(Frame {
                    head,
                    positions: r.items(n)?,
                    normals: r.items(n)?,
                })
            }
            READ => Reply::Read {
                id: r.u32()?,
                bytes: r.list()?,
            },
            tag => return Err(WireError(format!("unknown reply {tag}"))),
        };
        r.end()?;
        Ok(reply)
    }
}

/// A frame message (the worker sends one after each step), in one allocation of its size.
///
/// # Panics
/// If there is not one normal per position.
pub(crate) fn encode_frame(
    head: &FrameHead,
    positions: &[[f32; 3]],
    normals: &[[f32; 3]],
) -> Vec<u8> {
    assert_eq!(normals.len(), positions.len(), "one normal per position");
    let mut w = Writer::with_capacity(frame_lists(positions.len())[1].end);
    w.u32(FRAME)
        .u64(head.epoch)
        .u64(head.frames)
        .f32(head.rms_speed)
        .f32(head.max_speed)
        .f32(head.ms)
        .u32(positions.len() as u32)
        .items(positions)
        .items(normals);
    w.0
}

fn read_head(r: &mut Reader<'_>) -> Result<FrameHead, WireError> {
    Ok(FrameHead {
        epoch: r.u64()?,
        frames: r.u64()?,
        rms_speed: r.f32()?,
        max_speed: r.f32()?,
        ms: r.f32()?,
    })
}

/// The head and the vertex count of a reply of `len` bytes that starts with `start` (its first
/// [`FRAME_START`] bytes, or all of it if it is shorter), if it is a frame; `None` if it is
/// another reply ([`Reply::decode`] reads those).
pub(crate) fn read_frame_head(
    start: &[u8],
    len: usize,
) -> Result<Option<(FrameHead, usize)>, WireError> {
    let mut r = Reader::new(start);
    if r.u32()? != FRAME {
        return Ok(None);
    }
    let head = read_head(&mut r)?;
    let n = r.u32()? as usize;
    let end = n
        .checked_mul(24)
        .and_then(|lists| lists.checked_add(FRAME_START));
    match end {
        Some(end) if end == len => Ok(Some((head, n))),
        Some(end) if end > len => Err(WireError("too short".to_owned())),
        _ => Err(WireError("too long".to_owned())),
    }
}

/// Where the positions and the normals of a frame of `vertices` vertices are in its message.
pub(crate) fn frame_lists(vertices: usize) -> [Range<usize>; 2] {
    let normals = FRAME_START + 12 * vertices;
    [FRAME_START..normals, normals..normals + 12 * vertices]
}

/// The bytes of [`Request::Setup`] (the page sends its own setup without a copy of it).
pub(crate) fn encode_setup(params: &SimParams, setup: &ClothSetup, body: bool) -> Vec<u8> {
    let size = SETUP_HEAD + setup_size(setup);
    let mut w = Writer::with_capacity(size);
    w.u32(SETUP).u32(u32::from(body));
    write_params(&mut w, params);
    write_setup(&mut w, setup);
    debug_assert_eq!(w.0.len(), size, "setup_size is the size of write_setup");
    w.0
}

/// The bytes of a setup message before the setup: the tag, the body flag and the params.
const SETUP_HEAD: usize = 4 + 4 + 7 * 4;

/// The bytes of a list on the wire.
fn list_size<T>(items: &[T]) -> usize {
    4 + std::mem::size_of_val(items)
}

/// The bytes of [`write_setup`].
fn setup_size(s: &ClothSetup) -> usize {
    list_size(&s.positions)
        + list_size(&s.pattern)
        + list_size(&s.masses)
        + list_size(&s.pinned)
        + list_size(&s.gravity_start)
        + list_size(&s.contacts)
        + list_size(&s.triangles)
        + list_size(&s.hinges)
        + list_size(&s.springs)
        + 4
        + 8 * s.colors.len()
        + list_size(&s.adjacency)
        + 4
        + s.pieces
            .iter()
            .map(|p| 8 + list_size(&p.slots) + 8 + 8)
            .sum::<usize>()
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

/// The setup without its body (the worker has the field already).
fn write_setup(w: &mut Writer, s: &ClothSetup) {
    w.list(&s.positions)
        .list(&s.pattern)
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
        .u32(s.pieces.len() as u32);
    for piece in &s.pieces {
        w.u64(piece.piece.0)
            .list(&piece.slots)
            .u32(piece.triangles.start)
            .u32(piece.triangles.end)
            .u64(piece.generation);
    }
}

fn read_setup(r: &mut Reader<'_>) -> Result<ClothSetup, WireError> {
    let positions = r.list()?;
    let pattern = r.list()?;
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
    let mut pieces = Vec::new();
    for _ in 0..r.u32()? {
        pieces.push(PieceSlots {
            piece: PieceId(r.u64()?),
            slots: r.list()?,
            triangles: r.u32()?..r.u32()?,
            generation: r.u64()?,
        });
    }
    let setup = ClothSetup {
        positions,
        pattern,
        masses,
        pinned,
        gravity_start,
        contacts,
        body: None,
        triangles,
        hinges,
        springs,
        colors,
        adjacency,
        pieces,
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
mod tests {
    use super::*;
    use toile_sim::Fabric;
    use toile_sim::lab::{grain, piece, strip};

    /// A small setup with every list filled: a strip, pinned at one corner.
    pub(crate) fn strip_setup() -> ClothSetup {
        let mesh = strip(glam::DVec2::X, 0.0, 80.0, 30.0, &[], 10.0);
        let (warp, weft) = grain(20.0);
        let positions = mesh
            .positions
            .iter()
            .map(|p| Vec3::new(p.x as f32, -p.y as f32, 0.0) * 1.0e-3 + Vec3::Y)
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
            Request::Body(vec![1, 2, 3, 4, 5]),
            Request::Setup {
                params: SimParams::INTERACTIVE,
                setup: Box::new(setup.clone()),
                body: true,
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
        ];
        for request in requests {
            assert_eq!(Request::decode(&request.encode()), Ok(request.clone()));
            // A cut message is refused, not read.
            let bytes = request.encode();
            assert!(Request::decode(&bytes[..bytes.len() - 1]).is_err());
        }
        let head = FrameHead {
            epoch: 3,
            frames: 120,
            rms_speed: 0.25,
            max_speed: 1.5,
            ms: 21.5,
        };
        let frame = Frame {
            head,
            positions: vec![Vec3::new(0.0, 1.0, 2.0), Vec3::new(3.0, 4.0, 5.0)],
            normals: vec![[0.0, 0.0, 1.0], [0.0, 1.0, 0.0]],
        };
        let replies = [
            Reply::Frame(frame.clone()),
            Reply::Read {
                id: 4,
                bytes: vec![9; 33],
            },
        ];
        for reply in replies {
            assert_eq!(Reply::decode(&reply.encode()), Ok(reply.clone()));
        }
        assert!(Request::decode(&[0, 0, 0, 0]).is_err());

        // The page reads a frame's head, then its positions and normals where they are.
        let bytes = Reply::Frame(frame.clone()).encode();
        let start = &bytes[..FRAME_START];
        assert_eq!(read_frame_head(start, bytes.len()), Ok(Some((head, 2))));
        let [positions, normals] = frame_lists(2);
        assert_eq!(
            bytemuck::pod_collect_to_vec::<u8, Vec3>(&bytes[positions]),
            frame.positions
        );
        assert_eq!(
            bytemuck::pod_collect_to_vec::<u8, [f32; 3]>(&bytes[normals]),
            frame.normals
        );
        assert!(read_frame_head(start, bytes.len() - 1).is_err());
        assert!(read_frame_head(start, bytes.len() + 1).is_err());
        let read = Reply::Read {
            id: 1,
            bytes: vec![],
        }
        .encode();
        assert_eq!(read_frame_head(&read, read.len()), Ok(None));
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
