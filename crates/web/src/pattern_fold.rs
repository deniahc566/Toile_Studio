//! The fold line part of `PatternCanvas` (ticket 09): the dashed fold line of each folded piece,
//! and the mirror of a drag that starts on the mirrored half.
//!
//! The rest of the canvas draws and hit-tests the full shape of a folded piece through the
//! engine (`Piece::full_path`, `point_images`, `segment_images`, `line_images`,
//! `notch_images`): the mirrored half is drawn like the real one, and a click on it gives the
//! real IDs. A drag that starts on a mirrored point or curve handle moves the real one so that
//! its image follows the pointer.

use toile_engine::geometry::Point;
use toile_engine::{Engine, Mirror, PointId};
use toile_render::strokes::flatten_tolerance;
use toile_render::{StrokeStyle, Strokes, View};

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
