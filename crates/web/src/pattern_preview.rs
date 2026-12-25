//! The preview of a pattern change (v2 ticket 29: move a dart, slash and spread, princess
//! seam): the canvas draws what the engine says the pieces would become.

use serde::Serialize;
use toile_engine::geometry::Point;
use toile_engine::{Command, PieceId, Preview};
use toile_render::{StrokeStyle, Strokes};
use wasm_bindgen::prelude::*;

use crate::pattern_canvas::PatternCanvas;
use crate::{message_error, to_js};

/// What a pattern change would do, beside its drawing.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewInfo {
    /// The largest distance that smoothing moves the outline, mm.
    smoothed: f64,
    /// The largest difference of length that a seam gets between its two sides, mm.
    difference: f64,
}

/// A place that a tap on the canvas gives.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pick {
    /// The place on the pattern, mm.
    x: f64,
    y: f64,
    /// The distance along the outline of the piece to the place nearest to it, mm.
    at: f64,
    /// How far the outline is from the pointer, CSS px.
    distance: f64,
}

pub(crate) fn draw_preview(strokes: &mut Strokes, preview: &Preview) {
    for path in &preview.old {
        strokes.path(path, StrokeStyle::PreviewVeil);
    }
    for path in &preview.paths {
        strokes.fill(path, StrokeStyle::PreviewFill);
    }
    for path in &preview.paths {
        strokes.path(path, StrokeStyle::PreviewOutline);
    }
    for line in preview.lines.chunks_exact(2) {
        strokes.line(line[0], line[1], StrokeStyle::PreviewLine);
    }
}

#[wasm_bindgen]
impl PatternCanvas {
    /// Draws what `command` would do (`null`: nothing). Throws the engine's message if it would
    /// refuse the command.
    #[wasm_bindgen(js_name = setPreview, unchecked_return_type = "PreviewInfo | null")]
    pub fn set_preview(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "Command | null")] command: JsValue,
    ) -> Result<JsValue, JsValue> {
        self.overlay_version += 1;
        // The pieces are drawn without their selection under a preview.
        if self.preview.is_some() == command.is_null() {
            self.selection_version += 1;
        }
        self.preview = None;
        if command.is_null() {
            return Ok(JsValue::NULL);
        }
        let command: Command = serde_wasm_bindgen::from_value(command)
            .map_err(|e| JsValue::from(JsError::new(&e.to_string())))?;
        let preview = self
            .engine
            .borrow()
            .preview(&command)
            .map_err(|e| message_error(&e.message()));
        let preview = match preview {
            Ok(preview) => preview,
            Err(error) => {
                // A refused trace still shows what is chosen.
                if let Command::TracePiece { parts, .. } = &command {
                    self.preview = Some(self.engine.borrow().preview_of_parts(parts));
                } else {
                    self.selection_version += 1;
                }
                return Err(error);
            }
        };
        let info = PreviewInfo {
            smoothed: preview.smoothed,
            difference: preview.difference,
        };
        self.preview = Some(preview);
        Ok(to_js(&info)?)
    }

    /// The place on the pattern at (x, y) CSS px, and on the outline of `piece`.
    #[wasm_bindgen(unchecked_return_type = "PickedPlace | null")]
    pub fn pick(&self, piece: f64, x: f64, y: f64) -> Result<JsValue, JsError> {
        let at: Point = self.view.to_mm([x, y]);
        let mm_per_px = self.view.to_mm([x + 1.0, y]).distance(at);
        let pick = self.engine.borrow().piece(PieceId(piece as u64)).map(|p| {
            let along = p.outline_distance(at);
            let near = p.nearest_outline_position(at, 1e-4);
            Pick {
                x: at.x,
                y: at.y,
                at: along,
                distance: near.map_or(f64::INFINITY, |n| n.2) / mm_per_px,
            }
        });
        to_js(&pick)
    }

    /// The edge or inner line at (x, y) CSS px (a part of a trace).
    #[wasm_bindgen(js_name = tracePick, unchecked_return_type = "TracePart | null")]
    pub fn trace_pick(&self, x: f64, y: f64) -> Result<JsValue, JsError> {
        let at: Point = self.view.to_mm([x, y]);
        let mm_per_px = self.view.to_mm([x + 1.0, y]).distance(at);
        to_js(&self.engine.borrow().trace_part_at(at, 16.0 * mm_per_px))
    }

    /// The place `at` mm along the outline of `piece`.
    #[wasm_bindgen(js_name = pointAlong, unchecked_return_type = "Point | null")]
    pub fn point_along(&self, piece: f64, at: f64) -> Result<JsValue, JsError> {
        let engine = self.engine.borrow();
        let piece = engine.piece(PieceId(piece as u64));
        to_js(&piece.map(|p| p.point_along(at)))
    }
}
