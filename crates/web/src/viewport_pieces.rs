//! The placed pieces and the arrangement points in the 3D view (ticket 14).
//!
//! - Drawing: each piece with a placement and a mesh (the last mesh of `Meshes`, so a piece
//!   keeps its place while it is meshed again) goes through `toile_engine::placed_positions` and
//!   is drawn with the viewport's mesh pipeline, in the cloth color; the selected pieces (the same
//!   selection as the 2D view) are highlighted. The GPU meshes are made again only when the engine
//!   revision, the meshes or the selection change, or the cloth is built or removed. A piece in
//!   the cloth (ticket 13) is not drawn here, nor picked or dragged: the cloth shows it.
//! - Arrangement points ("placement points" in the UI): `pointMarkers()` gives their CSS
//!   positions for the HTML markers over the canvas, with `visible` false for a point that faces
//!   away or is behind the body; `placementPointAt(x, y)` picks the nearest visible one.
//! - Picking and dragging a placed piece: `pieceAt(x, y)` casts the camera ray
//!   (`OrbitCamera::ray`) against the placed triangles and the avatar; a drag moves the piece on
//!   its wrap cylinder (`beginPlacementDrag`, `placementDragTo`), and the app sends each
//!   placement in a gesture (one undo step).

use glam::{DVec3, Vec3};
use serde::Serialize;
use toile_avatar::Shape;
use toile_avatar::arrange::{self, ArrangementPoint};
use toile_avatar::scene::smooth_normals;
use toile_engine::{Piece, PieceId, Placement};
use toile_mesher::{Mesh, MeshCache};
use toile_render::PieceMesh;
use toile_render::viewport::MeshData;
use wasm_bindgen::prelude::*;

use crate::drape_stills::{Draped, Drawn, drawn_pieces};
use crate::to_js;
use crate::viewport_canvas::ViewportCanvas;

#[wasm_bindgen(typescript_custom_section)]
const ARRANGE_TYPES: &'static str = r#"
/** Where a piece is on the avatar (ticket 14). See toile_engine::Placement. */
export interface Placement {
  /** The key of an arrangement point ("torso-front"): one of arrangementPoints(). */
  point: string;
  /** The distance from the point's wrap cylinder, mm (0 to 500). The cylinder touches the body where the part is most prominent. */
  offset: number;
  /** Moves the piece on the cylinder, mm: x around it (to the right, seen from outside), y up along the body part. */
  shift: Point;
  /** Degrees in (-180, 180], counterclockwise seen from outside. */
  rotation: number;
  /** The piece is mirrored: its other side faces out. */
  flip: boolean;
}

/** An arrangement point of the avatar ("placement point" in the UI). The app's catalogs have its name (ticket 39: `placementPoint.<key>`, "Front torso"). */
export interface ArrangementPointInfo {
  key: string;
}

/** An arrangement point on the 3D canvas. Returned by ViewportCanvas.pointMarkers(). */
export interface PointMarker {
  key: string;
  /** CSS px from the top-left corner of the canvas. */
  x: number;
  y: number;
  /** False if the point faces away from the camera or the body hides it. */
  visible: boolean;
}
"#;

/// The arrangement points of the avatar, in UI order.
#[wasm_bindgen(js_name = arrangementPoints, unchecked_return_type = "ArrangementPointInfo[]")]
pub fn arrangement_points() -> Result<JsValue, JsError> {
    #[derive(Serialize)]
    struct Info {
        key: &'static str,
    }
    let list: Vec<Info> = arrange::KEYS.iter().map(|&key| Info { key }).collect();
    to_js(&list)
}

#[derive(Debug, Serialize)]
struct PointMarker {
    key: &'static str,
    x: f64,
    y: f64,
    visible: bool,
}

/// One placed piece in 3D: for drawing and picking.
#[derive(Debug)]
pub(crate) struct Placed {
    piece: PieceId,
    /// Metres, and one unit normal per position.
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    indices: Vec<u32>,
    /// One UV per position (v2 ticket 11, `look.rs`).
    uvs: Vec<[f32; 4]>,
    /// Its fabric's color (ticket 18; `None`: the cloth color), look, print and logos (v2
    /// ticket 11).
    surface: toile_render::Surface,
}

/// A drag of a placed piece on its cylinder.
#[derive(Debug)]
struct Drag {
    piece: PieceId,
    start: Placement,
    point: ArrangementPoint,
    radius: f64,
    /// Where the pointer took the piece: (around, along) on the cylinder, metres.
    grab: (f64, f64),
}

/// The 3D view's placed pieces, their selection and a drag.
#[derive(Debug, Default)]
pub(crate) struct PlacedPieces {
    /// (engine revision, meshes version, selection version, texture version) of the GPU meshes.
    key: Option<(u64, u64, u64, u64)>,
    pieces: Vec<Placed>,
    /// The pieces of the garment under the cloth (v2 ticket 34), after `pieces` in the renderer.
    under: Vec<(Draped, Drawn)>,
    selection: Vec<PieceId>,
    selection_version: u64,
    /// The selected pieces are marked on the cloth too (v2 ticket 08: the design editor).
    pub(crate) marks_cloth: bool,
    drag: Option<Drag>,
}

impl PlacedPieces {
    pub(crate) fn is_selected(&self, piece: PieceId) -> bool {
        self.selection.binary_search(&piece).is_ok()
    }

    /// Makes the placed pieces again at the next frame (the cloth was built or removed).
    pub(crate) fn invalidate(&mut self) {
        self.key = None;
    }

    /// What the pieces were made from: changes when they do.
    pub(crate) fn key(&self) -> Option<(u64, u64, u64, u64)> {
        self.key
    }

    /// The pieces of the garment under the cloth, after those of [`Self::pieces`].
    pub(crate) fn under(&self) -> impl Iterator<Item = &Draped> {
        self.under.iter().map(|u| &u.0)
    }

    /// The placed pieces, in the order the renderer has them.
    pub(crate) fn pieces(&self) -> impl Iterator<Item = PieceId> {
        self.pieces.iter().map(|p| p.piece)
    }
}

impl ViewportCanvas {
    /// Where a placed piece is on the canvas's avatar: the 3D positions of its last mesh
    /// (`Engine::start_positions`), and the mesh. `None` if the piece is not placed, its
    /// point is not on the avatar, or it has no mesh yet.
    pub(crate) fn placed_positions_of<'m>(
        &self,
        engine: &toile_engine::Engine,
        piece: &Piece,
        cache: &'m MeshCache,
    ) -> Option<(Vec<Vec3>, &'m Mesh)> {
        let mesh = cache.mesh(piece.id())?;
        let positions = engine.start_positions(piece.id(), &mesh.positions, &self.avatar)?;
        Some((positions, mesh))
    }
}

impl ViewportCanvas {
    /// Makes the placed pieces again if the project, the meshes or the selection changed. A
    /// piece in the cloth (ticket 13) is not drawn here: the cloth shows it.
    pub(crate) fn update_pieces(&mut self) {
        let engine = self.engine.borrow();
        let engine = engine.sized();
        let mut meshes = self.meshes.borrow_mut();
        meshes.sync(engine);
        let key = (
            engine.revision(),
            meshes.cache.version(),
            self.placed.selection_version,
            self.renderer.texture_version(),
        );
        if self.placed.key == Some(key) {
            return;
        }
        self.placed.key = Some(key);
        self.placed.pieces = engine
            .pieces()
            .filter(|piece| !self.sim.simulates(piece.id()))
            .filter_map(|piece| {
                let (positions, mesh) = self.placed_positions_of(engine, piece, &meshes.cache)?;
                let indices: Vec<u32> = mesh.triangles.iter().flatten().copied().collect();
                let positions: Vec<[f32; 3]> = positions.iter().map(|v| v.to_array()).collect();
                let normals = smooth_normals(&positions, &indices);
                let pattern = mesh.positions.iter().map(|p| [p.x as f32, p.y as f32]);
                Some(Placed {
                    piece: piece.id(),
                    uvs: crate::look::piece_uvs(piece, pattern),
                    positions,
                    normals,
                    indices,
                    surface: crate::look::piece_surface(engine, piece.id()),
                })
            })
            .collect();
        // The garment under the cloth (v2 ticket 34), held still: all of it, or as the last
        // framing of a picture found it under the cloth at rest.
        self.placed.under = self.sim.under.as_ref().map_or_else(Vec::new, |under| {
            let covered = self.under_covered.as_ref();
            let pieces = under.pieces(engine, covered);
            let drawn = drawn_pieces(engine, &pieces, &[]);
            pieces
                .into_iter()
                .zip(drawn)
                .map(|(mut piece, mut drawn)| {
                    if let Some(covered) = covered {
                        under.hide(piece.piece, covered, &mut drawn.indices);
                        under.hide(piece.piece, covered, &mut piece.indices);
                    }
                    (piece, drawn)
                })
                .collect()
        });
        drop((engine, meshes));
        let mut meshes: Vec<PieceMesh<'_>> = self
            .placed
            .pieces
            .iter()
            .map(|placed| PieceMesh {
                mesh: MeshData {
                    positions: &placed.positions,
                    normals: &placed.normals,
                    indices: &placed.indices,
                },
                uvs: &placed.uvs,
                selected: self.placed.selection.binary_search(&placed.piece).is_ok(),
                surface: &placed.surface,
            })
            .collect();
        meshes.extend(self.placed.under.iter().map(|(_, drawn)| PieceMesh {
            mesh: MeshData {
                positions: &drawn.positions,
                normals: &drawn.normals,
                indices: &drawn.indices,
            },
            uvs: &drawn.uvs,
            selected: false,
            surface: &drawn.surface,
        }));
        self.renderer
            .set_pieces(&self.gpu.device, &self.gpu.queue, &meshes, &self.palette);
    }

    /// The nearest placed piece on the camera ray through (x, y), and the distance to it, if the
    /// avatar does not hide it.
    fn hit_piece(&self, x: f64, y: f64) -> Option<(PieceId, f64)> {
        let (origin, direction) = self.camera.ray([x, y]);
        let nearest = self
            .placed
            .pieces
            .iter()
            .filter_map(|placed| {
                let t = ray_mesh(origin, direction, &placed.positions, &placed.indices)?;
                Some((placed.piece, t))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))?;
        match body_hit(self.avatar.shape(), origin, direction, nearest.1) {
            Some(body) if body < nearest.1 - 0.002 => None,
            _ => Some(nearest),
        }
    }
}

#[wasm_bindgen]
impl ViewportCanvas {
    /// Sets the selected pieces (the same selection as the 2D view): they are highlighted.
    #[wasm_bindgen(js_name = setSelection)]
    pub fn set_selection(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "PieceId[]")] pieces: JsValue,
    ) -> Result<(), JsError> {
        let mut pieces: Vec<PieceId> = serde_wasm_bindgen::from_value(pieces)
            .map_err(|e| JsError::new(&format!("The selection is not a list of piece IDs: {e}")))?;
        pieces.sort_unstable();
        pieces.dedup();
        if pieces != self.placed.selection {
            self.placed.selection = pieces;
            self.placed.selection_version += 1;
        }
        Ok(())
    }

    /// Marks the selected pieces on the cloth too (v2 ticket 08), or not (the advanced editor).
    #[wasm_bindgen(js_name = setClothMarks)]
    pub fn set_cloth_marks(&mut self, on: bool) {
        self.placed.marks_cloth = on;
    }

    /// The number of placed pieces that the last frame drew (a piece shows once it has a mesh;
    /// a piece in the cloth is not counted: the cloth shows it).
    #[wasm_bindgen(js_name = placedPieceCount)]
    pub fn placed_piece_count(&self) -> usize {
        // Without the garment held under the cloth (v2 ticket 34): it is not waiting to be draped.
        self.renderer
            .piece_count()
            .saturating_sub(self.placed.under.len())
    }

    /// The arrangement points where the camera shows them now, CSS px.
    #[wasm_bindgen(js_name = pointMarkers, unchecked_return_type = "PointMarker[]")]
    pub fn point_markers(&self) -> Result<JsValue, JsError> {
        let eye = self.camera.eye();
        let shape = self.avatar.shape();
        let markers: Vec<PointMarker> = self
            .avatar
            .points()
            .iter()
            .filter_map(|point| {
                let ([x, y], _) = self.camera.project(point.position.as_dvec3())?;
                Some(PointMarker {
                    key: point.key,
                    x,
                    y,
                    visible: point_visible(shape, point, eye),
                })
            })
            .collect();
        to_js(&markers)
    }

    /// The key of the visible arrangement point nearest to (x, y) CSS px, within `tolerance` CSS px.
    #[wasm_bindgen(js_name = placementPointAt)]
    pub fn placement_point_at(&self, x: f64, y: f64, tolerance: f64) -> Option<String> {
        let eye = self.camera.eye();
        let shape = self.avatar.shape();
        self.avatar
            .points()
            .iter()
            .filter_map(|point| {
                if !point_visible(shape, point, eye) {
                    return None;
                }
                let ([px, py], _) = self.camera.project(point.position.as_dvec3())?;
                let off = (px - x).hypot(py - y);
                (off <= tolerance).then_some((point.key, off))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(key, _)| key.to_owned())
    }

    /// The placed piece under (x, y) CSS px (the avatar can hide it).
    #[wasm_bindgen(js_name = pieceAt, unchecked_return_type = "PieceId | undefined")]
    pub fn piece_at(&self, x: f64, y: f64) -> Option<f64> {
        self.hit_piece(x, y).map(|(piece, _)| piece.0 as f64)
    }

    /// Starts a drag of `piece` from (x, y) CSS px. Returns false (no drag) if the piece is not
    /// under the pointer or not placed. Then send `beginGesture`, a `setPlacement` with each
    /// `placementDragTo`, and `commitGesture`.
    #[wasm_bindgen(js_name = beginPlacementDrag)]
    pub fn begin_placement_drag(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "PieceId")] piece: f64,
        x: f64,
        y: f64,
    ) -> bool {
        self.placed.drag = None;
        let Some((hit, t)) = self.hit_piece(x, y) else {
            return false;
        };
        if hit.0 as f64 != piece {
            return false;
        }
        let engine = self.engine.borrow();
        let engine = engine.sized();
        let Some(placement) = engine.piece(hit).and_then(|p| p.placement()).cloned() else {
            return false;
        };
        let Some(point) = engine.arrangement_of(hit, &self.avatar) else {
            return false;
        };
        let (origin, direction) = self.camera.ray([x, y]);
        let radius = point.wrap_radius(placement.offset);
        let grab = point.cylinder_coordinates(origin + direction * t, radius);
        self.placed.drag = Some(Drag {
            piece: hit,
            start: placement,
            point,
            radius,
            grab,
        });
        true
    }

    /// The placement of the dragged piece with the pointer at (x, y) CSS px: the place under
    /// the pointer on the piece's cylinder moves with it. `null` if no drag is open.
    #[wasm_bindgen(js_name = placementDragTo, unchecked_return_type = "Placement | null")]
    pub fn placement_drag_to(&self, x: f64, y: f64) -> Result<JsValue, JsError> {
        let Some(drag) = &self.placed.drag else {
            return Ok(JsValue::NULL);
        };
        let (origin, direction) = self.camera.ray([x, y]);
        let at = drag.point.ray_on_cylinder(origin, direction, drag.radius);
        let (around, along) = drag.point.cylinder_coordinates(at, drag.radius);
        let turn = std::f64::consts::TAU * drag.radius;
        let mut d_around = around - drag.grab.0;
        // The arc coordinate jumps by one turn behind the cylinder.
        if d_around > turn / 2.0 {
            d_around -= turn;
        } else if d_around < -turn / 2.0 {
            d_around += turn;
        }
        let d_along = along - drag.grab.1;
        let max = toile_engine::MAX_SHIFT_MM;
        let mut placement = drag.start.clone();
        placement.shift.x = (placement.shift.x + d_around * 1000.0).clamp(-max, max);
        placement.shift.y = (placement.shift.y + d_along * 1000.0).clamp(-max, max);
        to_js(&placement)
    }

    /// The piece that a drag moves, or `undefined`.
    #[wasm_bindgen(js_name = draggedPiece, unchecked_return_type = "PieceId | undefined")]
    pub fn dragged_piece(&self) -> Option<f64> {
        self.placed.drag.as_ref().map(|d| d.piece.0 as f64)
    }

    /// Ends the drag (after the last `placementDragTo`).
    #[wasm_bindgen(js_name = endPlacementDrag)]
    pub fn end_placement_drag(&mut self) {
        self.placed.drag = None;
    }
}

/// The distance along the ray to the nearest triangle (two-sided), if any (Möller–Trumbore).
fn ray_mesh(
    origin: DVec3,
    direction: DVec3,
    positions: &[[f32; 3]],
    indices: &[u32],
) -> Option<f64> {
    let mut nearest: Option<f64> = None;
    for triangle in indices.chunks_exact(3) {
        let [a, b, c] =
            [0, 1, 2].map(|i| Vec3::from_array(positions[triangle[i] as usize]).as_dvec3());
        let (e1, e2) = (b - a, c - a);
        let p = direction.cross(e2);
        let det = e1.dot(p);
        if det.abs() < 1e-12 {
            continue;
        }
        let inverse = 1.0 / det;
        let s = origin - a;
        let u = s.dot(p) * inverse;
        if !(0.0..=1.0).contains(&u) {
            continue;
        }
        let q = s.cross(e1);
        let v = direction.dot(q) * inverse;
        if v < 0.0 || u + v > 1.0 {
            continue;
        }
        let t = e2.dot(q) * inverse;
        if t > 0.0 && nearest.is_none_or(|n| t < n) {
            nearest = Some(t);
        }
    }
    nearest
}

/// True if the camera at `eye` sees the arrangement point: it does not face away (a point on the
/// side of a part, as the outer side of an arm seen from the front, shows), and the body does not
/// hide it (the ray from the eye meets the body well before the point).
fn point_visible(shape: &Shape, point: &ArrangementPoint, eye: DVec3) -> bool {
    let position = point.position.as_dvec3();
    let to_eye = eye - position;
    let distance = to_eye.length();
    if point.normal.as_dvec3().dot(to_eye / distance) < -0.3 {
        return false;
    }
    body_hit(shape, eye, -to_eye / distance, distance).is_none_or(|t| t > distance - 0.03)
}

/// Where the ray first meets the avatar (sphere tracing of the mannequin's signed distance), if
/// it does within `max` metres.
pub(crate) fn body_hit(shape: &Shape, origin: DVec3, direction: DVec3, max: f64) -> Option<f64> {
    let mut t = 0.0;
    for _ in 0..256 {
        let d = shape.distance(origin + direction * t);
        if d < 0.0005 {
            return Some(t);
        }
        t += d * 0.9;
        if t > max {
            return None;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ray_meets_a_triangle_from_both_sides() {
        let positions = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let indices = [0, 1, 2];
        let hit = ray_mesh(DVec3::new(0.2, 0.2, 2.0), -DVec3::Z, &positions, &indices);
        assert_eq!(hit, Some(2.0));
        let back = ray_mesh(DVec3::new(0.2, 0.2, -1.0), DVec3::Z, &positions, &indices);
        assert_eq!(back, Some(1.0));
        assert_eq!(
            ray_mesh(DVec3::new(0.9, 0.9, 2.0), -DVec3::Z, &positions, &indices),
            None
        );
        assert_eq!(
            smooth_normals(&positions, &indices),
            vec![[0.0, 0.0, 1.0]; 3]
        );
    }

    #[test]
    fn a_ray_from_the_front_meets_the_body() {
        let shape = Shape::sample();
        let hit = body_hit(shape, DVec3::new(0.0, 1.2, 3.0), -DVec3::Z, 5.0).unwrap();
        assert!((2.85..2.92).contains(&hit), "{hit}");
        assert_eq!(
            body_hit(shape, DVec3::new(0.0, 1.2, 3.0), DVec3::Z, 5.0),
            None
        );
        assert_eq!(
            body_hit(shape, DVec3::new(0.0, 1.2, 3.0), -DVec3::Z, 1.0),
            None
        );
    }

    #[test]
    fn the_camera_sees_the_points_on_its_side() {
        let visible = |eye: DVec3| -> Vec<&str> {
            toile_avatar::Avatar::sample()
                .points()
                .iter()
                .filter(|p| point_visible(Shape::sample(), p, eye))
                .map(|p| p.key)
                .collect()
        };
        let front = visible(DVec3::new(0.0, 1.1, 3.0));
        for key in ["torso-front", "hips-front", "arm-left", "arm-right"] {
            assert!(front.contains(&key), "{key} from the front: {front:?}");
        }
        for key in ["torso-back", "hips-back", "thigh-left-back"] {
            assert!(!front.contains(&key), "{key} from the front: {front:?}");
        }
        let back = visible(DVec3::new(0.0, 1.1, -3.0));
        assert!(
            back.contains(&"torso-back") && !back.contains(&"torso-front"),
            "{back:?}"
        );
    }
}
