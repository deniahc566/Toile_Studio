//! The darts and pleats part of `PatternCanvas` (ticket 47): how they are drawn, the Dart and
//! Pleat tools, the selected darts and pleats, and the Select tool's drag of one along its edge.
//!
//! - Dart tool: a press on a straight edge starts a dart there; a drag puts its apex at the
//!   pointer (the length and the angle follow it, the canvas draws the dart in the overlay); the
//!   release gives the `addDart` command. A click or a tap without a drag gives the default dart,
//!   square to the edge ([`DEFAULT_DART`]).
//! - Pleat tool: a click or a tap on a straight edge gives the default pleat there
//!   ([`DEFAULT_PLEAT`]): a knife pleat.
//! - Select tool: a press on a dart's centre line or a pleat's fold lines selects it; a drag
//!   moves it along its edge (`setDart`, `setPleat` in a gesture). The apex of a dart is an
//!   outline point: a drag of it changes the dart's length and angle.
//!
//! Drawing: a dart has its centre line, from the middle of its opening to the apex
//! (`canvas-internal`, as an internal line: the design system's "Internal line, dart"); its legs
//! are outline. A pleat has its fold lines dashed as the fold line (the visible fold and the inner
//! fold), its placement line solid, and a direction mark from the fold to the placement line near
//! the edge. A selected dart or pleat is in the selection color. A folded piece shows their
//! mirror images too.
//!
//! As the rest of the canvas, this is UI state: JavaScript gets the commands and sends them to
//! `Engine.dispatch`. Positions come in CSS px from the top-left corner of the canvas, tolerances
//! in CSS px.

use serde::Serialize;
use toile_engine::geometry::Point;
use toile_engine::{
    Command, DART_ANGLE, DART_LENGTH, DartId, DartShape, EdgeLine, Engine, Mirror, Piece, PieceId,
    PleatId, PleatKind, PleatLineKind, PleatShape, PointId,
};
use toile_render::grid::snap_step;
use toile_render::{StrokeStyle, Strokes};
use wasm_bindgen::prelude::*;

use crate::pattern_canvas::PatternCanvas;
use crate::pattern_edit::Drag;
use crate::to_js;

#[wasm_bindgen(typescript_custom_section)]
const DART_TYPES: &'static str = r#"
/** A dart or a pleat under the pointer (the Select tool, the Dart and Pleat tools). */
export type DartHit = { kind: "dart"; piece: PieceId; dart: DartId } | { kind: "pleat"; piece: PieceId; pleat: PleatId };

/** What a press of the Dart tool found: a place on an edge (the dart's middle), or nothing there. */
export type DartStart = "edge" | "none";
"#;

/// A new dart's numbers when the Dart tool gives none: mm, mm, mm and degrees (position, width,
/// length, angle; the position is where the user clicked).
pub const DEFAULT_DART: [f64; 3] = [20.0, 80.0, 0.0];
/// A new pleat's numbers: its depth and the length of its fold lines, mm. A knife pleat that
/// folds toward the edge's end.
pub const DEFAULT_PLEAT: [f64; 2] = [20.0, 150.0];
/// A drag of the Dart tool shorter than this (mm from the edge) gives the default dart.
const MIN_DRAG: f64 = DART_LENGTH[0];
/// The direction mark of a pleat: its arrowhead's side (mm) and angle.
const ARROW_SIZE: f64 = 4.0;
const ARROW_ANGLE: f64 = 28.0;

/// The darts and pleats part of the canvas state.
#[derive(Debug, Default)]
pub(crate) struct DartState {
    /// The selected darts and pleats, sorted.
    darts: Vec<DartId>,
    pleats: Vec<PleatId>,
    /// The Dart tool's press: the edge, where on it (mm from the segment's start) and the apex
    /// at the pointer (mm), once it moved.
    press: Option<DartPress>,
}

#[derive(Debug, Clone, Copy)]
struct DartPress {
    segment: PointId,
    edge: EdgeLine,
    position: f64,
    apex: Option<Point>,
    /// The fold mirror when the press was on the mirrored half of a folded piece.
    mirror: Option<Mirror>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum DartHit {
    Dart { piece: PieceId, dart: DartId },
    Pleat { piece: PieceId, pleat: PleatId },
}

impl DartState {
    fn has_dart(&self, id: DartId) -> bool {
        self.darts.binary_search(&id).is_ok()
    }

    fn has_pleat(&self, id: PleatId) -> bool {
        self.pleats.binary_search(&id).is_ok()
    }
}

/// The darts and pleats of every piece (the pattern layer). `unit` is mm per CSS px for the
/// dashes.
pub(crate) fn draw_darts(strokes: &mut Strokes, engine: &Engine, state: &DartState, unit: f64) {
    for piece in engine.pieces() {
        let mirror = piece.mirror();
        let images = |a: Point, b: Point| {
            std::iter::once((a, b)).chain(mirror.map(|m| (m.point(a), m.point(b))))
        };
        for (dart, shape) in piece.dart_shapes() {
            let selected = state.has_dart(dart.id());
            let style = if selected {
                StrokeStyle::Selection
            } else {
                StrokeStyle::InternalLine
            };
            for (a, b) in images(shape.middle, shape.apex) {
                strokes.line(a, b, style);
            }
            if selected {
                for (a, b) in images(shape.start, shape.apex).chain(images(shape.apex, shape.end)) {
                    strokes.line(a, b, StrokeStyle::Selection);
                }
            }
        }
        for (pleat, shape) in piece.pleat_shapes() {
            let selected = state.has_pleat(pleat.id());
            for line in &shape.lines {
                for (a, b) in images(line.from, line.to) {
                    match (selected, line.kind) {
                        (true, _) => strokes.line(a, b, StrokeStyle::Selection),
                        (false, PleatLineKind::Placement) => {
                            strokes.line(a, b, StrokeStyle::InternalLine)
                        }
                        (false, _) => {
                            for (p, q) in crate::pattern_fold::dashes(a, b, unit) {
                                strokes.line(p, q, StrokeStyle::FoldLine);
                            }
                        }
                    }
                }
            }
            let style = if selected {
                StrokeStyle::Selection
            } else {
                StrokeStyle::InternalLine
            };
            for &(from, to) in &shape.arrows {
                for (a, b) in images(from, to) {
                    draw_arrow(strokes, a, b, style);
                }
            }
        }
    }
}

/// A line from `from` to `to` with an arrowhead at `to`.
fn draw_arrow(strokes: &mut Strokes, from: Point, to: Point, style: StrokeStyle) {
    let length = from.distance(to);
    if length.is_nan() || length <= 0.0 {
        return;
    }
    strokes.line(from, to, style);
    let back = Point::new((from.x - to.x) / length, (from.y - to.y) / length);
    let size = ARROW_SIZE.min(0.4 * length);
    for turn in [ARROW_ANGLE, -ARROW_ANGLE] {
        let (sin, cos) = turn.to_radians().sin_cos();
        let arm = Point::new(back.x * cos - back.y * sin, back.x * sin + back.y * cos);
        strokes.line(
            to,
            Point::new(to.x + arm.x * size, to.y + arm.y * size),
            style,
        );
    }
}

/// The Dart tool's dart while the pointer drags its apex (the overlay layer).
pub(crate) fn draw_dart_press(strokes: &mut Strokes, state: &DartState) {
    let Some(press) = state.press else {
        return;
    };
    let Some(apex) = press.apex else {
        return;
    };
    let half = 0.5 * DEFAULT_DART[0];
    let [start, end] =
        [press.position - half, press.position + half].map(|s| press.edge.at(s, 0.0));
    let flip = |p: Point| press.mirror.map_or(p, |m| m.point(p));
    for (a, b) in [
        (start, apex),
        (apex, end),
        (press.edge.at(press.position, 0.0), apex),
    ] {
        strokes.line(flip(a), flip(b), StrokeStyle::Draft);
    }
}

/// The dart or pleat nearest to `at` within `tolerance` mm, and its distance (mm): a dart's
/// centre line, a pleat's fold lines or direction marks (and their images on a folded piece). On
/// a tie, the piece on top.
pub(crate) fn dart_at(engine: &Engine, at: Point, tolerance: f64) -> Option<(f64, DartHit)> {
    let mut best: Option<(f64, DartHit)> = None;
    for piece in engine.pieces() {
        let mirror = piece.mirror();
        let near = |a: Point, b: Point| {
            let d = toile_engine::geometry::distance_to_segment(at, a, b);
            mirror.map_or(d, |m| {
                d.min(toile_engine::geometry::distance_to_segment(
                    at,
                    m.point(a),
                    m.point(b),
                ))
            })
        };
        for (dart, shape) in piece.dart_shapes() {
            let distance = near(shape.middle, shape.apex);
            if distance <= tolerance && best.as_ref().is_none_or(|b| distance <= b.0) {
                best = Some((
                    distance,
                    DartHit::Dart {
                        piece: piece.id(),
                        dart: dart.id(),
                    },
                ));
            }
        }
        for (pleat, shape) in piece.pleat_shapes() {
            let distance = shape
                .lines
                .iter()
                .map(|line| (line.from, line.to))
                .chain(shape.arrows.iter().copied())
                .map(|(a, b)| near(a, b))
                .fold(f64::INFINITY, f64::min);
            if distance <= tolerance && best.as_ref().is_none_or(|b| distance <= b.0) {
                best = Some((
                    distance,
                    DartHit::Pleat {
                        piece: piece.id(),
                        pleat: pleat.id(),
                    },
                ));
            }
        }
    }
    best
}

/// The straight outline segment under `at` (within `tolerance` mm) and where on it, mm from its
/// start: (piece, segment, edge, position, the fold mirror if `at` is on the mirrored half).
fn edge_at(
    engine: &Engine,
    at: Point,
    tolerance: f64,
) -> Option<(PieceId, PointId, EdgeLine, f64, Option<Mirror>)> {
    let hit = engine.outline_at(at, tolerance)?;
    let piece = engine.piece(hit.piece)?;
    let end = piece.segment_end(hit.segment)?;
    let edge = piece.edge_line(hit.segment, end)?;
    let mirror = if hit.mirrored { piece.mirror() } else { None };
    Some((
        hit.piece,
        hit.segment,
        edge,
        hit.fraction * edge.length,
        mirror,
    ))
}

/// The length and the angle of a dart whose middle is `position` on `edge` and whose apex is at
/// `apex` (mm): the angle within the dart's range, the length at least its least.
fn dart_toward(edge: &EdgeLine, position: f64, apex: Point) -> (f64, f64) {
    let across = edge.along_of(apex) - position;
    let into = edge.depth_of(apex);
    let [min, max] = DART_ANGLE;
    let angle = across.atan2(into).to_degrees().clamp(min, max);
    (across.hypot(into).max(DART_LENGTH[0]), angle)
}

/// The current numbers of a dart, or `None` if it is not in the project.
fn dart_shape(engine: &Engine, dart: DartId) -> Option<DartShape> {
    engine.pieces().find_map(|piece| {
        let dart = piece.dart(dart)?;
        piece.dart_shape(dart)
    })
}

fn pleat_shape(engine: &Engine, pleat: PleatId) -> Option<(PleatShape, &Piece)> {
    engine.pieces().find_map(|piece| {
        let p = piece.pleat(pleat)?;
        Some((piece.pleat_shape(p)?, piece))
    })
}

/// The command of a drag of `id` (a dart or a pleat) to the pointer at `at` (mm): its middle at the
/// pointer's place along its edge, less `offset`, snapped to `step` mm (none: 0). `None` if it does
/// not move.
pub(crate) fn drag_command(
    engine: &Engine,
    target: DragTarget,
    at: Point,
    offset: f64,
    step: f64,
) -> Option<Command> {
    let snap = |s: f64| {
        if step > 0.0 {
            (s / step).round() * step
        } else {
            s
        }
    };
    match target {
        DragTarget::Dart(dart) => {
            let shape = dart_shape(engine, dart)?;
            let position = snap(shape.edge.along_of(at) - offset);
            let size = shape.size;
            ((position - size.position).abs() > 1e-9).then_some(Command::SetDart {
                dart,
                position,
                width: size.width,
                length: size.length,
                angle: size.angle,
            })
        }
        DragTarget::Pleat(pleat) => {
            let (shape, _) = pleat_shape(engine, pleat)?;
            let position = snap(shape.edge.along_of(at) - offset);
            let size = shape.size;
            ((position - size.position).abs() > 1e-9).then_some(Command::SetPleat {
                pleat,
                position,
                kind: size.kind,
                depth: size.depth,
                length: size.length,
                reverse: size.reverse,
            })
        }
    }
}

/// What a Select tool drag moves along its edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum DragTarget {
    Dart(DartId),
    Pleat(PleatId),
}

#[wasm_bindgen]
impl PatternCanvas {
    /// The dart or pleat under the pointer at (x, y) CSS px (within `tolerance` CSS px), or null.
    #[wasm_bindgen(js_name = dartHit, unchecked_return_type = "DartHit | null")]
    pub fn dart_hit(&self, x: f64, y: f64, tolerance: f64) -> Result<JsValue, JsError> {
        let at = self.view.to_mm([x, y]);
        let tolerance = tolerance / self.view.scale();
        to_js(&dart_at(&self.engine.borrow(), at, tolerance).map(|(_, hit)| hit))
    }

    /// Sets the selected darts and pleats. UI state.
    #[wasm_bindgen(js_name = setDartSelection)]
    pub fn set_dart_selection(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "DartId[]")] darts: JsValue,
        #[wasm_bindgen(unchecked_param_type = "PleatId[]")] pleats: JsValue,
    ) -> Result<(), JsError> {
        let mut darts: Vec<DartId> = serde_wasm_bindgen::from_value(darts)
            .map_err(|e| JsError::new(&format!("Not a list of dart IDs: {e}")))?;
        let mut pleats: Vec<PleatId> = serde_wasm_bindgen::from_value(pleats)
            .map_err(|e| JsError::new(&format!("Not a list of pleat IDs: {e}")))?;
        darts.sort_unstable();
        darts.dedup();
        pleats.sort_unstable();
        pleats.dedup();
        if darts != self.darts.darts || pleats != self.darts.pleats {
            self.darts.darts = darts;
            self.darts.pleats = pleats;
            self.selection_version += 1;
        }
        Ok(())
    }

    /// Starts a drag of a dart (`kind` "dart") or a pleat ("pleat") along its edge with the
    /// pointer at (x, y) CSS px (Select tool). False if it is not in the project. Then `dragTo`
    /// gives `setDart` or `setPleat` commands.
    #[wasm_bindgen(js_name = dragDartStart)]
    pub fn drag_dart_start(&mut self, kind: &str, id: f64, x: f64, y: f64) -> bool {
        let pointer = self.view.to_mm([x, y]);
        let engine = self.engine.borrow();
        let (target, edge, position) = match kind {
            "dart" => {
                let dart = DartId(id as u64);
                let Some(shape) = dart_shape(&engine, dart) else {
                    drop(engine);
                    self.edit.drag = None;
                    return false;
                };
                (DragTarget::Dart(dart), shape.edge, shape.size.position)
            }
            _ => {
                let pleat = PleatId(id as u64);
                let Some((shape, _)) = pleat_shape(&engine, pleat) else {
                    drop(engine);
                    self.edit.drag = None;
                    return false;
                };
                (DragTarget::Pleat(pleat), shape.edge, shape.size.position)
            }
        };
        // A press on the mirrored half of a folded piece: the pointer's image moves the dart.
        let mirror = engine
            .pieces()
            .find(|p| match target {
                DragTarget::Dart(d) => p.dart(d).is_some(),
                DragTarget::Pleat(q) => p.pleat(q).is_some(),
            })
            .and_then(Piece::image_mirror)
            .filter(|m| m.side(pointer) > 0.0);
        drop(engine);
        let at = crate::pattern_fold::flip(mirror, pointer);
        self.edit.drag = Some(Drag::Dart {
            target,
            offset: edge.along_of(at) - position,
            mirror,
        });
        true
    }

    /// A press of the Dart tool at (x, y) CSS px: on a straight edge (within `tolerance` CSS
    /// px) the dart starts there. Returns "edge", or "none" if no outline is there.
    #[wasm_bindgen(js_name = dartStart, unchecked_return_type = "DartStart")]
    pub fn dart_start(&mut self, x: f64, y: f64, tolerance: f64) -> String {
        let at = self.view.to_mm([x, y]);
        let tolerance = tolerance / self.view.scale();
        let found = edge_at(&self.engine.borrow(), at, tolerance);
        self.darts.press = found.map(|(_, segment, edge, position, mirror)| DartPress {
            segment,
            edge,
            position,
            apex: None,
            mirror,
        });
        self.overlay_version += 1;
        if self.darts.press.is_some() {
            "edge"
        } else {
            "none"
        }
        .to_owned()
    }

    /// The Dart tool's pointer moved to (x, y) CSS px during a press: the apex follows it.
    #[wasm_bindgen(js_name = dartTo)]
    pub fn dart_to(&mut self, x: f64, y: f64) {
        let at = self.view.to_mm([x, y]);
        if let Some(press) = &mut self.darts.press {
            // A press on the mirrored half: the real dart's apex is the image of the pointer.
            let at = press.mirror.map_or(at, |m| m.point(at));
            press.apex =
                (press.edge.depth_of(at) >= MIN_DRAG || press.apex.is_some()).then_some(at);
            self.overlay_version += 1;
        }
    }

    /// Ends the Dart tool's press: the `addDart` command (the apex at the pointer after a drag,
    /// else the default dart), or null if the press was not on an edge.
    #[wasm_bindgen(js_name = dartEnd, unchecked_return_type = "Command | null")]
    pub fn dart_end(&mut self) -> Result<JsValue, JsError> {
        let press = self.darts.press.take();
        self.overlay_version += 1;
        let command = press.map(|press| {
            let [width, length, angle] = DEFAULT_DART;
            let (length, angle) = press.apex.map_or((length, angle), |apex| {
                dart_toward(&press.edge, press.position, apex)
            });
            Command::AddDart {
                segment: press.segment,
                position: press.position,
                width,
                length,
                angle,
            }
        });
        to_js(&command)
    }

    /// Stops the Dart tool's press without a dart (Esc, another tool).
    #[wasm_bindgen(js_name = dartCancel)]
    pub fn dart_cancel(&mut self) {
        if self.darts.press.take().is_some() {
            self.overlay_version += 1;
        }
    }

    /// The `addPleat` command for a click or a tap at (x, y) CSS px with the Pleat tool: the
    /// default pleat at the nearest place on an outline within `tolerance` CSS px, or null.
    #[wasm_bindgen(js_name = pleatCommand, unchecked_return_type = "Command | null")]
    pub fn pleat_command(&self, x: f64, y: f64, tolerance: f64) -> Result<JsValue, JsError> {
        let at = self.view.to_mm([x, y]);
        let tolerance = tolerance / self.view.scale();
        let [depth, length] = DEFAULT_PLEAT;
        let command =
            edge_at(&self.engine.borrow(), at, tolerance).map(|(_, segment, _, position, _)| {
                Command::AddPleat {
                    segment,
                    position,
                    kind: PleatKind::Knife,
                    depth,
                    length,
                    reverse: false,
                }
            });
        to_js(&command)
    }
}

impl PatternCanvas {
    /// The step that a drag along an edge snaps to, mm (0 without snap): the grid's.
    pub(crate) fn edge_snap(&self) -> f64 {
        if self.snap {
            snap_step(self.view.scale())
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    /// A 300 × 200 mm rectangle with a dart on its hem (C → D, right to left) at 150 mm and a
    /// knife pleat on its top (A → B) at 100 mm.
    fn engine() -> Engine {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        engine
            .apply(Command::AddPiece {
                points: vec![p(0.0, 0.0), p(300.0, 0.0), p(300.0, 200.0), p(0.0, 200.0)],
                name: "Piece".into(),
            })
            .unwrap();
        let outline: Vec<PointId> = engine
            .pieces()
            .next()
            .unwrap()
            .outline()
            .iter()
            .map(|s| s.start)
            .collect();
        engine
            .apply(Command::AddDart {
                segment: outline[2],
                position: 150.0,
                width: 20.0,
                length: 80.0,
                angle: 0.0,
            })
            .unwrap();
        engine
            .apply(Command::AddPleat {
                segment: outline[0],
                position: 100.0,
                kind: PleatKind::Knife,
                depth: 20.0,
                length: 120.0,
                reverse: false,
            })
            .unwrap();
        engine
    }

    #[test]
    fn darts_and_pleats_are_hit_at_their_lines() {
        let engine = engine();
        let piece = engine.pieces().next().unwrap();
        let (dart, pleat) = (piece.darts()[0].id(), piece.pleats()[0].id());
        // The dart's centre line goes from (150, 200) up to (150, 120).
        assert!(
            matches!(dart_at(&engine, p(152.0, 160.0), 3.0), Some((_, DartHit::Dart { dart: d, .. })) if d == dart)
        );
        assert!(dart_at(&engine, p(160.0, 160.0), 3.0).is_none());
        // The pleat's fold line at x = 90, from the top down 120 mm.
        assert!(
            matches!(dart_at(&engine, p(91.0, 60.0), 3.0), Some((_, DartHit::Pleat { pleat: q, .. })) if q == pleat)
        );
    }

    #[test]
    fn a_drag_moves_a_dart_or_a_pleat_along_its_edge() {
        let engine = engine();
        let piece = engine.pieces().next().unwrap();
        let (dart, pleat) = (piece.darts()[0].id(), piece.pleats()[0].id());
        // The hem runs right to left: 30 mm to the left is 30 mm more along it. Snapped to 5 mm.
        let Some(Command::SetDart {
            position, width, ..
        }) = drag_command(&engine, DragTarget::Dart(dart), p(118.0, 190.0), 0.0, 5.0)
        else {
            panic!("a setDart command")
        };
        assert_eq!(position, 180.0);
        assert!((width - 20.0).abs() < 1e-9);
        // The grab 4 mm right of the pleat's middle: the middle follows 4 mm left of the pointer.
        let Some(Command::SetPleat { position, kind, .. }) =
            drag_command(&engine, DragTarget::Pleat(pleat), p(154.0, 10.0), 4.0, 0.0)
        else {
            panic!("a setPleat command")
        };
        assert!((position - 150.0).abs() < 1e-9);
        assert_eq!(kind, PleatKind::Knife);
        // No move: no command.
        assert_eq!(
            drag_command(&engine, DragTarget::Dart(dart), p(150.0, 150.0), 0.0, 0.0),
            None
        );
    }

    #[test]
    fn a_dart_toward_the_pointer() {
        let engine = engine();
        let piece = engine.pieces().next().unwrap();
        let outline = piece.outline();
        // The top edge, A → B: into the piece is down.
        let edge = piece.edge_line(outline[0].start, outline[1].start).unwrap();
        let (length, angle) = dart_toward(&edge, 200.0, p(200.0, 90.0));
        assert!((length - 90.0).abs() < 1e-9 && angle.abs() < 1e-9);
        // Toward the edge's end (B, on the right): a positive angle.
        let (length, angle) = dart_toward(&edge, 200.0, p(250.0, 50.0));
        assert!((length - 50.0 * 2f64.sqrt()).abs() < 1e-9 && (angle - 45.0).abs() < 1e-9);
        // Out of the piece or too far over: within the ranges.
        let (length, angle) = dart_toward(&edge, 200.0, p(200.0, -50.0));
        assert!(length >= DART_LENGTH[0] && angle.abs() <= DART_ANGLE[1]);
    }
}
