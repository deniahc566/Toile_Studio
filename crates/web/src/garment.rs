//! Direct manipulation on the garment (v2 ticket 08): what the 3D view shows of the handles of a
//! design's options and of its attach places, and the piece of the cloth under the pointer.
//!
//! The handles sit on the cloth and follow it while it settles. The cloth's positions are on the
//! GPU, and reading all of them in each frame would stall, so only the vertices that a handle or
//! a place needs are read ([`Spots`]):
//!
//! - When the cloth is built, each handle and each point of a place takes the nearest vertex of
//!   its piece (a handle a second one, about 6 cm away, to know which way it moves).
//! - Their positions start as the cloth's first ones. After a step of the GPU solver, one read of
//!   those vertices goes out if none is on its way: 16 bytes a vertex, a few hundred bytes to a
//!   few kilobytes. Without WebGPU the page has the positions already.
//! - At rest the cloth does not step, so nothing is read.

use glam::{DVec3, Vec3};
use serde::Serialize;
use toile_engine::PieceId;
use toile_engine::geometry::Point;
use toile_sim::ClothSetup;
use toile_sim::gpu::{Readback, vec3_positions};
use wasm_bindgen::prelude::*;

use crate::cloth::Cloth;
use crate::cloth_drag::{PendingPick, grabbed};
use crate::to_js;
use crate::viewport_canvas::ViewportCanvas;
use crate::viewport_pieces::body_hit;

#[wasm_bindgen(typescript_custom_section)]
const GARMENT_TYPES: &'static str = r#"
/** The handle of a number option of a design on the garment (v2 ticket 08). Returned by ViewportCanvas.garmentHandles(). */
export interface GarmentHandle {
  design: DesignId;
  option: string;
  /** The attach kind whose detail has the option; null: an option of the template. */
  attach: string | null;
  /** The piece it is on (a pair of sleeves has a handle on each). */
  piece: PieceId;
  /** CSS px from the top-left corner of the canvas. */
  x: number;
  y: number;
  /** How the handle moves on the screen when the value goes up by 1 cm, CSS px. */
  dx: number;
  dy: number;
  /** False if it faces away from the camera or the body hides it. */
  visible: boolean;
}

/** A part of an attach edge of a design on the garment. Returned by ViewportCanvas.garmentPlaces(). */
export interface GarmentPlace {
  design: DesignId;
  kind: string;
  piece: PieceId;
  /** The edge on the screen, CSS px; null where the camera does not see it. */
  line: ([number, number] | null)[];
}
"#;

/// The distance on the pattern from a handle to the vertex that gives its direction, mm.
const BASELINE: f64 = 60.0;

/// A piece this narrow on the pattern (a neckband, a cuff) is hard to hit, mm: a tap within reach
/// of it, CSS px (or the pick's tolerance, if more), takes it over what is around it.
const NARROW: f64 = 60.0;
const NARROW_REACH: f64 = 10.0;

/// The handles and places of the cloth: the vertices they need and their last positions.
#[derive(Debug, Default)]
pub(crate) struct Spots {
    handles: Vec<HandleSpot>,
    places: Vec<PlaceSpot>,
    /// The cloth slots that are read, and their positions (m).
    slots: Vec<u32>,
    values: Vec<Vec3>,
    read: Option<Readback>,
}

#[derive(Debug)]
struct HandleSpot {
    design: u64,
    option: String,
    attach: Option<String>,
    piece: PieceId,
    /// Indices into `slots`: the handle's vertex and the one that gives the direction.
    at: usize,
    from: usize,
    /// The pattern distance from `from`'s vertex back to `at`'s along the option's direction, mm
    /// (with its sign), and how far the handle moves on the pattern for 1 cm of the value, mm.
    along: f64,
    per_cm: f64,
    /// The outward normal of the piece's placement point.
    normal: Vec3,
}

#[derive(Debug)]
struct PlaceSpot {
    design: u64,
    kind: String,
    piece: PieceId,
    line: Vec<usize>,
    normal: Vec3,
}

impl Spots {
    /// The spots of `engine`'s designs on a cloth of `setup` at `positions`; `normal` gives the
    /// outward normal of a piece's place on the avatar.
    pub(crate) fn new(
        engine: &toile_engine::Engine,
        setup: &ClothSetup,
        positions: &[Vec3],
        normal: impl Fn(PieceId) -> Option<Vec3>,
    ) -> Spots {
        let mut out = Spots::default();
        // The vertex of `piece` nearest to the pattern point `p` (mm): its slot.
        let nearest = |piece: PieceId, p: Point| -> Option<u32> {
            let slots = &setup.pieces.iter().find(|s| s.piece == piece)?.slots;
            let off = |slot: u32| {
                let [x, y] = setup.pattern[slot as usize];
                (f64::from(x) - p.x).hypot(f64::from(y) - p.y)
            };
            slots
                .iter()
                .copied()
                .min_by(|&a, &b| off(a).total_cmp(&off(b)))
        };
        for handle in engine.design_handles() {
            let per_cm = handle.per_cm.x.hypot(handle.per_cm.y);
            let unit = Point::new(handle.per_cm.x / per_cm, handle.per_cm.y / per_cm);
            let Some(at) = nearest(handle.piece, handle.at) else {
                continue;
            };
            let Some(normal) = normal(handle.piece) else {
                continue;
            };
            // Inward: the sample before or past the handle along its direction, whichever is on
            // the piece.
            let pattern = |slot: u32| {
                let [x, y] = setup.pattern[slot as usize];
                Point::new(f64::from(x), f64::from(y))
            };
            let found = [-BASELINE, BASELINE]
                .into_iter()
                .filter_map(|d| {
                    let sample = Point::new(handle.at.x + unit.x * d, handle.at.y + unit.y * d);
                    let from = nearest(handle.piece, sample)?;
                    Some((pattern(from).distance(sample), from))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((_, from)) = found else {
                continue;
            };
            let (a, b) = (pattern(at), pattern(from));
            let along = (a.x - b.x) * unit.x + (a.y - b.y) * unit.y;
            if along.abs() < 1.0 {
                continue;
            }
            let (at, from) = (out.slot(at), out.slot(from));
            out.handles.push(HandleSpot {
                design: handle.design.0,
                option: handle.option,
                attach: handle.attach,
                piece: handle.piece,
                at,
                from,
                along,
                per_cm,
                normal,
            });
        }
        for place in engine.design_places() {
            let Some(normal) = normal(place.piece) else {
                continue;
            };
            let line: Vec<usize> = place
                .line
                .iter()
                .filter_map(|&p| nearest(place.piece, p))
                .collect::<Vec<_>>()
                .into_iter()
                .map(|slot| out.slot(slot))
                .collect();
            out.places.push(PlaceSpot {
                design: place.design.0,
                kind: place.kind,
                piece: place.piece,
                line,
                normal,
            });
        }
        out.values = out
            .slots
            .iter()
            .map(|&slot| positions[slot as usize])
            .collect();
        out
    }

    fn slot(&mut self, slot: u32) -> usize {
        self.slots
            .iter()
            .position(|&s| s == slot)
            .unwrap_or_else(|| {
                self.slots.push(slot);
                self.slots.len() - 1
            })
    }

    /// Takes the positions that came back, if any.
    fn take(&mut self) {
        match self.read.as_ref().and_then(Readback::take) {
            None => {}
            Some(result) => {
                self.read = None;
                if let Ok(bytes) = result {
                    let mut values = vec3_positions(&bytes);
                    values.truncate(self.slots.len());
                    if values.len() == self.slots.len() {
                        self.values = values;
                    }
                }
            }
        }
    }

    /// After a step of the cloth: the positions of the spots go out, unless a read is on its way.
    pub(crate) fn follow(&mut self, cloth: &Cloth, gpu: &crate::gpu::GpuShared) {
        let Cloth::Gpu(cloth) = cloth else {
            return;
        };
        self.take();
        if self.read.is_none() && !self.slots.is_empty() {
            self.read = Some(cloth.read_slots(&gpu.device, &gpu.queue, &self.slots));
        }
    }
}

#[derive(Debug, Serialize)]
struct Handle<'a> {
    design: u64,
    option: &'a str,
    attach: Option<&'a str>,
    piece: u64,
    x: f64,
    y: f64,
    dx: f64,
    dy: f64,
    visible: bool,
}

#[derive(Debug, Serialize)]
struct Place<'a> {
    design: u64,
    kind: &'a str,
    piece: u64,
    line: Vec<Option<(f64, f64)>>,
}

impl ViewportCanvas {
    /// The positions of the spots as they are now.
    fn spot_positions(&mut self) -> Vec<Vec3> {
        match &self.sim.cloth {
            Some(Cloth::Cpu(cloth)) => {
                let all = cloth.positions();
                self.sim
                    .spots
                    .slots
                    .iter()
                    .filter_map(|&slot| all.get(slot as usize).copied())
                    .collect()
            }
            Some(Cloth::Gpu(_)) => {
                self.sim.spots.take();
                self.sim.spots.values.clone()
            }
            None => Vec::new(),
        }
    }

    /// Whether the camera sees a point of the cloth on a part with the outward normal `normal`.
    fn sees(&self, p: DVec3, normal: Vec3) -> bool {
        let eye = self.camera.eye();
        let to = p - eye;
        let distance = to.length();
        if normal.as_dvec3().dot(-to / distance) < -0.3 {
            return false;
        }
        body_hit(self.avatar.shape(), eye, to / distance, distance)
            .is_none_or(|t| t > distance - 0.03)
    }
}

#[wasm_bindgen]
impl ViewportCanvas {
    /// The handles of the designs' options where the cloth and the camera have them now.
    #[wasm_bindgen(js_name = garmentHandles, unchecked_return_type = "GarmentHandle[]")]
    pub fn garment_handles(&mut self) -> Result<JsValue, JsError> {
        let positions = self.spot_positions();
        let spots = &self.sim.spots;
        let list: Vec<Handle> = if positions.len() == spots.slots.len() {
            spots
                .handles
                .iter()
                .filter_map(|h| {
                    let at = positions[h.at].as_dvec3();
                    let from = positions[h.from].as_dvec3();
                    let moved = at + (at - from) * (h.per_cm / h.along);
                    let ([x, y], _) = self.camera.project(at)?;
                    let ([x2, y2], _) = self.camera.project(moved)?;
                    Some(Handle {
                        design: h.design,
                        option: &h.option,
                        attach: h.attach.as_deref(),
                        piece: h.piece.0,
                        x,
                        y,
                        dx: x2 - x,
                        dy: y2 - y,
                        visible: self.sees(at, h.normal),
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        to_js(&list)
    }

    /// The attach edges of the designs where the cloth and the camera have them now.
    #[wasm_bindgen(js_name = garmentPlaces, unchecked_return_type = "GarmentPlace[]")]
    pub fn garment_places(&mut self) -> Result<JsValue, JsError> {
        let positions = self.spot_positions();
        let spots = &self.sim.spots;
        let list: Vec<Place> = if positions.len() == spots.slots.len() {
            spots
                .places
                .iter()
                .map(|place| Place {
                    design: place.design,
                    kind: &place.kind,
                    piece: place.piece.0,
                    line: place
                        .line
                        .iter()
                        .map(|&i| {
                            let p = positions[i].as_dvec3();
                            let ([x, y], _) = self.camera.project(p)?;
                            self.sees(p, place.normal).then_some((x, y))
                        })
                        .collect(),
                })
                .collect()
        } else {
            Vec::new()
        };
        to_js(&list)
    }

    /// The piece of the cloth under the point of the last `pickCloth()` (the cloth that
    /// `takeCloth()` would take), without taking it: a tap selects it. `undefined`: no cloth
    /// there (or no pick); `null`: the positions are not back yet.
    #[wasm_bindgen(js_name = clothHit, unchecked_return_type = "PieceId | null | undefined")]
    pub fn cloth_hit(&self) -> JsValue {
        let Some(pending) = self.sim.hand.pending() else {
            return JsValue::UNDEFINED;
        };
        let Ok(read) = pending.positions().try_borrow() else {
            return JsValue::NULL;
        };
        let Some(read) = read.as_ref() else {
            return JsValue::NULL;
        };
        let (Some(cloth), Some(positions)) = (&self.sim.cloth, read) else {
            return JsValue::UNDEFINED;
        };
        let setup = cloth.setup();
        if positions.len() != setup.vertex_count() {
            return JsValue::UNDEFINED;
        }
        let piece = narrow_near(self, setup, pending, positions).or_else(|| {
            let (corners, _) = grabbed(self, setup, pending, positions)?;
            setup
                .pieces
                .iter()
                .find(|p| p.slots.contains(&corners[0]))
                .map(|p| p.piece)
        });
        piece.map_or(JsValue::UNDEFINED, |p| JsValue::from_f64(p.0 as f64))
    }
}

/// The mean width of a piece of the cloth on its pattern: its area over its longest extent, mm.
fn width(setup: &ClothSetup, slots: &[u32], triangles: std::ops::Range<u32>) -> f64 {
    let at = |slot: u32| setup.pattern[slot as usize].map(f64::from);
    let area: f64 = setup.triangles[triangles.start as usize..triangles.end as usize]
        .iter()
        .map(|t| {
            let [a, b, c, _] = t.v;
            let (a, b, c) = (at(a), at(b), at(c));
            ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() / 2.0
        })
        .sum();
    let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
    for &slot in slots {
        let p = at(slot);
        for k in 0..2 {
            low[k] = low[k].min(p[k]);
            high[k] = high[k].max(p[k]);
        }
    }
    area / (high[0] - low[0]).hypot(high[1] - low[1]).max(1.0)
}

/// The narrow piece with a vertex that the camera sees within reach of the pick, nearest first.
fn narrow_near(
    canvas: &ViewportCanvas,
    setup: &ClothSetup,
    pending: &PendingPick,
    positions: &[Vec3],
) -> Option<PieceId> {
    let ([x, y], reach) = (pending.at(), pending.tolerance().max(NARROW_REACH));
    let eye = canvas.camera.eye();
    setup
        .pieces
        .iter()
        .filter(|p| width(setup, &p.slots, p.triangles.clone()) < NARROW)
        .flat_map(|p| p.slots.iter().map(move |&slot| (p.piece, slot)))
        .filter_map(|(piece, slot)| {
            let at = positions[slot as usize].as_dvec3();
            let ([px, py], _) = canvas.camera.project(at)?;
            let off = (px - x).hypot(py - y);
            (off <= reach).then_some((piece, at, off))
        })
        .filter(|&(_, at, _)| {
            let to = at - eye;
            let distance = to.length();
            body_hit(canvas.avatar.shape(), eye, to / distance, distance)
                .is_none_or(|body| body > distance - 0.002)
        })
        .min_by(|a, b| a.2.total_cmp(&b.2))
        .map(|(piece, ..)| piece)
}
