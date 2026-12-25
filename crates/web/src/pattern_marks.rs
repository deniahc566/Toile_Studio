//! The marks part of `PatternCanvas` (ticket 08): how internal lines, notches and grainlines are
//! drawn, the Internal line tool's draft, the Notch tool, the Grainline tool's drag, the selected
//! notches, and the drag of a notch along its outline (Select tool).
//!
//! As in `pattern_edit.rs`, all of this is UI state: JavaScript gets commands (`lineCommand`,
//! `notchCommand`, `grainTo`, `dragTo`) and sends them to `Engine.dispatch`. Positions come in CSS
//! px from the top-left corner of the canvas, tolerances in CSS px.

use toile_engine::geometry::{Path, Point};
use toile_engine::line_draft::{LineClick, LineDraft};
use toile_engine::{
    Command, Engine, GrainPlacement, MIN_GRAIN_LENGTH, NOTCH_DEPTH, NotchId, Piece, PieceId,
};
use toile_render::grid::snap_step;
use toile_render::{StrokeStyle, Strokes};
use wasm_bindgen::prelude::*;

use crate::pattern_canvas::PatternCanvas;
use crate::pattern_edit::{Drag, EditState};
use crate::to_js;

#[wasm_bindgen(typescript_custom_section)]
const MARK_TYPES: &'static str = r#"
/** The internal line that the user draws now with the Internal line tool (UI state). */
export interface LineDraftSnapshot {
  /** The number of placed points. */
  pointCount: number;
  /** True with 2 or more points: Enter or a click on the last point finishes the line. */
  canFinish: boolean;
  /** True when the pointer is on the last point: a click there finishes the line. */
  finishing: boolean;
  /** The piece of the line (chosen by the first point), or null. */
  piece: PieceId | null;
  /** True when linePutBack() can put back a point that lineBack() removed (Redo, ticket 43). */
  canPutBack: boolean;
  /** The Cut tool on a piece on the fold: "uneven" if the two halves of the drawn line differ (the half with the first point is cut on both), "corner" if the line meets the fold at a slant. */
  foldNote: "uneven" | "corner" | null;
}

/** What a click with the Internal line tool did: added a point, asks to finish (send lineCommand()), or nothing: the point or the line to it is outside the piece, the first click is not on a piece, or nothing to do. */
export type LineClick = "added" | "finish" | "outside" | "noPiece" | "ignored";
"#;

/// The Grainline tool snaps the angle to this step (degrees) when snap is on.
pub(crate) const GRAIN_SNAP_DEGREES: f64 = 15.0;
/// Half the bar of a notch's T, along the outline, mm.
const NOTCH_BAR: f64 = 2.0;
/// The arrowheads of a grainline: their side (mm, at most this part of the line).
const ARROW_SIZE: f64 = 6.0;
const ARROW_PART: f64 = 0.2;
/// The angle of an arrowhead's sides to its line, degrees ([`arrowhead`]).
const ARROW_ANGLE: f64 = 28.0;
/// Half the weft cross mark: this part of the grainline's length, at most `CROSS_MAX` mm.
const CROSS_PART: f64 = 0.08;
const CROSS_MAX: f64 = 10.0;

/// The tools' state for the marks.
#[derive(Debug, Default)]
pub(crate) struct MarkState {
    /// The internal line that the user draws now.
    pub(crate) line: LineDraft,
    /// The Grainline tool's drag: the piece and where it started, mm.
    grain: Option<(PieceId, Point)>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct LineDraftSnapshot {
    point_count: usize,
    can_finish: bool,
    finishing: bool,
    piece: Option<PieceId>,
    can_put_back: bool,
    fold_note: Option<&'static str>,
}

/// The marks of one piece: its internal lines (the selected segments in the selection color), its
/// notches (a T from the outline into the piece) and its grainline (a double arrow in the warp
/// color, with a short cross mark in the weft color).
pub(crate) fn draw_marks(strokes: &mut Strokes, piece: &Piece, edit: &EditState) {
    // A folded piece (ticket 09): also the mirrored lines and notches, selected with their real one.
    let lines = piece.line_images();
    // A line with a fold angle is drawn dashed (v2 ticket 23, pattern_fold.rs).
    let flat = |id| piece.fold_angle(id) == 0.0;
    for (_, path, _) in lines.iter().filter(|(id, ..)| flat(*id)) {
        strokes.path(path, StrokeStyle::InternalLine);
    }
    for (id, path, _) in &lines {
        let Some(line) = piece.internal_line(*id) else {
            continue;
        };
        for ((from, segment), start) in path.segments_from().zip(line.points()) {
            if edit.has_segment(*start) {
                let part = Path {
                    start: from,
                    segments: vec![segment],
                    closed: false,
                };
                strokes.path(&part, StrokeStyle::Selection);
            }
        }
    }
    for (notch, on, inward, _) in piece.notch_images() {
        let style = if edit.has_notch(notch) {
            StrokeStyle::Selection
        } else {
            StrokeStyle::Notch
        };
        let along = Point::new(-inward.y, inward.x);
        strokes.line(on, offset(on, inward, NOTCH_DEPTH), style);
        strokes.line(
            offset(on, along, -NOTCH_BAR),
            offset(on, along, NOTCH_BAR),
            style,
        );
    }
    let placement = piece.grainline_placement();
    let warp = piece.grainline().warp();
    let weft = piece.grainline().weft();
    let center = placement.center;
    let half = 0.5 * placement.length;
    let (a, b) = (offset(center, warp, -half), offset(center, warp, half));
    strokes.line(a, b, StrokeStyle::Grainline);
    let size = ARROW_SIZE.min(ARROW_PART * placement.length);
    for (tip, back) in [(a, warp), (b, Point::new(-warp.x, -warp.y))] {
        arrowhead(strokes, tip, back, size, StrokeStyle::Grainline);
    }
    let cross = (CROSS_PART * placement.length).min(CROSS_MAX);
    strokes.line(
        offset(center, weft, -cross),
        offset(center, weft, cross),
        StrokeStyle::GrainWeft,
    );
}

/// The internal line that the user draws now: the placed lines, the line to the pointer, and a
/// handle on each point and at the pointer. The last point gets a large handle when a click there
/// finishes the line.
pub(crate) fn draw_line_draft(strokes: &mut Strokes, draft: &LineDraft, engine: &Engine) {
    // The Cut tool on a piece on the fold: the line as drawn is a sketch; what will be cut is on
    // both halves.
    let folded = draft.folded_cut(engine);
    let style = if let Some((cut, image)) = &folded {
        for line in [&cut.points, image] {
            for pair in line.windows(2) {
                strokes.line(pair[0], pair[1], StrokeStyle::InternalLine);
            }
        }
        StrokeStyle::Draft
    } else {
        StrokeStyle::InternalLine
    };
    if let Some(path) = draft.path() {
        strokes.path(&path, style);
    }
    if let Some((from, to)) = draft.rubber_band()
        && from != to
    {
        strokes.line(from, to, StrokeStyle::Draft);
    }
    let last = draft.points().len().saturating_sub(1);
    for (index, &point) in draft.points().iter().enumerate() {
        strokes.handle(point, index == last && draft.finishing());
    }
    if let Some(cursor) = draft.cursor()
        && !draft.finishing()
        && draft.points().last() != Some(&cursor)
    {
        strokes.handle(cursor, false);
    }
}

/// `from` + `k` × `direction`.
fn offset(from: Point, direction: Point, k: f64) -> Point {
    Point::new(from.x + direction.x * k, from.y + direction.y * k)
}

/// An arrowhead at `tip` of a line that goes back from it along the unit vector `back`: two sides
/// of `size` mm (the grainline's, a pleat's direction mark).
pub(crate) fn arrowhead(
    strokes: &mut Strokes,
    tip: Point,
    back: Point,
    size: f64,
    style: StrokeStyle,
) {
    for turn in [ARROW_ANGLE, -ARROW_ANGLE] {
        strokes.line(tip, offset(tip, rotate(back, turn), size), style);
    }
}

/// `v` turned by `degrees` (clockwise on the screen).
fn rotate(v: Point, degrees: f64) -> Point {
    let (sin, cos) = degrees.to_radians().sin_cos();
    Point::new(v.x * cos - v.y * sin, v.x * sin + v.y * cos)
}

/// The grainline from `start` to `end` (mm): its angle (snapped to `GRAIN_SNAP_DEGREES` with
/// `snap`) and its placement. `None` if it is too short.
pub(crate) fn grainline_between(
    start: Point,
    end: Point,
    snap: bool,
) -> Option<(f64, GrainPlacement)> {
    let d = Point::new(end.x - start.x, end.y - start.y);
    let length = d.x.hypot(d.y);
    if length.is_nan() || length < MIN_GRAIN_LENGTH {
        return None;
    }
    // warp = (-sin a, cos a), so a = atan2(-dx, dy).
    let mut angle = (-d.x).atan2(d.y).to_degrees();
    if snap {
        angle = (angle / GRAIN_SNAP_DEGREES).round() * GRAIN_SNAP_DEGREES;
    }
    let angle = toile_engine::normalize_angle(angle)?;
    let (sin, cos) = angle.to_radians().sin_cos();
    let warp = Point::new(-sin, cos);
    let sign = if warp.x * d.x + warp.y * d.y >= 0.0 {
        1.0
    } else {
        -1.0
    };
    let center = offset(start, warp, 0.5 * length * sign);
    Some((angle, GrainPlacement { center, length }))
}

/// The command that moves `notch` to the place on its outline nearest to `at` (mm), or `None` if
/// it does not move. `flatten` is the flattening tolerance, mm.
pub(crate) fn notch_drag_command(
    engine: &Engine,
    notch: NotchId,
    at: Point,
    flatten: f64,
) -> Option<Command> {
    let (piece, current) = engine
        .pieces()
        .find_map(|p| p.notch(notch).map(|n| (p, n)))?;
    let (segment, fraction, _) = piece.nearest_outline_position(at, flatten)?;
    (segment != current.segment() || fraction != current.fraction()).then_some(Command::MoveNotch {
        notch,
        segment,
        fraction,
    })
}

#[wasm_bindgen]
impl PatternCanvas {
    /// The internal line that the user draws now.
    #[wasm_bindgen(js_name = lineDraft, unchecked_return_type = "LineDraftSnapshot")]
    pub fn line_draft(&self) -> Result<JsValue, JsError> {
        let line = &self.marks.line;
        let folded = line.folded_cut(&self.engine.borrow());
        to_js(&LineDraftSnapshot {
            point_count: line.points().len(),
            can_finish: line.can_finish(),
            finishing: line.finishing(),
            piece: line.piece(),
            can_put_back: line.can_put_back(self.engine.borrow().revision()),
            fold_note: folded.and_then(|(cut, _)| match (cut.uneven, cut.corner) {
                (true, _) => Some("uneven"),
                (false, true) => Some("corner"),
                (false, false) => None,
            }),
        })
    }

    /// The pointer moved to (x, y) CSS px with the Internal line tool: moves the line to the
    /// pointer (on an outline point or the outline within `tolerance` CSS px, else on the grid
    /// when snap is on).
    #[wasm_bindgen(js_name = lineMove, unchecked_return_type = "LineDraftSnapshot")]
    pub fn line_move(
        &mut self,
        x: f64,
        y: f64,
        tolerance: f64,
        cut: bool,
    ) -> Result<JsValue, JsError> {
        let (at, tolerance, grid) = self.mark_input(x, y, tolerance);
        self.marks.line.set_cut(cut);
        self.marks
            .line
            .hover(&self.engine.borrow(), at, tolerance, grid);
        self.overlay_version += 1;
        self.line_draft()
    }

    /// The pointer left the canvas: hides the line to the pointer.
    #[wasm_bindgen(js_name = lineLeave)]
    pub fn line_leave(&mut self) {
        self.marks.line.leave();
        self.overlay_version += 1;
    }

    /// A click or a tap at (x, y) CSS px with the Internal line tool.
    #[wasm_bindgen(js_name = lineClick, unchecked_return_type = "LineClick")]
    pub fn line_click(&mut self, x: f64, y: f64, tolerance: f64, cut: bool) -> String {
        let (at, tolerance, grid) = self.mark_input(x, y, tolerance);
        self.marks.line.set_cut(cut);
        let result = self
            .marks
            .line
            .click(&self.engine.borrow(), at, tolerance, grid);
        self.overlay_version += 1;
        match result {
            LineClick::Added => "added",
            LineClick::Finish => "finish",
            LineClick::Outside => "outside",
            LineClick::NoPiece => "noPiece",
            LineClick::Ignored => "ignored",
        }
        .to_owned()
    }

    /// Removes the last point of the internal line (Backspace, Remove last point, Undo). False if
    /// there was none.
    #[wasm_bindgen(js_name = lineBack)]
    pub fn line_back(&mut self) -> bool {
        self.overlay_version += 1;
        let revision = self.engine.borrow().revision();
        self.marks.line.remove_last(revision)
    }

    /// Puts back the last point that `lineBack` removed (Redo, ticket 43). False if a point was
    /// added or the project changed since.
    #[wasm_bindgen(js_name = linePutBack)]
    pub fn line_put_back(&mut self) -> bool {
        self.overlay_version += 1;
        let revision = self.engine.borrow().revision();
        self.marks.line.put_back(revision)
    }

    /// Removes all points of the internal line (Esc, another tool, or after the line was added).
    #[wasm_bindgen(js_name = lineClear)]
    pub fn line_clear(&mut self) {
        self.marks.line.clear();
        self.overlay_version += 1;
    }

    /// The `addInternalLine` command, or null with fewer than 2 points.
    #[wasm_bindgen(js_name = lineCommand, unchecked_return_type = "Command | null")]
    pub fn line_command(&self) -> Result<JsValue, JsError> {
        to_js(&self.marks.line.command())
    }

    /// The `addNotch` command for a click at (x, y) CSS px: at the nearest place on an outline
    /// within `tolerance` CSS px, or null.
    #[wasm_bindgen(js_name = notchCommand, unchecked_return_type = "Command | null")]
    pub fn notch_command(&self, x: f64, y: f64, tolerance: f64) -> Result<JsValue, JsError> {
        let (at, tolerance, _) = self.mark_input(x, y, tolerance);
        let command = self
            .engine
            .borrow()
            .outline_at(at, tolerance)
            .map(|hit| Command::AddNotch {
                segment: hit.segment,
                fraction: hit.fraction,
            });
        to_js(&command)
    }

    /// Starts the Grainline tool's drag at (x, y) CSS px, on the piece there (within `tolerance`
    /// CSS px). Returns the piece, or undefined if there is none.
    #[wasm_bindgen(js_name = grainStart, unchecked_return_type = "PieceId | undefined")]
    pub fn grain_start(&mut self, x: f64, y: f64, tolerance: f64) -> Option<f64> {
        let (at, tolerance, _) = self.mark_input(x, y, tolerance);
        let piece = self.engine.borrow().piece_at(at, tolerance);
        self.marks.grain = piece.map(|piece| (piece, at));
        piece.map(|id| id.0 as f64)
    }

    /// The `setGrainline` command for the drag from its start to (x, y) CSS px: the grainline goes
    /// from the start to the pointer (its angle snaps to 15° steps when snap is on). Null if the
    /// line is too short or nothing changes.
    #[wasm_bindgen(js_name = grainTo, unchecked_return_type = "Command | null")]
    pub fn grain_to(&self, x: f64, y: f64) -> Result<JsValue, JsError> {
        let at = self.view.to_mm([x, y]);
        let engine = self.engine.borrow();
        let command = self.marks.grain.and_then(|(piece, start)| {
            let (angle, placement) = grainline_between(start, at, self.snap)?;
            let current = engine.piece(piece)?.grainline();
            let unchanged = current.angle() == angle && current.placement() == Some(placement);
            (!unchanged).then_some(Command::SetGrainline {
                piece,
                angle,
                placement: Some(placement),
            })
        });
        to_js(&command)
    }

    /// Ends the Grainline tool's drag.
    #[wasm_bindgen(js_name = grainEnd)]
    pub fn grain_end(&mut self) {
        self.marks.grain = None;
    }

    /// Sets the selected notches. UI state.
    #[wasm_bindgen(js_name = setNotchSelection)]
    pub fn set_notch_selection(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "NotchId[]")] notches: JsValue,
    ) -> Result<(), JsError> {
        let mut notches: Vec<NotchId> = serde_wasm_bindgen::from_value(notches)
            .map_err(|e| JsError::new(&format!("Not a list of notch IDs: {e}")))?;
        notches.sort_unstable();
        notches.dedup();
        if self.edit.set_notches(notches) {
            self.selection_version += 1;
        }
        Ok(())
    }

    /// Starts a drag of a notch along its outline (Select tool). False if the notch is not in the
    /// project. Then `dragTo` gives `moveNotch` commands.
    #[wasm_bindgen(js_name = dragNotchStart)]
    pub fn drag_notch_start(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "NotchId")] notch: f64,
    ) -> bool {
        let notch = NotchId(notch as u64);
        let found = self
            .engine
            .borrow()
            .pieces()
            .any(|p| p.notch(notch).is_some());
        self.edit.drag = found.then_some(Drag::Notch { notch });
        found
    }
}

impl PatternCanvas {
    /// The pointer in mm, the tolerance in mm and the snap step, if snap is on.
    fn mark_input(&self, x: f64, y: f64, tolerance_px: f64) -> (Point, f64, Option<f64>) {
        let view = &self.view;
        let grid = self.snap.then(|| snap_step(view.scale()));
        (view.to_mm([x, y]), tolerance_px / view.scale(), grid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    #[test]
    fn a_drag_gives_the_grainline_from_its_start_to_the_pointer() {
        // Down: vertical, 0°.
        let (angle, placement) = grainline_between(p(10.0, 10.0), p(10.0, 70.0), false).unwrap();
        assert_eq!(angle, 0.0);
        assert_eq!(placement.center, p(10.0, 40.0));
        assert_eq!(placement.length, 60.0);
        // Up gives the same grainline.
        let (angle, placement) = grainline_between(p(10.0, 70.0), p(10.0, 10.0), false).unwrap();
        assert_eq!(angle, 0.0);
        assert!((placement.center.y - 40.0).abs() < 1e-9);
        // "/" (up to the right) is 45°; snap makes 43° 45°.
        let (angle, _) = grainline_between(p(0.0, 0.0), p(40.0, -40.0), false).unwrap();
        assert!((angle - 45.0).abs() < 1e-9);
        let end = p(
            -(43f64.to_radians().sin()) * 50.0,
            43f64.to_radians().cos() * 50.0,
        );
        let (angle, placement) = grainline_between(p(0.0, 0.0), end, true).unwrap();
        assert!((angle - 45.0).abs() < 1e-9);
        assert!((placement.length - 50.0).abs() < 1e-9);
        // Horizontal is 90°.
        let (angle, _) = grainline_between(p(0.0, 0.0), p(-30.0, 0.0), false).unwrap();
        assert_eq!(angle, 90.0);
        assert!(grainline_between(p(0.0, 0.0), p(0.5, 0.0), false).is_none());
        assert!(grainline_between(p(0.0, 0.0), p(f64::NAN, 0.0), false).is_none());
    }

    #[test]
    fn a_notch_drag_follows_the_outline() {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        engine
            .apply(Command::AddPiece {
                points: vec![p(0.0, 0.0), p(100.0, 0.0), p(100.0, 100.0)],
                name: "Piece".into(),
            })
            .unwrap();
        let piece = engine.pieces().next().unwrap();
        let start = piece.outline()[0].start;
        engine
            .apply(Command::AddNotch {
                segment: start,
                fraction: 0.5,
            })
            .unwrap();
        let notch = engine.pieces().next().unwrap().notches()[0].id();
        assert_eq!(
            notch_drag_command(&engine, notch, p(30.0, -5.0), 0.01),
            Some(Command::MoveNotch {
                notch,
                segment: start,
                fraction: 0.3
            })
        );
        assert_eq!(notch_drag_command(&engine, notch, p(50.0, 3.0), 0.01), None);
        assert_eq!(
            notch_drag_command(&engine, NotchId(99), p(50.0, 0.0), 0.01),
            None
        );
    }
}
