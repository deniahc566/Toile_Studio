//! The pattern for the PDF (v2 ticket 09): `engine.patternData(sizes)` gives the pieces to print,
//! in mm, for the app's PDF writer (`app/src/pattern-pdf/`, loaded when the user exports). The
//! engine drafts each live design at each size without changing the project
//! (`toile_engine::Engine::pattern`).

use wasm_bindgen::prelude::*;

use crate::{Engine, message_error, to_js};

#[wasm_bindgen(typescript_custom_section)]
const PATTERN_TYPES: &'static str = r#"
/** The drawing of a piece at one size. Lists of points are [x0, y0, x1, y1, …], mm, x right and y down. */
export interface PatternVariant {
  /** The size of the chart, or null (a piece as it is, or a design drafted for a body). */
  size: string | null;
  /** The stitching line: the outline, closed (the half of a piece on a fold). */
  stitch: number[];
  /** The cutting line (the outline with its seam allowance), or null with no allowance. */
  cutting: number[] | null;
  /** The fold line [x0, y0, x1, y1] of a piece on a fold. */
  fold: [number, number, number, number] | null;
  /** [x, y, nx, ny, length]: the place on the stitching line, the unit normal into the piece, and how far the tick goes out of it (negative: into the piece, a piece with no allowance). */
  notches: [number, number, number, number, number][];
  /** The grainline [x0, y0, x1, y1]. */
  grain: [number, number, number, number];
  /** Lines inside the piece (internal lines with no fold angle, the fold lines of pleats). */
  lines: number[][];
  /** Internal lines with a fold angle: degrees, -180 to 180, positive toward the right side. */
  folds: { points: number[]; angle: number }[];
  /** The edges and lines with an elastic: their points, the ratio and the elastic to cut for one cut piece, mm (both halves of a piece on a fold). Absent: none. */
  elastics?: { points: number[]; ratio: number; length: number }[];
  /** Button (and buttonhole) places: [x, y, diameter], mm. */
  buttons: [number, number, number][];
}

/** A piece to cut, with its drawing at each size. */
export interface PatternPiece {
  /** The template piece's key ("sleeve") for a piece of a design, else null. */
  key: string | null;
  name: string;
  /** The names of all the copies: one name for a single piece, "Left sleeve" and "Right sleeve" for a pair. */
  names: string[];
  /** How many to cut (2 for a pair). */
  cut: number;
  /** The pair is a piece and its mirror image. */
  mirrored: boolean;
  /** Cut on the fold of the fabric: the drawing is half of the piece. */
  onFold: boolean;
  /** One drawing per size, the sizes growing outward; each size of a graded design is anchored at (0, 0) (the fold line or the middle of the grainline, and the top). */
  variants: PatternVariant[];
  /** The interfacing of the piece and of strips along its edges (v2 ticket 27). */
  interfacing: Weight | null;
  strips: { width: number; weight: Weight }[];
}

/** What patternData gives. */
export interface Pattern {
  /** The sizes drawn, as asked; empty: each design at the size it has now. */
  sizes: string[];
  pieces: PatternPiece[];
}
"#;

#[wasm_bindgen]
impl Engine {
    /// The pieces of the open project to print, in mm. `sizes`: the sizes of a size chart to draw
    /// each live design at (`sizeCharts()`), or `null` for the size it has now; pieces that are
    /// not in a live design come once, as they are. It changes nothing in the project, the undo
    /// history or the mannequin. Throws an `Error` (`key` and `values`: the message for the user)
    /// if there is no project, a size is not in the chart, or a piece has no cutting line.
    #[wasm_bindgen(js_name = patternData, unchecked_return_type = "Pattern")]
    pub fn pattern_data(&self, sizes: Option<Vec<String>>) -> Result<JsValue, JsValue> {
        match self.core.borrow().pattern(sizes.as_deref()) {
            Ok(pattern) => to_js(&pattern).map_err(JsValue::from),
            Err(error) => Err(message_error(&error.message())),
        }
    }
}
