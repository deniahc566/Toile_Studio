//! The darts and pleats part of `PatternCanvas` (ticket 47): how they are drawn, the Dart and
//! Pleat tools, the selected darts and pleats, and the Select tool's drag of one along its edge.
//!
//! - Dart tool: a press on a straight edge starts a dart there; a drag puts its apex at the
//!   pointer (the length and the angle follow it, the canvas draws the dart in the overlay); the
//!   release gives the `addDart` command. A click or a tap without a drag gives the default dart,
//!   square to the edge ([`DEFAULT_DART`]).
//! - Pleat tool: a click or a tap on a straight edge gives the default pleat there
//!   ([`DEFAULT_PLEAT`]): a knife pleat.
//! - Select tool: a press on a dart's centre line or a pleat's fold lines selects it
//!   (`Engine::run_at`, in `editHit`); a drag moves it along its edge (`setDart`, `setPleat` in
//!   a gesture). The apex of a dart is an
//!   outline point: a drag of it changes the dart's length and angle.
//!
//! Drawing: a dart has its centre line, from the middle of its opening to the apex
//! (`canvas-internal`, as an internal line: the design system's "Internal line, dart"); its legs
//! are outline. A pleat has its fold lines dashed as the fold line (the visible fold and the inner
//! fold), its placement line solid, and a direction mark from the fold to the placement line near
//! the edge. A selected dart or pleat is in the selection color. A folded piece shows their
//! mirror images too (`Piece::dart_images`, `pleat_images`, as in `PieceGeometry`).
//!
//! As the rest of the canvas, this is UI state: JavaScript gets the commands and sends them to
//! `Engine.dispatch`. Positions come in CSS px from the top-left corner of the canvas, tolerances
//! in CSS px.

use serde::Serialize;
use toile_engine::geometry::Point;
use toile_engine::{
    Command, DART_ANGLE, DART_LENGTH, DartId, DartShape, DartSize, DartValue, EdgeLine, Engine,
    Mirror, Piece, PieceId, PleatId, PleatKind, PleatLineKind, PleatSize, PointId, Run,
};
use toile_render::grid::snap_step;
use toile_render::{StrokeStyle, Strokes};
use wasm_bindgen::prelude::*;

use crate::pattern_canvas::PatternCanvas;
use crate::pattern_edit::Drag;
use crate::to_js;

#[wasm_bindgen(typescript_custom_section)]
const DART_TYPES: &'static str = r#"
/** The range of each number of a dart or a pleat (dartRanges(); toile_engine::DartValue::range): mm, the angle in degrees. */
export interface DartRanges {
  width: [number, number];
  length: [number, number];
  angle: [number, number];
  depth: [number, number];
  /** The length of a pleat's fold lines. */
  foldLength: [number, number];
}

/** A dart or a pleat (the Select tool's hit and drag). */
export type Run = { type: "dart"; id: DartId } | { type: "pleat"; id: PleatId };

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
/// The direction mark of a pleat: its arrowhead's side, mm.
const ARROW_SIZE: f64 = 4.0;

/// The range of each number of a dart or a pleat (`DartValue::range`), for the inspector.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct DartRanges {
    width: [f64; 2],
    length: [f64; 2],
    angle: [f64; 2],
    depth: [f64; 2],
    fold_length: [f64; 2],
}

/// The range of each number of a dart or a pleat: mm, the angle in degrees.
#[wasm_bindgen(js_name = dartRanges, unchecked_return_type = "DartRanges")]
pub fn dart_ranges() -> Result<JsValue, JsError> {
    let range = |value: DartValue| value.range().0;
    to_js(&DartRanges {
        width: range(DartValue::Width),
        length: range(DartValue::Length),
        angle: range(DartValue::Angle),
        depth: range(DartValue::Depth),
        fold_length: range(DartValue::FoldLength),
    })
}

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

impl DartPress {
    /// The numbers of the dart that the press gives (the default width): its apex toward the
    /// pointer, or `None` before the pointer moved.
    fn size(&self) -> Option<DartSize> {
        let (length, angle) = dart_toward(&self.edge, self.position, self.apex?);
        Some(DartSize {
            position: self.position,
            width: DEFAULT_DART[0],
            length,
            angle,
        })
    }
}

impl DartState {
    fn has_dart(&self, id: DartId) -> bool {
        self.darts.binary_search(&id).is_ok()
    }

    fn has_pleat(&self, id: PleatId) -> bool {
        self.pleats.binary_search(&id).is_ok()
    }
}

/// The darts and pleats of every piece, with their images on a folded piece (the pattern layer).
/// `unit` is mm per CSS px for the dashes.
pub(crate) fn draw_darts(strokes: &mut Strokes, engine: &Engine, state: &DartState, unit: f64) {
    for piece in engine.pieces() {
        let Some(images) = engine.run_images(piece.id()) else {
            continue;
        };
        for dart in &images.darts {
            if state.has_dart(dart.dart) {
                for (a, b) in [
                    (dart.middle, dart.apex),
                    (dart.start, dart.apex),
                    (dart.apex, dart.end),
                ] {
                    strokes.line(a, b, StrokeStyle::Selection);
                }
            } else {
                strokes.line(dart.middle, dart.apex, StrokeStyle::InternalLine);
            }
        }
        for pleat in &images.pleats {
            let selected = state.has_pleat(pleat.pleat);
            for line in &pleat.lines {
                let (a, b) = (line.from, line.to);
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
            let style = if selected {
                StrokeStyle::Selection
            } else {
                StrokeStyle::InternalLine
            };
            for &(from, to) in &pleat.arrows {
                draw_arrow(strokes, from, to, style);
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
    crate::pattern_marks::arrowhead(strokes, to, back, size, style);
}

/// The Dart tool's dart while the pointer drags its apex (the overlay layer): the dart that the
/// release adds ([`dart_toward`]).
pub(crate) fn draw_dart_press(strokes: &mut Strokes, state: &DartState) {
    let Some(press) = state.press else {
        return;
    };
    let Some(size) = press.size() else {
        return;
    };
    let [start, apex, end] = size.points_on(&press.edge);
    let middle = press.edge.at(press.position, 0.0);
    let flip = |p: Point| crate::pattern_fold::flip(press.mirror, p);
    for (a, b) in [(start, apex), (apex, end), (middle, apex)] {
        strokes.line(flip(a), flip(b), StrokeStyle::Draft);
    }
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
/// `apex` (mm; `EdgeLine::dart_size`): the angle within the dart's range, the length at least its
/// least.
fn dart_toward(edge: &EdgeLine, position: f64, apex: Point) -> (f64, f64) {
    let (length, angle) = edge.dart_size(position, apex);
    let [min, max] = DART_ANGLE;
    (length.max(DART_LENGTH[0]), angle.clamp(min, max))
}

/// The current numbers of a dart, or `None` if it is not in the project.
fn dart_shape(engine: &Engine, dart: DartId) -> Option<DartShape> {
    engine.pieces().find_map(|piece| {
        let dart = piece.dart(dart)?;
        piece.dart_shape(dart)
    })
}

/// The current edge and numbers of a pleat with its piece, or `None` if it is not in the project.
fn pleat_size(engine: &Engine, pleat: PleatId) -> Option<(&Piece, EdgeLine, PleatSize)> {
    engine.pieces().find_map(|piece| {
        let (edge, size) = piece.pleat_size(piece.pleat(pleat)?)?;
        Some((piece, edge, size))
    })
}

/// The piece of a dart or a pleat, its edge and where its middle is on it (mm), or `None` if it
/// is not in the project.
fn run_place(engine: &Engine, run: Run) -> Option<(&Piece, EdgeLine, f64)> {
    match run {
        Run::Dart(dart) => engine.pieces().find_map(|piece| {
            let shape = piece.dart_shape(piece.dart(dart)?)?;
            Some((piece, shape.edge, shape.size.position))
        }),
        Run::Pleat(pleat) => {
            let (piece, edge, size) = pleat_size(engine, pleat)?;
            Some((piece, edge, size.position))
        }
    }
}

/// The command of a drag of `run` (a dart or a pleat) to the pointer at `at` (mm): its middle at
/// the pointer's place along its edge, less `offset`, snapped to `step` mm (none: 0). `None` if it
/// does not move.
pub(crate) fn drag_command(
    engine: &Engine,
    run: Run,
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
    match run {
        Run::Dart(dart) => {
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
        Run::Pleat(pleat) => {
            let (_, edge, size) = pleat_size(engine, pleat)?;
            let position = snap(edge.along_of(at) - offset);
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

#[wasm_bindgen]
impl PatternCanvas {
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

    /// Starts a drag of a dart or a pleat along its edge with the pointer at (x, y) CSS px (Select
    /// tool). False if it is not in the project. Then `dragTo` gives `setDart` or `setPleat`
    /// commands.
    #[wasm_bindgen(js_name = dragRunStart)]
    pub fn drag_run_start(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Run")] run: JsValue,
        x: f64,
        y: f64,
    ) -> Result<bool, JsError> {
        let run: Run = serde_wasm_bindgen::from_value(run)
            .map_err(|e| JsError::new(&format!("Not a dart or a pleat: {e}")))?;
        let pointer = self.view.to_mm([x, y]);
        let engine = self.engine.borrow();
        let Some((piece, edge, position)) = run_place(&engine, run) else {
            drop(engine);
            self.edit.drag = None;
            return Ok(false);
        };
        // A press on the mirrored half of a folded piece: the pointer's image moves the dart.
        let mirror = piece.image_mirror().filter(|m| m.side(pointer) > 0.0);
        drop(engine);
        let at = crate::pattern_fold::flip(mirror, pointer);
        self.edit.drag = Some(Drag::Run {
            run,
            offset: edge.along_of(at) - position,
            mirror,
        });
        Ok(true)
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
            let at = crate::pattern_fold::flip(press.mirror, at);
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
            let size = press.size().unwrap_or(DartSize {
                position: press.position,
                width,
                length,
                angle,
            });
            Command::AddDart {
                segment: press.segment,
                position: size.position,
                width: size.width,
                length: size.length,
                angle: size.angle,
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
    fn a_drag_moves_a_dart_or_a_pleat_along_its_edge() {
        let engine = engine();
        let piece = engine.pieces().next().unwrap();
        let (dart, pleat) = (piece.darts()[0].id(), piece.pleats()[0].id());
        // The hem runs right to left: 30 mm to the left is 30 mm more along it. Snapped to 5 mm.
        let Some(Command::SetDart {
            position, width, ..
        }) = drag_command(&engine, Run::Dart(dart), p(118.0, 190.0), 0.0, 5.0)
        else {
            panic!("a setDart command")
        };
        assert_eq!(position, 180.0);
        assert!((width - 20.0).abs() < 1e-9);
        // The grab 4 mm right of the pleat's middle: the middle follows 4 mm left of the pointer.
        let Some(Command::SetPleat { position, kind, .. }) =
            drag_command(&engine, Run::Pleat(pleat), p(154.0, 10.0), 4.0, 0.0)
        else {
            panic!("a setPleat command")
        };
        assert!((position - 150.0).abs() < 1e-9);
        assert_eq!(kind, PleatKind::Knife);
        // No move: no command.
        assert_eq!(
            drag_command(&engine, Run::Dart(dart), p(150.0, 150.0), 0.0, 0.0),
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
