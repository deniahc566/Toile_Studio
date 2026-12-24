//! The fold line part of `PatternCanvas` (ticket 09): the dashed fold line of each folded piece,
//! and the mirror of a drag that starts on the mirrored half. And the internal lines with a fold
//! angle (v2 ticket 23): dashed, with a tag that says the angle and the side.
//!
//! The rest of the canvas draws and hit-tests the full shape of a folded piece through the
//! engine (`Piece::full_path`, `point_images`, `segment_images`, `line_images`,
//! `notch_images`): the mirrored half is drawn like the real one, and a click on it gives the
//! real IDs. A drag that starts on a mirrored point or curve handle moves the real one so that
//! its image follows the pointer.

use serde::Serialize;
use toile_engine::geometry::{Path, Point};
use toile_engine::{Engine, InternalLineId, Mirror, PieceId, PointId};
use toile_render::strokes::flatten_tolerance;
use toile_render::{StrokeStyle, Strokes, View};
use wasm_bindgen::prelude::*;

use crate::pattern_canvas::PatternCanvas;
use crate::to_js;

#[wasm_bindgen(typescript_custom_section)]
const FOLD_TYPES: &'static str = r#"
/** The tag of an internal line with a fold angle: near the middle of the line (or of its image on a folded piece), CSS px from the top-left corner of the canvas. */
export interface FoldTag {
  piece: PieceId;
  line: InternalLineId;
  mirrored: boolean;
  x: number;
  y: number;
  /** Degrees, not 0 (see setFoldAngle). */
  angle: number;
}
"#;

/// The dashes of a fold line toward the right side of the cloth, CSS px: dash, gap.
const RIGHT_DASHES: [f64; 2] = [6.0, 3.0];
/// Toward the wrong side: dash, gap, dot, gap, dot, gap. The mirror line ([`FOLD_DASHES`]) has
/// one dot. The pattern PDF draws both sides with these numbers in mm.
const WRONG_DASHES: [f64; 6] = [6.0, 2.0, 1.0, 2.0, 1.0, 2.0];
/// The most dashes of one fold line (a long line at a large zoom).
const MAX_DASHES: usize = 4096;
/// Where along its line a fold's tag is: not at the middle, where the length label of a selected
/// segment is.
const TAG_AT: f64 = 0.25;
/// The flattening tolerance of a curved fold line, mm.
const FLATTEN: f64 = 0.05;

/// The dashes of the fold line, CSS px: dash, gap, dot, gap (design system: `dash 8 3 2 3`).
pub(crate) const FOLD_DASHES: [f64; 4] = [8.0, 3.0, 2.0, 3.0];

/// The length of one CSS px in mm for the dashes. The pattern layer is made again only when the
/// zoom changes by a factor of two (its flattening bucket), so the dashes use the middle of the
/// bucket: they are within a factor of 1.41 of their size on the screen.
pub(crate) fn dash_unit(view: &View) -> f64 {
    let device = view.device_scale();
    let (_, key) = flatten_tolerance(device[0].max(device[1]));
    let ratio = view.pixel_ratio();
    let device_px_per_mm = 2f64.powf(f64::from(key) - 0.5);
    ratio[0].max(ratio[1]) / device_px_per_mm
}

/// The fold line of each folded piece: dashed in `canvas-internal`. `unit` is mm per CSS px
/// ([`dash_unit`]).
pub(crate) fn draw_fold_lines(strokes: &mut Strokes, engine: &Engine, unit: f64) {
    for piece in engine.pieces() {
        if let (Some(_), Some((from, to))) = (piece.mirror(), piece.fold_line()) {
            for (a, b) in dashes(from, to, unit) {
                strokes.line(a, b, StrokeStyle::FoldLine);
            }
        }
    }
}

/// Each internal line with a fold angle, and its image: dashed in `canvas-internal`, with two
/// dots between the dashes when it folds toward the wrong side. `unit` is mm per CSS px ([`dash_unit`]).
pub(crate) fn draw_fold_angles(strokes: &mut Strokes, engine: &Engine, unit: f64) {
    for piece in engine.pieces() {
        for (id, path, _) in piece.line_images() {
            let angle = piece.fold_angle(id);
            if angle == 0.0 {
                continue;
            }
            let pattern: &[f64] = if angle > 0.0 {
                &RIGHT_DASHES
            } else {
                &WRONG_DASHES
            };
            for dash in dashes_along(&path, pattern, unit) {
                for pair in dash.windows(2) {
                    strokes.line(pair[0], pair[1], StrokeStyle::InternalLine);
                }
            }
        }
    }
}

/// The dashes along an open path: `pattern` (dash, gap, …) in CSS px with `unit` mm per CSS px.
/// Each dash is a polyline (it can go round a corner). The whole path as one dash if `unit` is
/// not valid.
fn dashes_along(path: &Path, pattern: &[f64], unit: f64) -> Vec<Vec<Point>> {
    let mut points = Vec::new();
    path.flatten(FLATTEN, |p| points.push(p));
    let period: f64 = pattern.iter().sum::<f64>() * unit;
    if !(period > 0.0 && period.is_finite()) {
        return vec![points];
    }
    let mut out = Vec::new();
    // The part of the pattern, how much of it is left, and the dash that is on.
    let (mut part, mut left) = (0, pattern[0] * unit);
    let mut dash: Vec<Point> = points.first().copied().into_iter().collect();
    for w in points.windows(2) {
        let (a, b) = (w[0], w[1]);
        let edge = a.distance(b);
        let mut done = 0.0;
        while edge - done > left && out.len() < MAX_DASHES {
            done += left;
            let at = a.lerp(b, done / edge);
            if part % 2 == 0 {
                dash.push(at);
                out.push(std::mem::take(&mut dash));
            }
            part = (part + 1) % pattern.len();
            left = pattern[part] * unit;
            if part % 2 == 0 {
                dash.push(at);
            }
        }
        left -= edge - done;
        if part % 2 == 0 {
            dash.push(b);
        }
    }
    if dash.len() > 1 {
        out.push(dash);
    }
    out
}

/// The point `share` of the way along an open path (by length).
fn along(path: &Path, share: f64) -> Point {
    let mut left = share * path.length();
    for (from, segment) in path.segments_from() {
        let length = segment.length(from);
        if left <= length {
            return segment.point_at(from, segment.t_at_length(from, left));
        }
        left -= length;
    }
    path.start
}

#[derive(Debug, Serialize)]
struct FoldTag {
    piece: PieceId,
    line: InternalLineId,
    mirrored: bool,
    x: f64,
    y: f64,
    angle: f64,
}

#[wasm_bindgen]
impl PatternCanvas {
    /// The tags of the internal lines with a fold angle.
    #[wasm_bindgen(js_name = foldTags, unchecked_return_type = "FoldTag[]")]
    pub fn fold_tags(&self) -> Result<JsValue, JsError> {
        let engine = self.engine.borrow();
        let mut tags = Vec::new();
        for piece in engine.pieces() {
            for (line, path, mirrored) in piece.line_images() {
                let angle = piece.fold_angle(line);
                if angle == 0.0 {
                    continue;
                }
                let [x, y] = self.view.to_css(along(&path, TAG_AT));
                tags.push(FoldTag {
                    piece: piece.id(),
                    line,
                    mirrored,
                    x,
                    y,
                    angle,
                });
            }
        }
        to_js(&tags)
    }
}

/// The dashes of a straight line from `from` to `to`, [`FOLD_DASHES`] with `unit` mm per CSS
/// px. The pattern starts at both ends with a dash, so the line looks the same from either end.
pub(crate) fn dashes(from: Point, to: Point, unit: f64) -> Vec<(Point, Point)> {
    let length = from.distance(to);
    let period: f64 = FOLD_DASHES.iter().sum::<f64>() * unit;
    if length.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater)
        || period.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater)
        || !period.is_finite()
    {
        return Vec::new();
    }
    // Whole periods, plus one last dash: stretch them a little to end on a dash.
    let count = ((length - FOLD_DASHES[0] * unit) / period).round().max(0.0);
    let scale = length / (count * period + FOLD_DASHES[0] * unit);
    let at = |s: f64| {
        let t = (s / length).clamp(0.0, 1.0);
        Point::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t)
    };
    let mut out = Vec::new();
    let mut s = 0.0;
    // At most a few thousand dashes (a long fold at a large zoom).
    for _ in 0..4096 {
        let mut on = true;
        for part in FOLD_DASHES {
            let next = s + part * unit * scale;
            if on {
                out.push((at(s), at(next.min(length))));
            }
            s = next;
            on = !on;
            if s >= length - 1e-9 {
                return out;
            }
        }
    }
    out
}

/// The fold angle, degrees, beyond which a fold lays its layers flat on each other
/// ([`toile_sim::fold::FLAT`]): the inspector's hint about such a fold.
#[wasm_bindgen(js_name = flatFoldDegrees)]
pub fn flat_fold_degrees() -> f64 {
    toile_sim::fold::FLAT.to_degrees()
}

/// The mirror for a drag of `points` that `grab` follows, with the pointer at `pointer` (mm): the
/// fold mirror of `grab`'s piece when the pointer is nearer the mirrored `grab`; else `None` (a
/// normal drag). Also `None` when both fold ends move: the fold line then moves with the points,
/// and the images move as the points do.
pub(crate) fn drag_mirror(
    engine: &Engine,
    points: &[PointId],
    grab: PointId,
    pointer: Point,
) -> Option<Mirror> {
    let piece = engine.pieces().find(|p| p.point(grab).is_some())?;
    let (mirror, (a, b)) = (piece.mirror()?, piece.fold_ends()?);
    if grab == a || grab == b || (points.contains(&a) && points.contains(&b)) {
        return None;
    }
    nearer_image(mirror, piece.point(grab)?, pointer)
}

/// The mirror for a drag of a curve handle at `position` (mm) of the segment `segment`: the
/// piece's fold mirror when the pointer is nearer the mirrored handle.
pub(crate) fn handle_mirror(
    engine: &Engine,
    segment: PointId,
    position: Point,
    pointer: Point,
) -> Option<Mirror> {
    let piece = engine.pieces().find(|p| p.segment(segment).is_some())?;
    nearer_image(piece.mirror()?, position, pointer)
}

fn nearer_image(mirror: Mirror, real: Point, pointer: Point) -> Option<Mirror> {
    (pointer.distance(mirror.point(real)) < pointer.distance(real)).then_some(mirror)
}

/// `p` through `mirror`, or `p` without one.
pub(crate) fn flip(mirror: Option<Mirror>, p: Point) -> Point {
    mirror.map_or(p, |m| m.point(p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use toile_engine::Command;
    use toile_engine::geometry::Segment;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    #[test]
    fn dashes_start_and_end_with_a_dash() {
        let unit = 0.5;
        let out = dashes(p(0.0, 0.0), p(0.0, 100.0), unit);
        assert!(out.len() > 10);
        assert_eq!(out[0].0, p(0.0, 0.0));
        assert!((out.last().unwrap().1.y - 100.0).abs() < 1e-9);
        // Long and short dashes in turn, about 4 and 1 mm.
        let lengths: Vec<f64> = out.iter().map(|(a, b)| a.distance(*b)).collect();
        assert!((lengths[0] - 4.0).abs() < 0.5, "{lengths:?}");
        assert!((lengths[1] - 1.0).abs() < 0.2, "{lengths:?}");
        assert!(lengths[0] > 3.0 * lengths[1]);
        // Each dash is on the line and they do not overlap.
        for pair in out.windows(2) {
            assert!(pair[0].1.y < pair[1].0.y);
        }
        assert!(dashes(p(0.0, 0.0), p(0.0, 0.0), unit).is_empty());
        assert!(dashes(p(0.0, 0.0), p(0.0, 10.0), f64::NAN).is_empty());
        // A short line is one dash.
        assert_eq!(dashes(p(0.0, 0.0), p(1.0, 0.0), unit).len(), 1);
    }

    #[test]
    fn dashes_go_along_a_path_round_its_corners() {
        // 10 mm right, then 10 mm down, with dashes of 6 mm and gaps of 3 mm: 0–6, 9–15, 18–20.
        let path = Path {
            start: p(0.0, 0.0),
            segments: [p(10.0, 0.0), p(10.0, 10.0)]
                .map(|to| Segment::Line { to })
                .to_vec(),
            closed: false,
        };
        let out = dashes_along(&path, &RIGHT_DASHES, 1.0);
        assert_eq!(
            out,
            [
                vec![p(0.0, 0.0), p(6.0, 0.0)],
                vec![p(9.0, 0.0), p(10.0, 0.0), p(10.0, 5.0)],
                vec![p(10.0, 8.0), p(10.0, 10.0)],
            ]
        );
        assert_eq!(dashes_along(&path, &RIGHT_DASHES, f64::NAN).len(), 1);
        assert_eq!(along(&path, 0.5), p(10.0, 0.0));
    }

    #[test]
    fn a_drag_on_the_mirrored_half_is_mirrored() {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        engine
            .apply(Command::AddPiece {
                points: vec![p(0.0, 0.0), p(100.0, 0.0), p(100.0, 100.0), p(0.0, 100.0)],
                name: "Piece".into(),
            })
            .unwrap();
        let ids: Vec<PointId> = engine
            .pieces()
            .next()
            .unwrap()
            .outline()
            .iter()
            .map(|s| s.start)
            .collect();
        assert_eq!(
            drag_mirror(&engine, &[ids[1]], ids[1], p(-99.0, 0.0)),
            None,
            "no fold"
        );
        engine.apply(Command::SetFold { segment: ids[3] }).unwrap();
        let mirror = drag_mirror(&engine, &[ids[1]], ids[1], p(-99.0, 0.0)).unwrap();
        assert_eq!(flip(Some(mirror), p(-120.0, 10.0)), p(120.0, 10.0));
        assert_eq!(drag_mirror(&engine, &[ids[1]], ids[1], p(99.0, 0.0)), None);
        // A fold end, or both fold ends with the points: a normal drag.
        assert_eq!(drag_mirror(&engine, &[ids[0]], ids[0], p(-1.0, 0.0)), None);
        assert_eq!(
            drag_mirror(&engine, &[ids[0], ids[1], ids[3]], ids[1], p(-99.0, 0.0)),
            None
        );
        assert!(handle_mirror(&engine, ids[1], p(100.0, 30.0), p(-100.0, 30.0)).is_some());
        assert!(handle_mirror(&engine, ids[1], p(100.0, 30.0), p(100.0, 31.0)).is_none());
    }
}
