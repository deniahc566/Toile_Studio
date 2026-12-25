//! The Select tool part of `PatternCanvas` (ticket 05): the selected points and segments, the hit
//! test for an edit (handle, point, notch, segment, piece), the marquee, point and handle drags,
//! the pattern layer with the point handles, and the length labels. The points and segments of
//! internal lines (ticket 08) are edited like those of outlines; notches are in `pattern_marks.rs`.
//! A folded piece (ticket 09) shows its mirrored half with its points and handles; a drag there
//! moves the real ones mirrored (`pattern_fold.rs`).
//!
//! All of this is UI state, not commands. A drag gives JavaScript the command for each pointer
//! move (`dragTo`); JavaScript sends it to `Engine.dispatch` between `beginGesture` and
//! `commitGesture`, so the engine changes live and the drag is one undo step. Positions come in
//! CSS px from the top-left corner of the canvas, tolerances in CSS px.

use serde::Serialize;
use toile_engine::geometry::{Path, Point, Rect, Segment};
use toile_engine::{Command, Engine, HandleEnd, Mirror, NotchId, PieceId, PointId, Run};
use toile_render::grid::snap_step;
use toile_render::{StrokeStyle, Strokes};
use wasm_bindgen::prelude::*;

use crate::pattern_canvas::PatternCanvas;
use crate::to_js;

#[wasm_bindgen(typescript_custom_section)]
const EDIT_TYPES: &'static str = r#"
/** What is under the pointer for the Select tool, the most specific first: a curve handle or a point (the nearer), a notch, a dart's centre line or a pleat's fold lines or a segment of an outline or an internal line (the nearer; a segment with the parameter t of the nearest point on it), the inside of a piece. */
export type EditHit =
  | { kind: "handle"; piece: PieceId; segment: PointId; handle: HandleEnd }
  | { kind: "point"; piece: PieceId; point: PointId }
  | { kind: "notch"; piece: PieceId; notch: NotchId }
  | { kind: "run"; piece: PieceId; run: Run }
  | { kind: "segment"; piece: PieceId; segment: PointId; t: number }
  | { kind: "piece"; piece: PieceId };

/** The length of a segment on the canvas: the center of the label, CSS px from the top-left corner of the canvas. */
export interface LengthLabel {
  segment: PointId;
  x: number;
  y: number;
  /** mm */
  length: number;
}
"#;

/// The distance from a segment to the center of its length label, CSS px (outside the piece).
const LABEL_OFFSET: f64 = 14.0;
/// The most length labels on the canvas.
const MAX_LABELS: usize = 100;

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum EditHit {
    Handle {
        piece: PieceId,
        segment: PointId,
        handle: HandleEnd,
    },
    Point {
        piece: PieceId,
        point: PointId,
    },
    Notch {
        piece: PieceId,
        notch: NotchId,
    },
    /// A dart or a pleat (ticket 47).
    Run {
        piece: PieceId,
        run: Run,
    },
    Segment {
        piece: PieceId,
        segment: PointId,
        t: f64,
    },
    Piece {
        piece: PieceId,
    },
}

#[derive(Debug, Serialize)]
struct LengthLabel {
    segment: PointId,
    x: f64,
    y: f64,
    length: f64,
}

/// The Select tool's state in the canvas.
#[derive(Debug, Default)]
pub(crate) struct EditState {
    /// The selected points and segments (a segment by its start point), sorted. The pieces that
    /// have them are in the piece selection too (the app does that).
    points: Vec<PointId>,
    segments: Vec<PointId>,
    /// The selected notches, sorted (ticket 08).
    notches: Vec<NotchId>,
    /// The marquee, mm.
    marquee: Option<(Point, Point)>,
    pub(crate) drag: Option<Drag>,
}

#[derive(Debug)]
pub(crate) enum Drag {
    /// `grab` follows the pointer (and snaps to the grid); the other points move with it.
    Points {
        points: Vec<PointId>,
        grab: PointId,
        /// The position of `grab` and of the pointer at the start, mm.
        origin: Point,
        pointer: Point,
        /// The fold mirror when the drag started on the mirrored `grab` (ticket 09).
        mirror: Option<Mirror>,
    },
    Handle {
        segment: PointId,
        handle: HandleEnd,
        /// The handle position (mirrored with `mirror`) minus the pointer at the start, mm.
        offset: Point,
        mirror: Option<Mirror>,
    },
    /// A point's handle in the size `size` follows the pointer (v2 ticket 33): the selected
    /// points move in that size.
    Size {
        points: Vec<PointId>,
        grab: PointId,
        size: usize,
        /// Only this size; else each size moves with it by equal steps.
        one: bool,
        /// The handle's place minus the pointer at the start, mm.
        offset: Point,
    },
    /// A notch follows the pointer along its outline.
    Notch { notch: NotchId },
    /// A dart or a pleat follows the pointer along its edge (ticket 47): its middle at the
    /// pointer's place along the edge, less `offset` (mm, where it was grabbed).
    Run {
        run: Run,
        offset: f64,
        /// The fold mirror when the drag started on the mirrored half (the pointer is mirrored).
        mirror: Option<Mirror>,
    },
}

impl EditState {
    /// The selected points (v2 ticket 33: the nest has their handles).
    pub(crate) fn points(&self) -> &[PointId] {
        &self.points
    }

    fn has_point(&self, id: PointId) -> bool {
        self.points.binary_search(&id).is_ok()
    }

    pub(crate) fn has_segment(&self, id: PointId) -> bool {
        self.segments.binary_search(&id).is_ok()
    }

    pub(crate) fn has_notch(&self, id: NotchId) -> bool {
        self.notches.binary_search(&id).is_ok()
    }

    /// Sets the selected notches (sorted). True if they changed.
    pub(crate) fn set_notches(&mut self, notches: Vec<NotchId>) -> bool {
        let changed = notches != self.notches;
        self.notches = notches;
        changed
    }

    /// The segments that the selection touches, in drawing order: the selected segments and the
    /// two segments of each selected point. Their curve handles show, and their lengths.
    fn touched_segments(&self, engine: &Engine) -> Vec<PointId> {
        let mut out = Vec::new();
        for piece in engine.pieces() {
            for (start, _, _) in piece.all_segments() {
                let end = piece.segment_end(start);
                if self.has_segment(start)
                    || self.has_point(start)
                    || end.is_some_and(|e| self.has_point(e))
                {
                    out.push(start);
                }
            }
        }
        out
    }

    pub(crate) fn draw_marquee(&self, strokes: &mut Strokes) {
        if let Some((a, b)) = self.marquee {
            strokes.rectangle(a, b, StrokeStyle::Marquee);
        }
    }
}

/// The pattern layer: the outlines, the selection, the marks (internal lines, notches, grainlines),
/// and on top the points and curve handles of the selected pieces. A selected piece without
/// selected points, segments or notches has a selection outline; with them, a normal outline with
/// its selected segments in the selection color.
pub(crate) fn draw_pattern(
    strokes: &mut Strokes,
    engine: &Engine,
    selection: &[PieceId],
    edit: &EditState,
) {
    let mut selected = Vec::new();
    for piece in engine.pieces() {
        if selection.binary_search(&piece.id()).is_ok() {
            selected.push(piece);
        } else {
            strokes.path(&piece.full_path(), StrokeStyle::Outline);
        }
    }
    // Selected outlines last, so they are on top where pieces overlap.
    for piece in &selected {
        let parts: Vec<(Point, Segment)> = piece
            .segment_images()
            .into_iter()
            .filter(|(start, ..)| {
                edit.has_segment(*start) && piece.outline().iter().any(|s| s.start == *start)
            })
            .map(|(_, from, segment, _)| (from, segment))
            .collect();
        let has_points = piece.path_points().any(|id| edit.has_point(id))
            || piece.all_segments().any(|(id, _, _)| edit.has_segment(id))
            || piece.notches().iter().any(|n| edit.has_notch(n.id()));
        if parts.is_empty() && !has_points {
            strokes.path(&piece.full_path(), StrokeStyle::Selection);
            continue;
        }
        strokes.path(&piece.full_path(), StrokeStyle::Outline);
        for (from, segment) in parts {
            let path = Path {
                start: from,
                segments: vec![segment],
                closed: false,
            };
            strokes.path(&path, StrokeStyle::Selection);
        }
    }
    for piece in engine.pieces() {
        crate::pattern_marks::draw_marks(strokes, piece, edit);
    }
    let touched = edit.touched_segments(engine);
    for piece in &selected {
        for (start, from, segment, _) in piece.segment_images() {
            if let Segment::Cubic { ctrl1, ctrl2, to } = segment
                && touched.contains(&start)
            {
                strokes.curve_handle(from, ctrl1);
                strokes.curve_handle(to, ctrl2);
            }
        }
        for (id, at, _) in piece.point_images() {
            strokes.point_handle(at, edit.has_point(id));
        }
    }
}

#[wasm_bindgen]
impl PatternCanvas {
    /// Sets the selected points and segments (a segment by its start point). UI state.
    #[wasm_bindgen(js_name = setEditSelection)]
    pub fn set_edit_selection(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "PointId[]")] points: JsValue,
        #[wasm_bindgen(unchecked_param_type = "PointId[]")] segments: JsValue,
    ) -> Result<(), JsError> {
        let read = |value: JsValue| -> Result<Vec<PointId>, JsError> {
            let mut ids: Vec<PointId> = serde_wasm_bindgen::from_value(value)
                .map_err(|e| JsError::new(&format!("Not a list of point IDs: {e}")))?;
            ids.sort_unstable();
            ids.dedup();
            Ok(ids)
        };
        let (points, segments) = (read(points)?, read(segments)?);
        if points != self.edit.points || segments != self.edit.segments {
            self.edit.points = points;
            self.edit.segments = segments;
            self.selection_version += 1;
        }
        Ok(())
    }

    /// What is under the pointer at (x, y) CSS px for the Select tool, or null. `tolerance` is in
    /// CSS px. Curve handles count only where they show (the curves that the selection touches).
    #[wasm_bindgen(js_name = editHit, unchecked_return_type = "EditHit | null")]
    pub fn edit_hit(&self, x: f64, y: f64, tolerance: f64) -> Result<JsValue, JsError> {
        let at = self.view.to_mm([x, y]);
        let tolerance = tolerance / self.view.scale();
        let engine = self.engine.borrow();
        if !at.is_finite() {
            return to_js(&None::<EditHit>);
        }
        let touched = self.edit.touched_segments(&engine);
        let handle = engine.handle_at(at, tolerance, &touched);
        let point = engine.point_at(at, tolerance);
        let hit = match (handle, point) {
            (Some(h), p) if p.is_none_or(|p| h.distance < p.distance) => Some(EditHit::Handle {
                piece: h.piece,
                segment: h.segment,
                handle: h.handle,
            }),
            (_, Some(p)) => Some(EditHit::Point {
                piece: p.piece,
                point: p.point,
            }),
            _ => engine
                .notch_at(at, tolerance)
                .map(|n| EditHit::Notch {
                    piece: n.piece,
                    notch: n.notch,
                })
                .or_else(|| {
                    // A dart or a pleat, or a segment: the nearer (ticket 47).
                    let segment = engine.segment_at(at, tolerance);
                    match engine
                        .run_at(at, tolerance)
                        .filter(|r| segment.is_none_or(|s| r.distance < s.distance))
                    {
                        Some(r) => Some(EditHit::Run {
                            piece: r.piece,
                            run: r.run,
                        }),
                        None => segment.map(|s| EditHit::Segment {
                            piece: s.piece,
                            segment: s.segment,
                            t: s.t,
                        }),
                    }
                })
                .or_else(|| {
                    engine
                        .piece_at(at, tolerance)
                        .map(|piece| EditHit::Piece { piece })
                }),
        };
        to_js(&hit)
    }

    /// The outline points in the rectangle between two pointer positions (CSS px).
    #[wasm_bindgen(js_name = pointsInRect, unchecked_return_type = "PointId[]")]
    pub fn points_in_rect(&self, x0: f64, y0: f64, x1: f64, y1: f64) -> Result<JsValue, JsError> {
        let mut rect = Rect::at(self.view.to_mm([x0, y0]));
        rect.include(self.view.to_mm([x1, y1]));
        to_js(&self.engine.borrow().points_in(rect))
    }

    /// Shows the marquee between two pointer positions (CSS px).
    #[wasm_bindgen(js_name = setMarquee)]
    pub fn set_marquee(&mut self, x0: f64, y0: f64, x1: f64, y1: f64) {
        self.edit.marquee = Some((self.view.to_mm([x0, y0]), self.view.to_mm([x1, y1])));
        self.overlay_version += 1;
    }

    #[wasm_bindgen(js_name = clearMarquee)]
    pub fn clear_marquee(&mut self) {
        if self.edit.marquee.take().is_some() {
            self.overlay_version += 1;
        }
    }

    /// Starts a drag of `points` with the pointer at (x, y) CSS px: `grab` (one of them) follows
    /// the pointer and snaps to the grid when snap is on. False if `grab` is not in the project.
    #[wasm_bindgen(js_name = dragPointsStart)]
    pub fn drag_points_start(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "PointId[]")] points: JsValue,
        #[wasm_bindgen(unchecked_param_type = "PointId")] grab: f64,
        x: f64,
        y: f64,
    ) -> Result<bool, JsError> {
        let points: Vec<PointId> = serde_wasm_bindgen::from_value(points)
            .map_err(|e| JsError::new(&format!("Not a list of point IDs: {e}")))?;
        let grab = PointId(grab as u64);
        let engine = self.engine.borrow();
        let Some(origin) = engine.pieces().find_map(|p| p.point(grab)) else {
            drop(engine);
            self.edit.drag = None;
            return Ok(false);
        };
        let pointer = self.view.to_mm([x, y]);
        let mirror = crate::pattern_fold::drag_mirror(&engine, &points, grab, pointer);
        drop(engine);
        self.edit.drag = Some(Drag::Points {
            points,
            grab,
            origin,
            pointer,
            mirror,
        });
        Ok(true)
    }

    /// Starts a drag of a curve handle with the pointer at (x, y) CSS px. False if the segment
    /// is not a curve in the project.
    #[wasm_bindgen(js_name = dragHandleStart)]
    pub fn drag_handle_start(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "PointId")] segment: f64,
        #[wasm_bindgen(unchecked_param_type = "HandleEnd")] handle: JsValue,
        x: f64,
        y: f64,
    ) -> Result<bool, JsError> {
        let handle: HandleEnd = serde_wasm_bindgen::from_value(handle)
            .map_err(|e| JsError::new(&format!("Not a handle: {e}")))?;
        let segment = PointId(segment as u64);
        let Some(position) = handle_position(&self.engine.borrow(), segment, handle) else {
            self.edit.drag = None;
            return Ok(false);
        };
        let pointer = self.view.to_mm([x, y]);
        let mirror =
            crate::pattern_fold::handle_mirror(&self.engine.borrow(), segment, position, pointer);
        let position = crate::pattern_fold::flip(mirror, position);
        self.edit.drag = Some(Drag::Handle {
            segment,
            handle,
            offset: Point::new(position.x - pointer.x, position.y - pointer.y),
            mirror,
        });
        Ok(true)
    }

    /// Starts a drag of the handle of `point` in the size `size` (`nestHit`) with the pointer at
    /// (x, y) CSS px. `one`: only that size changes.
    #[wasm_bindgen(js_name = dragSizeStart)]
    pub fn drag_size_start(&mut self, point: f64, size: usize, one: bool, x: f64, y: f64) -> bool {
        let grab = PointId(point as u64);
        let engine = self.engine.borrow();
        let at = self.view.to_mm([x, y]);
        let place = size_place(&engine, grab, size);
        drop(engine);
        self.edit.drag = place.map(|place| Drag::Size {
            points: self.edit.points.clone(),
            grab,
            size,
            one,
            offset: Point::new(place.x - at.x, place.y - at.y),
        });
        self.edit.drag.is_some()
    }

    /// The command that moves the dragged points, handle or notch to the pointer at (x, y) CSS px,
    /// or null if nothing moves. Send it to the engine in a gesture.
    #[wasm_bindgen(js_name = dragTo, unchecked_return_type = "Command | null")]
    pub fn drag_to(&self, x: f64, y: f64) -> Result<JsValue, JsError> {
        let at = self.view.to_mm([x, y]);
        let engine = self.engine.borrow();
        let command = match &self.edit.drag {
            _ if !at.is_finite() => None,
            None => None,
            Some(Drag::Points {
                points,
                grab,
                origin,
                pointer,
                mirror,
            }) => {
                // From the mirrored half: the image follows the pointer and snaps (ticket 09).
                let start = crate::pattern_fold::flip(*mirror, *origin);
                let mut target = Point::new(start.x + at.x - pointer.x, start.y + at.y - pointer.y);
                if self.snap {
                    target = target.snap_to_grid(snap_step(self.view.scale()));
                }
                let target = crate::pattern_fold::flip(*mirror, target);
                engine
                    .pieces()
                    .find_map(|p| p.point(*grab))
                    .filter(|current| *current != target)
                    .map(|current| Command::MovePoints {
                        points: points.clone(),
                        delta: Point::new(target.x - current.x, target.y - current.y),
                    })
            }
            Some(Drag::Handle {
                segment,
                handle,
                offset,
                mirror,
            }) => {
                let target = Point::new(at.x + offset.x, at.y + offset.y);
                let target = crate::pattern_fold::flip(*mirror, target);
                handle_position(&engine, *segment, *handle)
                    .filter(|current| *current != target)
                    .map(|_| Command::MoveHandle {
                        segment: *segment,
                        handle: *handle,
                        position: target,
                    })
            }
            Some(Drag::Size {
                points,
                grab,
                size,
                one,
                offset,
            }) => {
                let mut target = Point::new(at.x + offset.x, at.y + offset.y);
                if self.snap {
                    target = target.snap_to_grid(snap_step(self.view.scale()));
                }
                size_place(&engine, *grab, *size)
                    .filter(|current| *current != target)
                    .map(|current| Command::MoveSizePoints {
                        points: points.clone(),
                        size: *size,
                        delta: Point::new(target.x - current.x, target.y - current.y),
                        all: !one,
                    })
            }
            Some(Drag::Notch { notch }) => {
                let flatten = (0.25 / self.view.scale()).clamp(1e-3, 0.5);
                crate::pattern_marks::notch_drag_command(&engine, *notch, at, flatten)
            }
            Some(Drag::Run {
                run,
                offset,
                mirror,
            }) => {
                let at = crate::pattern_fold::flip(*mirror, at);
                crate::pattern_darts::drag_command(&engine, *run, at, *offset, self.edge_snap())
            }
        };
        to_js(&command)
    }

    /// Ends the drag (after the last `dragTo`).
    #[wasm_bindgen(js_name = dragEnd)]
    pub fn drag_end(&mut self) {
        self.edit.drag = None;
    }

    /// The length labels of the segments that the selection touches (the selected segments and
    /// the two segments of each selected point), at the middle of each segment's length, outside
    /// the piece.
    #[wasm_bindgen(js_name = lengthLabels, unchecked_return_type = "LengthLabel[]")]
    pub fn length_labels(&self) -> Result<JsValue, JsError> {
        let engine = self.engine.borrow();
        // A highlight (ticket 14) shows in place of the selection: no lengths of the selection.
        let touched = match self.highlight {
            Some(_) => Default::default(),
            None => self.edit.touched_segments(&engine),
        };
        let mut labels = Vec::new();
        for piece in engine.pieces() {
            // The outside is on the left of the direction of travel for a clockwise outline.
            let side = if piece.path().signed_area() >= 0.0 {
                1.0
            } else {
                -1.0
            };
            for (start, from, segment) in piece.all_segments() {
                if labels.len() == MAX_LABELS || !touched.contains(&start) {
                    continue;
                }
                let length = segment.length(from);
                let t = segment.t_at_length(from, 0.5 * length);
                let middle = self.view.to_css(segment.point_at(from, t));
                let out = segment
                    .direction_at(from, t)
                    .map_or(Point::default(), |d| Point::new(d.y * side, -d.x * side));
                labels.push(LengthLabel {
                    segment: start,
                    x: middle[0] + out.x * LABEL_OFFSET,
                    y: middle[1] + out.y * LABEL_OFFSET,
                    length,
                });
            }
        }
        to_js(&labels)
    }
}

/// Where the point is in the size `size` (v2 ticket 33), mm.
fn size_place(engine: &toile_engine::Engine, point: PointId, size: usize) -> Option<Point> {
    let base = engine.pieces().find_map(|p| p.point(point))?;
    let step = *engine.steps_of(point)?.get(size)?;
    Some(Point::new(base.x + step.x, base.y + step.y))
}

/// The position of a curve handle, mm, or `None` if the segment is not a curve in the project.
fn handle_position(engine: &Engine, segment: PointId, handle: HandleEnd) -> Option<Point> {
    let (_, curve) = engine.pieces().find_map(|p| p.segment(segment))?;
    match (curve, handle) {
        (Segment::Cubic { ctrl1, .. }, HandleEnd::Start) => Some(ctrl1),
        (Segment::Cubic { ctrl2, .. }, HandleEnd::End) => Some(ctrl2),
        (Segment::Line { .. }, _) => None,
    }
}
