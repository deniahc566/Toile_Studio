//! "How it is drafted" (v2 ticket 14) for JavaScript: `engine.drafting(design)` gives the drafting
//! steps of a live design (`toile_engine::Drafting`), and `patternCanvas.setHighlight` marks the
//! points and lines of one step on the pattern. The highlight is not a selection: while it is on,
//! the canvas draws it in place of the selection (which it keeps), and nothing goes to the engine.

use serde::Deserialize;
use toile_engine::{DesignId, Engine as Core, PointId};
use toile_render::{StrokeStyle, Strokes};
use wasm_bindgen::prelude::*;

use crate::pattern_canvas::PatternCanvas;
use crate::{Engine, to_js};

#[wasm_bindgen(typescript_custom_section)]
const DRAFTING_TYPES: &'static str = r#"
/** A formula of a drafting step as the template writes it, with its value (cm; degrees for the start and end of a curve). */
export interface DraftingFormula {
  part: "value" | "x" | "y" | "default" | "start" | "end" | "startLength" | "endLength";
  text: string;
  value: number;
}

/** Where a formula comes from: a key of the drafting's sources, or assumed (no source could be read). */
export type DraftingSourceRef = { type: "assumed"; note?: string } | { type: "source"; key: string; note?: string };

/** A source as the template file gives it. */
export interface DraftingSource {
  title: string;
  by?: string;
  url?: string;
  /** How the source was read. */
  reached?: string;
}

/** One step of "How it is drafted" (v2 ticket 14). */
export interface DraftingStep {
  /** Unique in the design, the same after a change of the size or an option. */
  id: string;
  kind: "measurement" | "option" | "value" | "point" | "edge" | "curve";
  /** The name of the measurement, option, value or point; an edge's name; a curve's first point. */
  name: string;
  /** An edge's or a curve's piece (its template key). */
  piece?: string;
  /** A curve's second point. */
  to?: string;
  formulas: DraftingFormula[];
  /** cm, a choice, or a point (cm); none for a curve. */
  value?: number | string | { x: number; y: number };
  /** For an option that is a share. */
  unit?: "%";
  /** The choice that picked the formula from a table. */
  chosen?: { option: string; choice: string };
  source?: DraftingSourceRef;
  /** An option that the user set. */
  set: boolean;
  /** The points to highlight on the pattern. */
  points: PointId[];
  /** The segments to highlight, by their start points. */
  segments: PointId[];
}

/** The drafting steps of a design, in the order of their dependencies, the curves last. */
export interface Drafting {
  steps: DraftingStep[];
  sources: Record<string, DraftingSource>;
}
"#;

#[wasm_bindgen]
impl Engine {
    /// The drafting steps of a design (`toile_engine::Engine::drafting`), or null: a detached
    /// design has none. Changes nothing.
    #[wasm_bindgen(unchecked_return_type = "Drafting | null")]
    pub fn drafting(&self, design: f64) -> Result<JsValue, JsError> {
        to_js(&self.core.borrow().drafting(DesignId(design as u64)))
    }
}

/// The points and lines of a drafting step, for the canvas to mark.
#[derive(Debug, Default, PartialEq, Deserialize)]
pub(crate) struct Highlight {
    points: Vec<PointId>,
    /// The start points of the segments.
    segments: Vec<PointId>,
}

impl Highlight {
    /// Draws the marked segments and, over them, the marked points (the half of a folded piece
    /// that the template draws).
    pub(crate) fn draw(&self, strokes: &mut Strokes, engine: &Core) {
        for piece in engine.pieces() {
            for (start, from, segment, _) in piece.segment_images() {
                if self.segments.contains(&start)
                    && piece.outline().iter().any(|s| s.start == start)
                {
                    let path = toile_engine::geometry::Path {
                        start: from,
                        segments: vec![segment],
                        closed: false,
                    };
                    strokes.path(&path, StrokeStyle::HighlightLine);
                }
            }
        }
        for piece in engine.pieces() {
            for (id, at, _) in piece.point_images() {
                if self.points.contains(&id) && piece.outline().iter().any(|s| s.start == id) {
                    strokes.highlight_point(at);
                }
            }
        }
    }
}

#[wasm_bindgen]
impl PatternCanvas {
    /// Marks these points and segments (`{ points, segments }`) in place of the selection, or
    /// goes back to the selection (null). UI state, not a command.
    #[wasm_bindgen(js_name = setHighlight)]
    pub fn set_highlight(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "{ points: PointId[]; segments: PointId[] } | null")]
        highlight: JsValue,
    ) -> Result<(), JsError> {
        let highlight: Option<Highlight> = serde_wasm_bindgen::from_value(highlight)
            .map_err(|e| JsError::new(&format!("Not a highlight: {e}")))?;
        if highlight != self.highlight {
            self.highlight = highlight;
            self.selection_version += 1;
        }
        Ok(())
    }
}
