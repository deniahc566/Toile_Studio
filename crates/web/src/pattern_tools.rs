//! The tool part of `PatternCanvas`: the selection, hit testing and the Draw tool's outline.
//!
//! These are UI state, not commands: the selection and the draft are drawn by the canvas but are
//! not in the project or the undo history. Positions come in CSS px from the top-left corner of
//! the canvas; the canvas converts them to mm with its view, and a hit tolerance in CSS px to mm.
//! Only the finished outline is a command: JavaScript gets it from `draftCommand()` and sends it
//! to `Engine.dispatch` (one undo step).

use toile_engine::PieceId;
use toile_engine::draft::DraftClick;
use toile_render::grid::snap_step;
use wasm_bindgen::prelude::*;

use crate::pattern_canvas::PatternCanvas;
use crate::to_js;

#[wasm_bindgen(typescript_custom_section)]
const TOOL_TYPES: &'static str = r#"
/** The outline that the user draws now with the Draw tool (UI state). */
export interface DraftSnapshot {
  /** The number of placed points. */
  pointCount: number;
  /** True with 3 or more points: Enter or a click on the first point closes the outline. */
  canClose: boolean;
  /** True when the pointer is on the first point: a click there closes the outline. */
  closing: boolean;
  /** True when draftPutBack() can put back a point that draftBack() removed (Redo, ticket 43): no point was added and the project did not change since. */
  canPutBack: boolean;
}

/** What a click with the Draw tool did: added a point, asks to close the outline (send draftCommand()), or nothing. */
export type DraftClick = "added" | "close" | "ignored";
"#;

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct DraftSnapshot {
    point_count: usize,
    can_close: bool,
    closing: bool,
    can_put_back: bool,
}

#[wasm_bindgen]
impl PatternCanvas {
    /// Sets the selected pieces. IDs that are not in the project are kept but draw nothing.
    #[wasm_bindgen(js_name = setSelection)]
    pub fn set_selection(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "PieceId[]")] pieces: JsValue,
    ) -> Result<(), JsError> {
        let mut pieces: Vec<PieceId> = serde_wasm_bindgen::from_value(pieces)
            .map_err(|e| JsError::new(&format!("The selection is not a list of piece IDs: {e}")))?;
        pieces.sort_unstable();
        pieces.dedup();
        if pieces != self.selection {
            self.selection = pieces;
            self.selection_version += 1;
        }
        Ok(())
    }

    /// Turns grid snap on or off for the points that the Draw tool places.
    #[wasm_bindgen(js_name = setSnap)]
    pub fn set_snap(&mut self, on: bool) {
        self.snap = on;
    }

    /// The piece under the pointer at (x, y) CSS px. `tolerance` is in CSS px.
    #[wasm_bindgen(js_name = pieceAt, unchecked_return_type = "PieceId | undefined")]
    pub fn piece_at(&self, x: f64, y: f64, tolerance: f64) -> Option<f64> {
        let at = self.view.to_mm([x, y]);
        let tolerance = tolerance / self.view.scale();
        let engine = self.engine.borrow();
        engine.piece_at(at, tolerance).map(|id| id.0 as f64)
    }

    /// The outline that the user draws now.
    #[wasm_bindgen(unchecked_return_type = "DraftSnapshot")]
    pub fn draft(&self) -> Result<JsValue, JsError> {
        to_js(&DraftSnapshot {
            point_count: self.draft.points().len(),
            can_close: self.draft.can_close(),
            closing: self.draft.closing(),
            can_put_back: self.draft.can_put_back(self.engine.borrow().revision()),
        })
    }

    /// The pointer moved to (x, y) CSS px: moves the rubber band (snapped to the grid, or to the
    /// first point within `tolerance` CSS px).
    #[wasm_bindgen(js_name = draftMove, unchecked_return_type = "DraftSnapshot")]
    pub fn draft_move(&mut self, x: f64, y: f64, tolerance: f64) -> Result<JsValue, JsError> {
        let (at, close, grid) = self.draft_input(x, y, tolerance);
        self.draft.hover(at, close, grid);
        self.overlay_version += 1;
        self.draft()
    }

    /// The pointer left the canvas: hides the rubber band.
    #[wasm_bindgen(js_name = draftLeave)]
    pub fn draft_leave(&mut self) {
        self.draft.leave();
        self.overlay_version += 1;
    }

    /// A click or a tap at (x, y) CSS px with the Draw tool. `tolerance` (CSS px) is the
    /// distance to the first point that closes the outline.
    #[wasm_bindgen(js_name = draftClick, unchecked_return_type = "DraftClick")]
    pub fn draft_click(&mut self, x: f64, y: f64, tolerance: f64) -> String {
        let (at, close, grid) = self.draft_input(x, y, tolerance);
        let result = self.draft.click(at, close, grid);
        self.overlay_version += 1;
        match result {
            DraftClick::Added => "added",
            DraftClick::Close => "close",
            DraftClick::Ignored => "ignored",
        }
        .to_owned()
    }

    /// Removes the last point (Backspace, Remove last point, Undo). False if there was none.
    #[wasm_bindgen(js_name = draftBack)]
    pub fn draft_back(&mut self) -> bool {
        self.overlay_version += 1;
        let revision = self.engine.borrow().revision();
        self.draft.remove_last(revision)
    }

    /// Puts back the last point that `draftBack` removed (Redo, ticket 43). False if a point was
    /// added or the project changed since.
    #[wasm_bindgen(js_name = draftPutBack)]
    pub fn draft_put_back(&mut self) -> bool {
        self.overlay_version += 1;
        let revision = self.engine.borrow().revision();
        self.draft.put_back(revision)
    }

    /// Removes all points (Esc, another tool, or after the piece was added).
    #[wasm_bindgen(js_name = draftClear)]
    pub fn draft_clear(&mut self) {
        self.draft.clear();
        self.overlay_version += 1;
    }

    /// The `addPiece` command for the outline, or null with fewer than 3 points. `name` is the
    /// default name of a new piece without its number, in the language of the user ("Piece").
    #[wasm_bindgen(js_name = draftCommand, unchecked_return_type = "Command | null")]
    pub fn draft_command(&self, name: &str) -> Result<JsValue, JsError> {
        to_js(&self.draft.command(name))
    }
}

impl PatternCanvas {
    /// The pointer in mm, the close distance in mm and the snap step, if snap is on.
    fn draft_input(
        &self,
        x: f64,
        y: f64,
        tolerance_px: f64,
    ) -> (toile_engine::geometry::Point, f64, Option<f64>) {
        let view = &self.view;
        let grid = self.snap.then(|| snap_step(view.scale()));
        (view.to_mm([x, y]), tolerance_px / view.scale(), grid)
    }
}
