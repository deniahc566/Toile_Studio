//! The seam allowance on the 2D canvas (ticket 07): the cutting line of each piece with an
//! allowance, under the outlines, in [`StrokeStyle::Allowance`] (`canvas-outline` at 60 %,
//! `stroke-detail`; solid, see the style). The engine makes the line
//! (`toile_engine::Engine::cutting_line`, kept until the piece changes), so it follows each step
//! of a drag. A piece whose outline crosses itself has no line: the inspector shows the reason
//! (`allowance.error` of the piece snapshot).
//!
//! `engine.cuttingOutline(piece)` gives the line for an export, within 0.01 mm.

use toile_engine::PieceId;
use toile_engine::geometry::{Path, Point, Segment};
use toile_render::{StrokeStyle, Strokes};
use wasm_bindgen::prelude::*;

use crate::{Engine, to_js};

#[wasm_bindgen(typescript_custom_section)]
const ALLOWANCE_TYPES: &'static str = r#"
/** The seam allowance of a piece (ticket 07), saved in the file. */
export interface AllowanceSnapshot {
  /** The width of the piece, mm (0 to 100; 0: no allowance). */
  width: number;
  /** The outline segments with a width of their own (by their start point), in the order of their IDs. */
  segments: SegmentAllowance[];
  /** Why the piece has no cutting line (for the user), or null. */
  error: string | null;
}

/** An outline segment with a seam allowance of its own, mm. */
export interface SegmentAllowance {
  segment: PointId;
  width: number;
}
"#;

/// The cutting lines of the pieces with a seam allowance, under the outlines.
pub(crate) fn draw_allowances(strokes: &mut Strokes, engine: &toile_engine::Engine) {
    for piece in engine.pieces().filter(|piece| piece.has_allowance()) {
        if let Some(Ok(line)) = engine.cutting_line(piece.id()) {
            strokes.path(&closed_polyline(&line), StrokeStyle::Allowance);
        }
    }
}

/// A closed polyline as a path of lines.
fn closed_polyline(points: &[Point]) -> Path {
    let start = points.first().copied().unwrap_or_default();
    let segments = points
        .iter()
        .skip(1)
        .map(|&to| Segment::Line { to })
        .collect();
    Path::closed(start, segments)
}

#[wasm_bindgen]
impl Engine {
    /// The cutting line of a piece (its outline offset by the seam allowance) as a closed
    /// polyline in mm, within 0.01 mm of the true offset, for an export; with no allowance, the
    /// outline. `null` if the piece is not in the project. Throws an `Error` if the piece has no
    /// cutting line (the outline crosses itself): its message is for the user.
    #[wasm_bindgen(js_name = cuttingOutline, unchecked_return_type = "Point[] | null")]
    pub fn cutting_outline(&self, piece: f64) -> Result<JsValue, JsError> {
        match self.core.borrow().cutting_outline(PieceId(piece as u64)) {
            None => Ok(JsValue::NULL),
            Some(Ok(points)) => to_js(&points),
            Some(Err(error)) => Err(JsError::new(&error.to_string())),
        }
    }
}
