//! Dragging the cloth with the pointer (ticket 17): the pick, and the drag in the view plane.
//!
//! The GPU has the cloth's positions; reading them back in every frame would stall. So the pick
//! reads them back once, when the pointer goes down:
//!
//! 1. `pickCloth(x, y, tolerance)` keeps the camera ray through (x, y) and copies the positions
//!    into a mappable buffer (one submit). Its promise resolves when they are back (a frame or
//!    two later; the simulation goes on meanwhile).
//! 2. `takeCloth()` finds the vertex under the ray in those positions (`toile_sim::drag::pick`:
//!    the nearest triangle, then its nearest corner that is not pinned; if the ray meets no
//!    triangle, the vertex nearest to (x, y) on the screen within `tolerance` CSS px), unless
//!    the avatar hides it. The drag starts: a spring ([`Drag`]) holds the vertex where it was.
//! 3. `dragClothTo(x, y)` moves the target in the view plane: the plane through the vertex (where
//!    it was taken) that faces the camera. The point under the pointer moves with the pointer.
//!    Each call only writes the 32-byte drag uniform.
//! 4. `releaseCloth()` lets it go: the cloth falls back.
//!
//! The JavaScript side (app/src/viewport/viewport-input.ts) decides which pointer drags the
//! cloth and which one moves the camera.

use std::cell::RefCell;
use std::rc::Rc;

use glam::{DVec3, Vec3};
use js_sys::Promise;
use serde::Serialize;
use toile_sim::Drag;
use toile_sim::drag::pick;
use wasm_bindgen::prelude::*;

use crate::to_js;
use crate::viewport_canvas::ViewportCanvas;
use crate::viewport_pieces::body_hit;

#[wasm_bindgen(typescript_custom_section)]
const CLOTH_DRAG_TYPES: &'static str = r#"
/** The cloth drag now (ticket 17). Returned by ViewportCanvas.clothDrag(). */
export interface ClothDrag {
  /** The dragged vertex (its slot in the cloth). */
  slot: number;
  /** Where the spring pulls it, metres. */
  targetX: number;
  targetY: number;
  targetZ: number;
}
"#;

/// The pick and the drag of one 3D canvas.
#[derive(Debug, Default)]
pub(crate) struct ClothHand {
    pick: Option<PendingPick>,
    drag: Option<Held>,
}

impl ClothHand {
    /// Forgets a pick that is on its way (its positions are from before a reset or a rebuild).
    pub(crate) fn drop_pick(&mut self) {
        self.pick = None;
    }
}

/// A pick whose positions are on their way back from the GPU.
#[derive(Debug)]
struct PendingPick {
    /// The camera ray through the pointer.
    origin: DVec3,
    direction: DVec3,
    /// The pointer, CSS px, and how far from it a vertex can be on the screen.
    at: [f64; 2],
    tolerance: f64,
    /// `None` until the read is done; then the bytes (`vec4<f32>` per slot), or `None` if the
    /// read failed.
    bytes: Rc<RefCell<Option<Option<Vec<u8>>>>>,
}

/// The vertex that the pointer holds.
#[derive(Debug, Clone, Copy)]
struct Held {
    slot: u32,
    /// The plane of the drag: through the vertex where it was taken, facing the camera.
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
        let bytes = Rc::new(RefCell::new(None));
        hand.pick = Some(PendingPick {
            origin,
            direction,
            at: [x, y],
            tolerance: tolerance.max(0.0),
            bytes: bytes.clone(),
        });
        let read = cloth.read_positions(&self.gpu.device, &self.gpu.queue);
        wasm_bindgen_futures::future_to_promise(async move {
            let result = read.await.ok();
            *bytes.borrow_mut() = Some(result);
            Ok(JsValue::UNDEFINED)
        })
    }

    /// After the promise of `pickCloth()`: takes the cloth vertex under its point (or the
    /// nearest within its tolerance), unless the avatar hides it or it is pinned. Returns true
    /// if it took one: the drag starts and holds the vertex where it is; `dragClothTo` moves it,
    /// `releaseCloth` lets it go.
    #[wasm_bindgen(js_name = takeCloth)]
    pub fn take_cloth(&mut self) -> bool {
        let Some(pending) = self.sim.hand.pick.take() else {
            return false;
        };
        let Some(read) = pending.bytes.borrow_mut().take() else {
            // Not back yet: keep it for a later call.
            self.sim.hand.pick = Some(pending);
            return false;
        };
        let Some(cloth) = &mut self.sim.cloth else {
            return false;
        };
        let Some(bytes) = read else {
            return false;
        };
        let floats: Vec<f32> = bytemuck::pod_collect_to_vec(&bytes);
        let positions: Vec<Vec3> = floats
            .chunks_exact(4)
            .map(|p| Vec3::new(p[0], p[1], p[2]))
            .collect();
        let setup = cloth.setup();
        if positions.len() != setup.vertex_count() {
            return false;
        }
        let (origin, direction) = (pending.origin, pending.direction);
        let slot = match pick(setup, &positions, origin, direction) {
            Some(hit) => match body_hit(origin, direction, hit.distance) {
                Some(body) if body < hit.distance - 0.002 => None,
                _ => Some(hit.slot),
            },
            None => {
                // Not on the cloth: the nearest vertex on the screen, if it is close enough.
                let eye = self.camera.eye();
                let [x, y] = pending.at;
                positions
                    .iter()
                    .enumerate()
                    .filter(|&(slot, _)| !setup.pinned[slot])
                    .filter_map(|(slot, p)| {
                        let ([px, py], _) = self.camera.project(p.as_dvec3())?;
                        let off = (px - x).hypot(py - y);
                        (off <= pending.tolerance).then_some((slot as u32, off))
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .filter(|&(slot, _)| {
                        let to = positions[slot as usize].as_dvec3() - eye;
                        let distance = to.length();
                        body_hit(eye, to / distance, distance)
                            .is_none_or(|body| body > distance - 0.002)
                    })
                    .map(|(slot, _)| slot)
            }
        };
        let Some(slot) = slot else {
            return false;
        };
        let point = positions[slot as usize].as_dvec3();
        let normal = self.camera.backward();
        let grab = ray_plane(origin, direction, point, normal).unwrap_or(point);
        if cloth
            .set_drag(&self.gpu.queue, Some(Drag::new(slot, point.as_vec3())))
            .is_none()
        {
            return false;
        }
        self.sim.hand.drag = Some(Held {
            slot,
            point,
            normal,
            grab,
        });
        true
    }

    /// Moves the dragged vertex's target with the pointer at (x, y) CSS px, in the view plane.
    /// Returns false if no drag is open.
    #[wasm_bindgen(js_name = dragClothTo)]
    pub fn drag_cloth_to(&mut self, x: f64, y: f64) -> bool {
        let (Some(held), Some(cloth)) = (self.sim.hand.drag, &mut self.sim.cloth) else {
            return false;
        };
        let (origin, direction) = self.camera.ray([x, y]);
        // A ray along the plane (it cannot happen with one pointer): the target stays.
        if let Some(at) = ray_plane(origin, direction, held.point, held.normal) {
            let target = held.point + (at - held.grab);
            cloth.set_drag(
                &self.gpu.queue,
                Some(Drag::new(held.slot, target.as_vec3())),
            );
        }
        true
    }

    /// Lets the cloth go: it falls back. Also forgets a pick on its way.
    #[wasm_bindgen(js_name = releaseCloth)]
    pub fn release_cloth(&mut self) {
        self.sim.hand = ClothHand::default();
        if let Some(cloth) = &mut self.sim.cloth {
            cloth.set_drag(&self.gpu.queue, None);
        }
    }

    /// The drag now (the target that the solver uses), or `null`.
    #[wasm_bindgen(js_name = clothDrag, unchecked_return_type = "ClothDrag | null")]
    pub fn cloth_drag(&self) -> Result<JsValue, JsError> {
        let drag = self
            .sim
            .hand
            .drag
            .and_then(|_| self.sim.cloth.as_ref()?.drag());
        match drag {
            Some(drag) => to_js(&ClothDragInfo {
                slot: drag.slot,
                target_x: drag.target.x,
                target_y: drag.target.y,
                target_z: drag.target.z,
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
