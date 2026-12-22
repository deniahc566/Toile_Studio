//! Dragging the cloth with the pointer (tickets 17 and 34): the pick, and the drag in the view
//! plane.
//!
//! The GPU has the cloth's positions; reading them back in every frame would stall. So the pick
//! reads them back once, when the pointer goes down (without WebGPU, ticket 41, the page has the
//! last frame's positions and the pick takes them at once):
//!
//! 1. `pickCloth(x, y, tolerance)` keeps the camera ray through (x, y) and copies the positions
//!    into a mappable buffer (one submit). Its promise resolves when they are back (a frame or
//!    two later; the simulation goes on meanwhile).
//! 2. `takeCloth()` finds the cloth under the ray in those positions (`toile_sim::drag::pick`:
//!    the nearest triangle and the point in it; if the ray meets no triangle, the vertex nearest
//!    to (x, y) on the screen within `tolerance` CSS px), unless the avatar hides it. The drag
//!    starts: the pointer holds a small patch around that point ([`Grip`], ticket 34), springs
//!    ([`toile_sim::Drag`]) hold it where it was.
//! 3. `dragClothTo(x, y)` moves the target in the view plane: the plane through the grabbed point
//!    (where it was taken) that faces the camera. The point under the pointer moves with the
//!    pointer, the patch with it. Each call only writes the drag uniform.
//! 4. `releaseCloth()` lets it go: the cloth falls back.
//!
//! The JavaScript side (app/src/viewport/viewport-input.ts) decides which pointer drags the
//! cloth and which one moves the camera.

use std::cell::RefCell;
use std::rc::Rc;

use glam::{DVec3, Vec3};
use js_sys::Promise;
use serde::Serialize;
use toile_sim::ClothSetup;
use toile_sim::drag::{Grip, pick};
use wasm_bindgen::prelude::*;

use crate::to_js;
use crate::viewport_canvas::ViewportCanvas;
use crate::viewport_pieces::body_hit;

#[wasm_bindgen(typescript_custom_section)]
const CLOTH_DRAG_TYPES: &'static str = r#"
/** The cloth drag now (tickets 17 and 34). Returned by ViewportCanvas.clothDrag(). */
export interface ClothDrag {
  /** The held vertex with the largest share of the pull (its slot in the cloth). */
  slot: number;
  /** Where its spring pulls it, metres. */
  targetX: number;
  targetY: number;
  targetZ: number;
  /** How many vertices the pointer holds (the patch). */
  held: number;
}
"#;

/// The pick and the drag of one 3D canvas.
#[derive(Debug, Default)]
pub(crate) struct ClothHand {
    pick: Option<PendingPick>,
    drag: Option<Held>,
}

impl ClothHand {
    /// The pick that `takeCloth` or `clothHit` reads.
    pub(crate) fn pending(&self) -> Option<&PendingPick> {
        self.pick.as_ref()
    }

    /// Forgets a pick that is on its way (its positions are from before a reset or a rebuild).
    pub(crate) fn drop_pick(&mut self) {
        self.pick = None;
    }
}

/// A pick whose positions are on their way back from the GPU.
#[derive(Debug)]
pub(crate) struct PendingPick {
    /// The camera ray through the pointer.
    origin: DVec3,
    direction: DVec3,
    /// The pointer, CSS px, and how far from it a vertex can be on the screen.
    at: [f64; 2],
    tolerance: f64,
    /// `None` until the read is done; then the positions, or `None` if the read failed.
    positions: Rc<RefCell<Option<Option<Vec<Vec3>>>>>,
}

impl PendingPick {
    pub(crate) fn positions(&self) -> &RefCell<Option<Option<Vec<Vec3>>>> {
        &self.positions
    }

    /// The pointer, CSS px.
    pub(crate) fn at(&self) -> [f64; 2] {
        self.at
    }

    /// How far from the pointer a vertex can be on the screen, CSS px.
    pub(crate) fn tolerance(&self) -> f64 {
        self.tolerance
    }
}

/// The cloth under a pick's ray in `positions` (or the nearest vertex within its tolerance),
/// unless the avatar hides it: the corners of the triangle and the barycentric weights.
pub(crate) fn grabbed(
    canvas: &ViewportCanvas,
    setup: &ClothSetup,
    pending: &PendingPick,
    positions: &[Vec3],
) -> Option<([u32; 3], [f32; 3])> {
    let (origin, direction) = (pending.origin, pending.direction);
    let shape = canvas.avatar.shape();
    match pick(setup, positions, origin, direction) {
        Some(hit) => match body_hit(shape, origin, direction, hit.distance) {
            Some(body) if body < hit.distance - 0.002 => None,
            _ => Some((hit.corners, hit.weights)),
        },
        None => {
            // Not on the cloth: the nearest vertex on the screen, if it is close enough.
            let eye = canvas.camera.eye();
            let [x, y] = pending.at;
            positions
                .iter()
                .enumerate()
                .filter(|&(slot, _)| !setup.pinned[slot])
                .filter_map(|(slot, p)| {
                    let ([px, py], _) = canvas.camera.project(p.as_dvec3())?;
                    let off = (px - x).hypot(py - y);
                    (off <= pending.tolerance).then_some((slot as u32, off))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .filter(|&(slot, _)| {
                    let to = positions[slot as usize].as_dvec3() - eye;
                    let distance = to.length();
                    body_hit(shape, eye, to / distance, distance)
                        .is_none_or(|body| body > distance - 0.002)
                })
                .map(|(slot, _)| ([slot; 3], [1.0, 0.0, 0.0]))
        }
    }
}

/// The cloth that the pointer holds.
#[derive(Debug, Clone)]
struct Held {
    grip: Grip,
    /// The plane of the drag: through the grabbed point where it was taken, facing the camera.
    point: DVec3,
    normal: DVec3,
    /// Where the pointer's ray met that plane when the drag started.
    grab: DVec3,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ClothDragInfo {
    slot: u32,
    target_x: f32,
    target_y: f32,
    target_z: f32,
    held: usize,
}

/// Where the ray meets the plane through `point` with the unit normal `normal`.
fn ray_plane(origin: DVec3, direction: DVec3, point: DVec3, normal: DVec3) -> Option<DVec3> {
    let denominator = direction.dot(normal);
    if denominator.abs() < 1e-9 {
        return None;
    }
    let t = (point - origin).dot(normal) / denominator;
    (t > 0.0).then(|| origin + direction * t)
}

#[wasm_bindgen]
impl ViewportCanvas {
    /// Starts to take the cloth at (x, y) CSS px: reads the cloth's positions back from the GPU,
    /// once. The promise resolves when they are back; then call `takeCloth()`. It resolves at
    /// once if there is no cloth. `tolerance`: how far (CSS px) a vertex can be from (x, y) if
    /// the point is not on the cloth.
    #[wasm_bindgen(js_name = pickCloth, unchecked_return_type = "Promise<void>")]
    pub fn pick_cloth(&mut self, x: f64, y: f64, tolerance: f64) -> Promise {
        let hand = &mut self.sim.hand;
        hand.pick = None;
        let Some(cloth) = &self.sim.cloth else {
            return Promise::resolve(&JsValue::UNDEFINED);
        };
        let (origin, direction) = self.camera.ray([x, y]);
        let positions = Rc::new(RefCell::new(None));
        hand.pick = Some(PendingPick {
            origin,
            direction,
            at: [x, y],
            tolerance: tolerance.max(0.0),
            positions: positions.clone(),
        });
        let read = cloth.shown_positions(&self.gpu);
        wasm_bindgen_futures::future_to_promise(async move {
            let result = read.await.ok();
            *positions.borrow_mut() = Some(result);
            Ok(JsValue::UNDEFINED)
        })
    }

    /// After the promise of `pickCloth()`: takes the cloth under its point (or the nearest
    /// vertex within its tolerance), unless the avatar hides it or only pins are there. Returns
    /// true if it took it: the drag starts and holds the patch around that point where it is
    /// ([`Grip`]); `dragClothTo` moves it, `releaseCloth` lets it go.
    #[wasm_bindgen(js_name = takeCloth)]
    pub fn take_cloth(&mut self) -> bool {
        let Some(pending) = self.sim.hand.pick.take() else {
            return false;
        };
        let Some(read) = pending.positions.borrow_mut().take() else {
            // Not back yet: keep it for a later call.
            self.sim.hand.pick = Some(pending);
            return false;
        };
        let Some(positions) = read else {
            return false;
        };
        let (origin, direction) = (pending.origin, pending.direction);
        let Some(cloth) = &self.sim.cloth else {
            return false;
        };
        let setup = cloth.setup();
        if positions.len() != setup.vertex_count() {
            return false;
        }
        let Some(grip) = grabbed(self, setup, &pending, &positions)
            .and_then(|(corners, weights)| Grip::new(setup, &positions, corners, weights))
        else {
            return false;
        };
        let Some(cloth) = &mut self.sim.cloth else {
            return false;
        };
        let point = grip.point.as_dvec3();
        let normal = self.camera.backward();
        let grab = ray_plane(origin, direction, point, normal).unwrap_or(point);
        if cloth
            .set_drag(&self.gpu, Some(grip.drag(grip.point)))
            .is_none()
        {
            return false;
        }
        self.sim.hand.drag = Some(Held {
            grip,
            point,
            normal,
            grab,
        });
        true
    }

    /// Moves the grabbed point's target with the pointer at (x, y) CSS px, in the view plane
    /// (the held patch moves with it). Returns false if no drag is open.
    #[wasm_bindgen(js_name = dragClothTo)]
    pub fn drag_cloth_to(&mut self, x: f64, y: f64) -> bool {
        let (Some(held), Some(cloth)) = (&self.sim.hand.drag, &mut self.sim.cloth) else {
            return false;
        };
        let (origin, direction) = self.camera.ray([x, y]);
        // A ray along the plane (it cannot happen with one pointer): the target stays.
        if let Some(at) = ray_plane(origin, direction, held.point, held.normal) {
            let target = held.point + (at - held.grab);
            cloth.set_drag(&self.gpu, Some(held.grip.drag(target.as_vec3())));
        }
        true
    }

    /// Lets the cloth go: it falls back. Also forgets a pick on its way.
    #[wasm_bindgen(js_name = releaseCloth)]
    pub fn release_cloth(&mut self) {
        self.sim.hand = ClothHand::default();
        if let Some(cloth) = &mut self.sim.cloth {
            cloth.set_drag(&self.gpu, None);
        }
    }

    /// The drag now (the held vertex with the largest share and the target that the solver
    /// uses for it), or `null`.
    #[wasm_bindgen(js_name = clothDrag, unchecked_return_type = "ClothDrag | null")]
    pub fn cloth_drag(&self) -> Result<JsValue, JsError> {
        let (Some(held), Some(cloth)) = (&self.sim.hand.drag, &self.sim.cloth) else {
            return Ok(JsValue::NULL);
        };
        let slot = held.grip.main_slot();
        let point = cloth.drag().and_then(|drag| {
            drag.points
                .iter()
                .find(|p| p.slot == slot)
                .map(|p| (p, drag))
        });
        match point {
            Some((point, drag)) => to_js(&ClothDragInfo {
                slot,
                target_x: point.target.x,
                target_y: point.target.y,
                target_z: point.target.z,
                held: drag.points.len(),
            }),
            None => Ok(JsValue::NULL),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ray_meets_the_view_plane_in_front_only() {
        let point = DVec3::new(0.0, 1.0, 0.0);
        let normal = DVec3::Z;
        let at = ray_plane(DVec3::new(0.5, 1.0, 3.0), -DVec3::Z, point, normal).unwrap();
        assert_eq!(at, DVec3::new(0.5, 1.0, 0.0));
        assert_eq!(
            ray_plane(DVec3::new(0.5, 1.0, 3.0), DVec3::Z, point, normal),
            None
        );
        assert_eq!(
            ray_plane(DVec3::new(0.5, 1.0, 3.0), DVec3::X, point, normal),
            None
        );
    }
}
