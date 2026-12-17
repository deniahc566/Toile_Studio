//! The seam allowance on the 2D canvas (ticket 07): the cutting line of each piece with an
//! allowance, under the outlines, in [`StrokeStyle::Allowance`] (`canvas-outline` at 60 %,
//! `stroke-detail`), dashed 4 3 px on the CPU as the fold line is (`pattern_fold.rs`, with its
//! [`dash_unit`](crate::pattern_fold::dash_unit)). The engine makes the line
//! (`toile_engine::Engine::cutting_line`, kept until the piece changes), so it follows each step
//! of a drag. A piece whose outline crosses itself has no line: the inspector shows the reason
//! (`allowance.error` of the piece snapshot).
//!
//! `engine.cuttingOutline(piece)` gives the line for an export, within 0.01 mm.

use toile_engine::PieceId;
use toile_engine::geometry::{Path, Point, Rect, Segment};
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
  /** Why the piece has no cutting line, or null: the key of a message for the user (ticket 39, "allowance.outlineCrosses"). */
  error: string | null;
}

/** An outline segment with a seam allowance of its own, mm. */
export interface SegmentAllowance {
  segment: PointId;
  width: number;
}
"#;

/// The dashes of the cutting line, CSS px: dash, gap (design system: `dash 4 3`).
pub(crate) const ALLOWANCE_DASHES: [f64; 2] = [4.0, 3.0];

/// The cutting lines of the pieces with a seam allowance, dashed, under the outlines. `unit` is
/// mm per CSS px.
pub(crate) fn draw_allowances(strokes: &mut Strokes, engine: &toile_engine::Engine, unit: f64) {
    for piece in engine.pieces().filter(|piece| piece.has_allowance()) {
        if let Some(Ok(line)) = engine.cutting_line(piece.id()) {
            for dash in dashes(&line, unit) {
                strokes.path(&polyline(&dash), StrokeStyle::Allowance);
            }
        }
    }
}

/// The bounds that Zoom to fit shows for a piece: its cutting line (cached, see
/// `Engine::cutting_line`) if it has one, else its outline (no allowance, or the cutting line
/// has an error).
pub(crate) fn fit_bounds(engine: &toile_engine::Engine, piece: &toile_engine::Piece) -> Rect {
    let outline = piece.full_path().bounds();
    if !piece.has_allowance() {
        return outline;
    }
    let Some(Ok(line)) = engine.cutting_line(piece.id()) else {
        return outline;
    };
    line.iter().fold(outline, |mut bounds, &point| {
        bounds.include(point);
        bounds
    })
}

/// The dashes of a closed polyline: [`ALLOWANCE_DASHES`] with `unit` mm per CSS px, stretched a
/// little so that a whole number of them goes around. Each dash is an open polyline (it can go
/// round a corner). The whole line as one dash if `unit` is not valid.
pub(crate) fn dashes(points: &[Point], unit: f64) -> Vec<Vec<Point>> {
    let n = points.len();
    let mut closed = points.to_vec();
    if let Some(&first) = points.first() {
        closed.push(first);
    }
    let length: f64 = closed.windows(2).map(|w| w[0].distance(w[1])).sum();
    let period = (ALLOWANCE_DASHES[0] + ALLOWANCE_DASHES[1]) * unit;
    if n < 2 || !(length > 0.0 && period > 0.0 && period.is_finite()) {
        return vec![closed];
    }
    // At most 20 000 dashes per line (a large piece at a large zoom).
    let count = (length / period).round().clamp(1.0, 20_000.0);
    let scale = length / (count * period);
    let on = ALLOWANCE_DASHES[0] * unit * scale;
    let period = period * scale;
    let mut out: Vec<Vec<Point>> = Vec::new();
    let mut dash = vec![closed[0]];
    // The distance into the current period.
    let mut phase = 0.0;
    for w in closed.windows(2) {
        let (a, b) = (w[0], w[1]);
        let edge = a.distance(b);
        let mut done = 0.0;
        while done < edge {
            let at = |s: f64| a.lerp(b, (s / edge).min(1.0));
            if phase < on {
                let step = (on - phase).min(edge - done);
                done += step;
                phase += step;
                dash.push(at(done));
                if phase >= on - 1e-12 {
                    out.push(std::mem::take(&mut dash));
                }
            } else {
                let step = (period - phase).min(edge - done);
                done += step;
                phase += step;
                if phase >= period - 1e-12 {
                    phase = 0.0;
                    dash = vec![at(done)];
                }
            }
        }
    }
    if dash.len() >= 2 {
        out.push(dash);
    }
    out
}

/// An open polyline as a path of lines.
fn polyline(points: &[Point]) -> Path {
    Path {
        start: points.first().copied().unwrap_or_default(),
        segments: points
            .iter()
            .skip(1)
            .map(|&to| Segment::Line { to })
            .collect(),
        closed: false,
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    #[test]
    fn a_rectangle_gets_dashes_of_4_and_gaps_of_3_px_all_around() {
        let rectangle = [p(0.0, 0.0), p(73.0, 0.0), p(73.0, 67.0), p(0.0, 67.0)];
        // 1 mm per px: 40 periods of 7 mm around 280 mm.
        let out = dashes(&rectangle, 1.0);
        assert_eq!(out.len(), 40);
        assert_eq!(out[0][0], p(0.0, 0.0));
        let length =
            |dash: &Vec<Point>| -> f64 { dash.windows(2).map(|w| w[0].distance(w[1])).sum() };
        for dash in &out {
            assert!((length(dash) - 4.0).abs() < 1e-9, "{dash:?}");
        }
        // A dash round a corner keeps the corner.
        assert!(
            out.iter()
                .any(|dash| dash.len() == 3 && dash[1] == p(73.0, 0.0))
        );
        // The gap between two dashes is 3 mm.
        assert!((out[0][1].distance(out[1][0]) - 3.0).abs() < 1e-9);
        // Not a valid unit: the whole line.
        assert_eq!(
            dashes(&rectangle, f64::NAN),
            [[rectangle.to_vec(), vec![rectangle[0]]].concat()]
        );
    }

    #[test]
    fn fit_bounds_include_the_cutting_line_else_the_outline() {
        use toile_engine::Command;
        let mut engine = toile_engine::Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        engine
            .apply(Command::AddPiece {
                points: vec![p(0.0, 0.0), p(80.0, 0.0), p(80.0, 60.0), p(0.0, 60.0)],
                name: "Piece".into(),
            })
            .unwrap();
        let piece = engine.pieces().next().unwrap().id();
        let bounds =
            |engine: &toile_engine::Engine| fit_bounds(engine, engine.pieces().next().unwrap());
        let near = |rect: Rect, min: [f64; 2], max: [f64; 2]| {
            assert!(
                (rect.min.x - min[0]).abs() < 0.1 && (rect.min.y - min[1]).abs() < 0.1,
                "{rect:?}"
            );
            assert!(
                (rect.max.x - max[0]).abs() < 0.1 && (rect.max.y - max[1]).abs() < 0.1,
                "{rect:?}"
            );
        };
        engine
            .apply(Command::SetAllowance {
                pieces: vec![piece],
                width: 100.0,
            })
            .unwrap();
        near(bounds(&engine), [-100.0, -100.0], [180.0, 160.0]);
        engine
            .apply(Command::SetAllowance {
                pieces: vec![piece],
                width: 0.0,
            })
            .unwrap();
        near(bounds(&engine), [0.0, 0.0], [80.0, 60.0]);
    }
}
